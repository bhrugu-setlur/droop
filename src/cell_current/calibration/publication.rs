//! Terminal calibration records. Native raw files and process streams remain
//! the native runner's responsibility; this private path publishes coordinator
//! results and never certifies readiness or held-out accuracy.

use std::collections::BTreeMap;

use serde_json::json;
use sha2::{Digest, Sha256 as DigestSha256};

use super::*;
use crate::cell_current::evidence::{
    calibration_summary_byte_cap, Attempt, MAX_CASE_ARTIFACT_BYTES,
};
use crate::cell_current::types::CalibrationGrid;

/// Constructible only from a completed coordinator report. Every artifact is
/// bounded before the budget is charged or the first output is written.
pub(crate) struct PreparedCalibration {
    artifacts: BTreeMap<String, Vec<u8>>,
    bindings: BTreeMap<String, Sha256>,
    summary: Vec<u8>,
}

impl CalibrationReport {
    /// Publish once through the caller's exclusive attempt. On any failure the
    /// label remains consumed, earlier files remain, and this report cannot be
    /// retried. In-memory diagnostics remain inspectable by the coordinator.
    pub(crate) fn publish(&mut self, attempt: &Attempt) -> Result<Sha256> {
        self.publish_with_check(attempt, || Ok(()))
    }

    pub(crate) fn publish_with_check(
        &mut self,
        attempt: &Attempt,
        before_summary: impl FnOnce() -> Result<()>,
    ) -> Result<Sha256> {
        if self.publication_attempted {
            return Err(Error::Evidence(
                "calibration publication was already attempted".into(),
            ));
        }
        self.publication_attempted = true;
        let prepared = PreparedCalibration::new(self, attempt.label())?;
        attempt.publish_calibration(&prepared, &mut self.budget, before_summary)?;
        hash(&prepared.summary)
    }
}

impl PreparedCalibration {
    pub(super) fn new(report: &CalibrationReport, label: &str) -> Result<Self> {
        let mut prepared = Self {
            artifacts: BTreeMap::new(),
            bindings: report.native_artifacts.clone(),
            summary: Vec::new(),
        };
        let references: BTreeMap<_, _> = report
            .references
            .iter()
            .map(|reference| (reference.case_id(), reference))
            .collect();
        let mut case_index = Vec::with_capacity(report.cases.len());
        for (index, case) in report.cases.iter().enumerate() {
            let reference = references
                .get(&case.case_id)
                .map(|reference| reference.diagnostics());
            let path = format!("cases/case-{index:04}.json");
            let bytes = encode(&json!({"case": case, "reference": reference}))?;
            prepared.insert(path.clone(), bytes)?;
            case_index.push(json!({"case_id": case.case_id, "path": path}));
        }

        // A model can exceed the per-artifact limit. Consecutive chunks retain
        // its exact canonical bytes and external hash without raising any cap.
        // Chunks never exceed the attempt's own artifact cap (256 KiB for the
        // uneven calibration, 1 MiB elsewhere).
        let chunk_bytes = MAX_CASE_ARTIFACT_BYTES.min(
            usize::try_from(report.budget.artifact_byte_cap()).unwrap_or(MAX_CASE_ARTIFACT_BYTES),
        );
        let library = if let Some(model) = &report.model {
            let mut chunks = Vec::new();
            for (index, bytes) in model.bytes().chunks(chunk_bytes).enumerate() {
                let path = format!("library/chunk-{index:04}.bin");
                prepared.insert(path.clone(), bytes.to_vec())?;
                chunks.push(json!({"path": path, "byte_len": bytes.len()}));
            }
            Some(json!({
                "encoding": format!("ordered_concatenation_of_model_v{}_bytes", model.format_version()),
                "sha256": model.sha256(),
                "byte_len": model.bytes().len(),
                "chunks": chunks,
            }))
        } else {
            None
        };
        // Keep full failed-call provenance in bounded artifacts, just like
        // successful native proofs. Thousands of failures must not expand the
        // one terminal summary beyond its unchanged 8 MiB cap.
        let mut invocations = serde_json::to_value(&report.invocations)
            .map_err(|_| Error::Evidence("calibration invocation serialization failed".into()))?;
        for (index, invocation) in invocations.as_array_mut().unwrap().iter_mut().enumerate() {
            if let Some(evidence) = invocation["state"]
                .as_object_mut()
                .and_then(|state| state.remove("evidence"))
            {
                let path = format!("numerical/call-{index:04}.json");
                prepared.insert(path.clone(), encode(&json!({"invocation_key": report.invocations[index].key, "evidence": evidence}))?)?;
                invocation["state"]["evidence_path"] = json!(path);
            }
        }
        // Error text may contain paths or tool diagnostics. The portable record
        // uses a closed category and stage; raw messages remain in memory.
        let failure = report.failure.as_ref().map(|failure| {
            json!({
                "stage": failure.stage,
                "category": match failure.error {
                    Error::Input(_) => "input", Error::Case(_) => "case",
                    Error::Process(_) => "process", Error::Trace(_) => "trace",
                    Error::Numeric(_) => "numeric", Error::Evidence(_) => "evidence",
                    Error::Approval(_) => "approval",
                },
            })
        });
        prepared.summary = encode(&json!({
            "format": "powerscope-cell-current-calibration-v1",
            "attempt_label": label,
            "phase": "calibration",
            "outcome": if report.model.is_some() {
                "candidate"
            } else if report.is_rerun_complete() {
                "complete"
            } else if report.is_finished_with_failures() {
                "finished_with_failures"
            } else {
                "blocked"
            },
            "accuracy_claim": "not_evaluated",
            "input_manifest_sha256": report.input_manifest_sha256,
            "profile_sha256": report.profile_sha256,
            "tool_sha256": report.tool_sha256,
            "cases": case_index,
            "invocations": invocations,
            "library": library,
            "failure": failure,
            "artifact_sha256": prepared.bindings,
            "native_evidence": report.native_evidence,
        }))?;
        // A rerun's subset inventory has the manifest's grid.
        let grid = if report.canonical_conditions.is_some() {
            Some(report.grid)
        } else {
            CalibrationGrid::from_calibration_invocation_count(report.invocations.len())
        }
        .ok_or_else(|| Error::Evidence("calibration inventory has no known grid".into()))?;
        if prepared.summary.len() > calibration_summary_byte_cap(grid) {
            return Err(Error::Evidence(
                "calibration summary exceeds its byte cap".into(),
            ));
        }
        Ok(prepared)
    }

    fn insert(&mut self, path: String, bytes: Vec<u8>) -> Result<()> {
        if self.bindings.contains_key(&path) {
            return Err(Error::Evidence(
                "calibration artifact collides with retained native evidence".into(),
            ));
        }
        if bytes.len() > MAX_CASE_ARTIFACT_BYTES {
            return Err(Error::Evidence(
                "calibration artifact exceeds its byte cap".into(),
            ));
        }
        self.bindings.insert(path.clone(), hash(&bytes)?);
        self.artifacts.insert(path, bytes);
        Ok(())
    }

    pub(crate) fn artifacts(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.artifacts
    }
    pub(crate) fn bindings(&self) -> &BTreeMap<String, Sha256> {
        &self.bindings
    }
    pub(crate) fn summary(&self) -> &[u8] {
        &self.summary
    }
}

fn encode(value: &serde_json::Value) -> Result<Vec<u8>> {
    serde_json::to_vec(value)
        .map_err(|_| Error::Evidence("calibration serialization failed".into()))
}

fn hash(bytes: &[u8]) -> Result<Sha256> {
    Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "calibration artifact hash",
    )
}
