#[cfg(test)]
use super::trace::parse_trace;
mod native_calibration;
#[cfg(test)]
mod saved_replay;
pub use native_calibration::{
    publish_native_bounded_recovery_diagnostic, publish_native_calibration,
    publish_native_five_case_probe, publish_native_full51_precision_diagnostic,
    publish_native_nand_baseline_probe, publish_native_preparation_diagnostic,
    publish_native_preparation_precision_probe, publish_native_preparation_qualification,
    publish_native_refined_calibration, publish_native_settling_probe,
    publish_native_uneven_calibration, publish_native_uneven_grid_pilot,
    publish_native_uneven_rerun, CalibrationPublication, PreparationDiagnosticPublication,
    RerunPublication,
};

pub(crate) mod acceptance_driver;
use acceptance_driver::{checked_native_artifact_path, checked_native_artifact_path_for};

use super::{
    deck::render_checked_deck,
    events,
    evidence::{
        self, Availability, CaseMetricChecks, CaseMetrics, CaseOutcome, CaseResult,
        DiagnosticGroup, EvidenceHash, InvocationArtifactEvidence, MeasuredSourceRevision,
        R2ClaimLimits, ReadinessEvidence, ReportIdentities, ReportIdentityValues, ReportOutcome,
        ReportPhase, RunReport, REPORT_FORMAT_VERSION,
    },
    inputs::verify_snapshot_inputs,
    process::{
        cleanup_staged_native_sources, read_checked_native_raw, run_checked_native,
        stage_native_sources, verify_regular_file_identity, write_checked_native_deck,
        AttemptBudget, CheckedRunInputs, NativeAttemptAdmission, NativeInterruptGuard,
    },
    trace::NativeMaximumStepObservation,
    types::{
        parse_native_attempt_issue_status, Case, CaseId, CaseKind,
        DirectSourceRuntimeSettingsEvidence, EffectiveSettingsEvidence, InputManifest,
        InvocationKey, InvocationPhase, NativeAttemptIssueStatus, NativeRecipeCodeIdentity,
        NativeRecipeEvidenceBinding, NativeRecipeImplementationReview, Readiness, ReferenceProfile,
        ReviewedNonBuildUntrackedFile, RunContext, Sha256, StagedNativeSourceIndex, Trace,
    },
    Error, IntegrationMethod, Result,
};
use serde::Serialize;
use sha2::{Digest, Sha256 as DigestSha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::{atomic::AtomicBool, Arc},
};

const OPTION_DIAGNOSTIC_BEGIN: &str = "POWERSCOPE_OPTION_DIAGNOSTIC_BEGIN";
const OPTION_DIAGNOSTIC_END: &str = "POWERSCOPE_OPTION_DIAGNOSTIC_END";
const MAX_OPTION_DIAGNOSTIC_BYTES: usize = 64 * 1024;
const NATIVE_DIAGNOSTIC_BEGIN: &str = "POWERSCOPE_NATIVE_DIAGNOSTIC_BEGIN";
const NATIVE_DIAGNOSTIC_VERSION: &str = "POWERSCOPE_NATIVE_VERSION";
const NATIVE_DIAGNOSTIC_OPTIONS: &str = "POWERSCOPE_NATIVE_OPTIONS";
const NATIVE_DIAGNOSTIC_COMPATIBILITY: &str = "POWERSCOPE_NATIVE_COMPATIBILITY";
const NATIVE_DIAGNOSTIC_SCALE: &str = "POWERSCOPE_NATIVE_SCALE";
const NATIVE_DIAGNOSTIC_N_SHOW: &str = "POWERSCOPE_NATIVE_N_SHOW";
const NATIVE_DIAGNOSTIC_P_SHOW: &str = "POWERSCOPE_NATIVE_P_SHOW";
const NATIVE_DIAGNOSTIC_N_SHOWMOD: &str = "POWERSCOPE_NATIVE_N_SHOWMOD";
const NATIVE_DIAGNOSTIC_P_SHOWMOD: &str = "POWERSCOPE_NATIVE_P_SHOWMOD";
const NATIVE_DIAGNOSTIC_END: &str = "POWERSCOPE_NATIVE_DIAGNOSTIC_END";
const MAX_NATIVE_DIAGNOSTIC_BYTES: usize = 128 * 1024;
const NATIVE_DIAGNOSTIC_MARKERS: [&str; 10] = [
    NATIVE_DIAGNOSTIC_BEGIN,
    NATIVE_DIAGNOSTIC_VERSION,
    NATIVE_DIAGNOSTIC_OPTIONS,
    NATIVE_DIAGNOSTIC_COMPATIBILITY,
    NATIVE_DIAGNOSTIC_SCALE,
    NATIVE_DIAGNOSTIC_N_SHOW,
    NATIVE_DIAGNOSTIC_P_SHOW,
    NATIVE_DIAGNOSTIC_N_SHOWMOD,
    NATIVE_DIAGNOSTIC_P_SHOWMOD,
    NATIVE_DIAGNOSTIC_END,
];
const NATIVE_NFET_INTERNAL: &str = "m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8";
const NATIVE_PFET_INTERNAL: &str = "m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt";
const NATIVE_NFET_MODEL: &str = "sky130_fd_pr__nfet_01v8__model.58";
const NATIVE_PFET_MODEL: &str = "sky130_fd_pr__pfet_01v8_hvt__model.76";
const NATIVE_MODEL_GROUP: &str = "BSIM4";
const NATIVE_NFET_SCOPED_MODEL: &str = "xpowerscope_n_scale:sky130_fd_pr__nfet_01v8__model.58";
const NATIVE_PFET_SCOPED_MODEL: &str = "xpowerscope_p_scale:sky130_fd_pr__pfet_01v8_hvt__model.76";
const NATIVE_MODEL_TABLE_WIDTH: usize = 21; // release-47 device.h DEV_WIDTH

// The approved display amendment applies only to the exact amended input pair.
// Keep its interpretation explicit so a parsed diagnostic cannot cross routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NativeDiagnosticFormat {
    Legacy,
    Amended,
}

impl NativeDiagnosticFormat {
    fn for_inputs(inputs: &InputManifest) -> Self {
        if super::process::corrected_r2_inputs(inputs) {
            Self::Amended
        } else {
            Self::Legacy
        }
    }

    fn model_group(self) -> &'static str {
        match self {
            Self::Legacy => NATIVE_MODEL_GROUP,
            Self::Amended => "BSIM4v5",
        }
    }

    fn model_names(self) -> (&'static str, &'static str) {
        match self {
            Self::Legacy => (NATIVE_NFET_MODEL, NATIVE_PFET_MODEL),
            Self::Amended => (NATIVE_NFET_SCOPED_MODEL, NATIVE_PFET_SCOPED_MODEL),
        }
    }

    fn temperature_offset(self) -> f64 {
        match self {
            Self::Legacy => 0.0,
            Self::Amended => KELVIN_OFFSET_C,
        }
    }
}
const NATIVE_MODEL_DESCRIPTION: &str = "Berkeley Short Channel IGFET Model-4";
const NATIVE_RELEASE: u32 = 47;
const NATIVE_DIAGNOSTIC_SCALE_M: f64 = 1.0e-6;
const NATIVE_DIAGNOSTIC_FINGERS: f64 = 1.0;
const NATIVE_MODEL_VERSION: f64 = 4.5;
const NATIVE_MODEL_TNOM_C: f64 = 30.0;
const NATIVE_NFET_U0: f64 = 2.859_798_223e-2;
const NATIVE_PFET_U0: f64 = 1.250_342_728e-2;
const R2_NATIVE_RECIPE_SPEC_PATH: &str =
    "docs/superpowers/specs/2026-08-29-cell-current-native-recipe.md";
const R2_NATIVE_RECIPE_APPROVAL_PATH: &str =
    "docs/benchmarks/results/2026-08-29-cell-current-native-recipe-approval.md";
const MAX_REVIEWED_NON_BUILD_UNTRACKED_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_REVIEWED_NON_BUILD_UNTRACKED_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const KELVIN_OFFSET_C: f64 = 273.15;
const REVIEWED_INPUT_MANIFEST_SHA256: &str =
    "b40f6168a6d09b13a08d31fd77662b097c2a3b040d10b6b2fa3d5961940db2d1";
const REVIEWED_PROFILE_SHA256: &str =
    "667df743f06525db9634297e843f13ca30664b18ab26bffe0548bd94b4847db9";
const REVIEWED_SOURCE_SNAPSHOT_SHA256: &str =
    "be7e7743ff914258c00514ee707577ac77ba31b03c0bbbdabc6aa8fd35406fcc";
const REVIEWED_HD_CELL_SOURCES: [&str; 5] = [
    "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
    "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
    "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
    "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
    "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
];

/// A fixed, safe category for a readiness prerequisite that is not proven.
/// Raw source and child diagnostics remain outside the portable report.
pub(crate) use super::evidence::ReadinessBlockerCode as ReadinessBlocker;

/// Exact, reviewed provenance required before a production readiness attempt
/// can be created.  It is intentionally private so no caller can attach the
/// fixed source audit to a different otherwise-valid input pair.
#[derive(Debug, Clone)]
struct ReviewedReadinessBinding {
    measured_source_revision: MeasuredSourceRevision,
}

/// The readiness outcome is deliberately limited to READY or BLOCKED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReadinessReport {
    outcome: Readiness,
    source_audit_sha256: Sha256,
    expected_invocation_count: u64,
    completed_invocation_count: u64,
    blockers: Vec<ReadinessBlocker>,
}

impl ReadinessReport {
    fn new(
        outcome: Readiness,
        expected_invocation_count: u64,
        completed_invocation_count: u64,
        blockers: BTreeSet<ReadinessBlocker>,
    ) -> Result<Self> {
        if expected_invocation_count != 756 {
            return Err(Error::case(
                "readiness must use the exact 756-invocation Task 2 inventory",
            ));
        }
        if completed_invocation_count > expected_invocation_count {
            return Err(Error::case(
                "readiness completed invocation count exceeds the exact inventory",
            ));
        }
        let blockers = blockers.into_iter().collect::<Vec<_>>();
        match outcome {
            Readiness::Ready
                if completed_invocation_count == expected_invocation_count
                    && blockers.is_empty() => {}
            Readiness::Blocked if !blockers.is_empty() => {}
            Readiness::Ready => {
                return Err(Error::case(
                    "READY requires every readiness invocation and no blocked prerequisite",
                ));
            }
            Readiness::Blocked => {
                return Err(Error::case(
                    "BLOCKED requires at least one explicit prerequisite code",
                ));
            }
        }
        Ok(Self {
            outcome,
            source_audit_sha256: Sha256::try_new(
                super::evidence::TASK5_SOURCE_AUDIT_SHA256.to_owned(),
                "Task 5 source audit sha256",
            )?,
            expected_invocation_count,
            completed_invocation_count,
            blockers,
        })
    }

    pub(crate) fn outcome(&self) -> Readiness {
        self.outcome
    }

    pub(crate) fn source_audit_sha256(&self) -> &Sha256 {
        &self.source_audit_sha256
    }

    pub(crate) fn expected_invocation_count(&self) -> u64 {
        self.expected_invocation_count
    }

    pub(crate) fn completed_invocation_count(&self) -> u64 {
        self.completed_invocation_count
    }

    pub(crate) fn blockers(&self) -> &[ReadinessBlocker] {
        &self.blockers
    }

    fn portable_evidence(&self) -> Result<Availability<ReadinessEvidence>> {
        if self.outcome == Readiness::Blocked && self.completed_invocation_count == 0 {
            let source_audit_sha256 = EvidenceHash::try_new(
                self.source_audit_sha256.as_str().to_owned(),
                "Task 5 source audit sha256",
            )?;
            return Ok(Availability::value(ReadinessEvidence::try_new(
                source_audit_sha256,
                self.blockers.clone(),
            )?));
        }
        Ok(Availability::unavailable())
    }
}

/// The durable result of the fixed readiness CLI.  It contains only hashes,
/// counts, the safe attempt label, and closed prerequisite codes.
#[derive(Debug, Clone)]
pub struct ReadinessPublication {
    readiness: ReadinessReport,
    portable_format: ReadinessPublicationFormat,
    attempt_label: String,
    summary_sha256: Sha256,
    summary_len: u64,
}

/// Readiness-1's public record is immutable.  R2 has a separate format so a
/// future native READY result cannot be projected through the old BLOCKED
/// format or alter its historical bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadinessPublicationFormat {
    HistoricalR1,
    NativeRecipeR2,
}

impl ReadinessPublication {
    pub(crate) fn readiness(&self) -> &ReadinessReport {
        &self.readiness
    }

    pub fn outcome(&self) -> Readiness {
        self.readiness.outcome()
    }

    pub fn attempt_label(&self) -> &str {
        &self.attempt_label
    }

    pub fn summary_sha256_hex(&self) -> &str {
        self.summary_sha256.as_str()
    }

    pub fn summary_len(&self) -> u64 {
        self.summary_len
    }

    pub(crate) fn summary_sha256(&self) -> &Sha256 {
        &self.summary_sha256
    }

    /// A deterministic public status record rendered only from validated,
    /// portable values.  It intentionally has no local roots or raw output.
    pub fn render_portable(&self) -> String {
        match self.portable_format {
            ReadinessPublicationFormat::HistoricalR1 => {
                let mut report = String::from("powerscope-cell-current-readiness-v1\n");
                report.push_str("phase=readiness\n");
                report.push_str("outcome=blocked\n");
                report.push_str("attempt=");
                report.push_str(&self.attempt_label);
                report.push('\n');
                report.push_str("summary_sha256=");
                report.push_str(self.summary_sha256.as_str());
                report.push('\n');
                report.push_str("summary_bytes=");
                report.push_str(&self.summary_len.to_string());
                report.push('\n');
                report.push_str("source_audit_sha256=");
                report.push_str(self.readiness.source_audit_sha256().as_str());
                report.push('\n');
                report.push_str("expected_invocations=");
                report.push_str(&self.readiness.expected_invocation_count().to_string());
                report.push('\n');
                report.push_str("completed_invocations=");
                report.push_str(&self.readiness.completed_invocation_count().to_string());
                report.push('\n');
                for blocker in self.readiness.blockers() {
                    report.push_str("blocker=");
                    report.push_str(blocker.as_str());
                    report.push('\n');
                }
                report
            }
            ReadinessPublicationFormat::NativeRecipeR2 => {
                let mut report = String::from("powerscope-cell-current-native-readiness-r2-v1\n");
                report.push_str("phase=readiness\n");
                report.push_str("outcome=");
                report.push_str(match self.readiness.outcome() {
                    Readiness::Ready => "ready",
                    Readiness::Blocked => "blocked",
                });
                report.push('\n');
                report.push_str("attempt=");
                report.push_str(&self.attempt_label);
                report.push('\n');
                report.push_str("summary_sha256=");
                report.push_str(self.summary_sha256.as_str());
                report.push('\n');
                report.push_str("summary_bytes=");
                report.push_str(&self.summary_len.to_string());
                report.push('\n');
                report.push_str("expected_invocations=");
                report.push_str(&self.readiness.expected_invocation_count().to_string());
                report.push('\n');
                report.push_str("completed_invocations=");
                report.push_str(&self.readiness.completed_invocation_count().to_string());
                report.push('\n');
                report
            }
        }
    }
}

/// A measured repository state used only to bind a future R2 native attempt
/// to the independently reviewed clean implementation.  The production
/// resolver is injected at the outer command boundary; fake-only tests use a
/// deterministic resolver and never invoke ngspice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeRecipeMeasuredCodeState {
    head: String,
    tracked_changes_present: bool,
    untracked_files: Vec<ReviewedNonBuildUntrackedFile>,
}

impl NativeRecipeMeasuredCodeState {
    pub(crate) fn try_new(
        head: String,
        tracked_changes_present: bool,
        untracked_files: Vec<ReviewedNonBuildUntrackedFile>,
    ) -> Result<Self> {
        NativeRecipeCodeIdentity::try_new(
            head.clone(),
            head.clone(),
            head.clone(),
            tracked_changes_present,
            untracked_files.clone(),
        )?;
        Ok(Self {
            head,
            tracked_changes_present,
            untracked_files,
        })
    }
}

pub(crate) trait NativeRecipeCodeIdentityResolver {
    fn measure(&mut self) -> Result<NativeRecipeMeasuredCodeState>;
}

/// The R2-only native invocation proof.  Its fields are deliberately
/// portable and lack raw waveform samples, prediction values, or any accuracy
/// result.  The nonserialized cleanup token is present only while one private
/// staged tree awaits post-artifact deletion.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct R2NativeInvocationProof {
    invocation_key: InvocationKey,
    staged_tree_index: StagedNativeSourceIndex,
    deck_sha256: Sha256,
    raw_sha256: Sha256,
    parsed_raw_component_sha256: Sha256,
    direct_settings: DirectSourceRuntimeSettingsEvidence,
    effective_settings: EffectiveSettingsEvidence,
    maximum_timestep_proof: R2MaximumTimestepProof,
    per_call_code_identity: Option<NativeRecipeCodeIdentity>,
    /// Sleep-inclusive duration of the original child; aliases retain that duration.
    #[serde(skip_serializing_if = "Option::is_none")]
    native_process_wall_elapsed_ns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reused_native_call: Option<R2ReusedNativeCall>,
    #[serde(skip)]
    staged_cleanup: Option<R2StagedCleanup>,
}

/// Names the earlier checked child in this attempt whose byte-identical deck,
/// retained streams and raw file answered a later request.
#[derive(Debug, Clone, Serialize)]
struct R2ReusedNativeCall {
    source_invocation_key: InvocationKey,
    source_call_ordinal: usize,
}

/// Retained outputs of one successful checked child, kept by a pooled
/// coordinator so a later request with the same deck can re-run every
/// per-request check without launching ngspice again.
#[derive(Debug, Clone)]
pub(crate) struct R2ReusableNativeOutput {
    source_key: InvocationKey,
    source_call_ordinal: usize,
    run_dir: PathBuf,
    deck_sha256: Sha256,
    raw_sha256: Sha256,
    staged_tree_index: StagedNativeSourceIndex,
    stdout: Arc<[u8]>,
    stderr: Arc<[u8]>,
    native_process_wall_elapsed_ns: Option<u64>,
}

impl R2ReusableNativeOutput {
    pub(crate) fn source_call_ordinal(&self) -> usize {
        self.source_call_ordinal
    }
}

#[derive(Debug, Clone)]
struct R2StagedCleanup {
    run_dir: PathBuf,
    expected_index: StagedNativeSourceIndex,
}

#[derive(Debug, Clone, Serialize)]
struct R2MaximumTimestepProof {
    kind: R2MaximumTimestepProofKind,
    observed_maximum_gap_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2MaximumTimestepProofKind {
    SourceBoundAndObservedStepCap,
}

impl R2NativeInvocationProof {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_checked_components(
        invocation_key: InvocationKey,
        staged_tree_index: StagedNativeSourceIndex,
        deck_sha256: Sha256,
        raw_sha256: Sha256,
        parsed_raw_component_sha256: Sha256,
        direct_settings: DirectSourceRuntimeSettingsEvidence,
        effective_settings: EffectiveSettingsEvidence,
        maximum_step_observation: NativeMaximumStepObservation,
        run_dir_for_cleanup: Option<PathBuf>,
    ) -> Result<Self> {
        if direct_settings.legacy_tt_section().is_some()
            || effective_settings.legacy_tt_section().is_some()
            || effective_settings.direct_model_selection_id()
                != direct_settings.direct_model_selection_id()
        {
            return Err(Error::case(
                "R2 invocation proof must retain direct model selection without a Liberty TT section",
            ));
        }
        let observed_maximum_gap_s = maximum_step_observation.observed_maximum_gap_s();
        if !observed_maximum_gap_s.is_finite() || observed_maximum_gap_s <= 0.0 {
            return Err(Error::trace(
                "R2 maximum-step proof has no finite positive observed native gap",
            ));
        }
        let staged_cleanup = run_dir_for_cleanup.map(|run_dir| R2StagedCleanup {
            run_dir,
            expected_index: staged_tree_index.clone(),
        });
        Ok(Self {
            invocation_key,
            staged_tree_index,
            deck_sha256,
            raw_sha256,
            parsed_raw_component_sha256,
            direct_settings,
            effective_settings,
            maximum_timestep_proof: R2MaximumTimestepProof {
                kind: R2MaximumTimestepProofKind::SourceBoundAndObservedStepCap,
                observed_maximum_gap_s,
            },
            per_call_code_identity: None,
            native_process_wall_elapsed_ns: None,
            reused_native_call: None,
            staged_cleanup,
        })
    }

    fn bind_reviewed_code_identity(
        &mut self,
        code_identity: NativeRecipeCodeIdentity,
    ) -> Result<()> {
        if self.per_call_code_identity.is_some() {
            return Err(Error::Evidence(
                "R2 invocation proof has more than one per-call code identity".into(),
            ));
        }
        self.per_call_code_identity = Some(code_identity);
        Ok(())
    }

    fn verify_for_invocation(&self, key: &InvocationKey) -> Result<()> {
        if self.invocation_key != *key {
            return Err(Error::Evidence(
                "R2 invocation proof does not bind the canonical inventory key that would publish it"
                    .into(),
            ));
        }
        Ok(())
    }

    fn cleanup_staging(&mut self, inputs: &InputManifest) -> Result<()> {
        let Some(cleanup) = self.staged_cleanup.take() else {
            return Ok(());
        };
        cleanup_staged_native_sources(inputs, &cleanup.run_dir, &cleanup.expected_index)
    }

    #[cfg(test)]
    fn retarget_for_fake_driver(&mut self, key: InvocationKey) {
        self.invocation_key = key;
    }
}

/// A constrained execution seam.  The real implementation owns canonical
/// staging, deck rendering, the checked fixed native child, diagnostics and
/// strict raw parsing; tests substitute a fake proof producer while the
/// transaction still enforces inventory, budgets, publication and no-retry.
pub(crate) trait R2NativeReadinessDriver {
    /// Reserve the one private native-output prefix only after the reviewed
    /// code, recipe, inputs, and issue snapshot have all passed admission.
    /// The real driver checks that it was absent before exclusive creation;
    /// tests use a fake reservation with no filesystem side effects.
    fn reserve_output_prefix(&mut self, label: &str) -> Result<()>;

    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        admission: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<R2NativeInvocationProof>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2InvocationState {
    Launched,
    Unrun,
}

#[derive(Debug, Clone, Serialize)]
struct R2InvocationRecord {
    key: InvocationKey,
    state: R2InvocationState,
    artifact_sha256: Option<Sha256>,
    proof: Option<R2NativeInvocationProof>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2NativeFailureCode {
    Staging,
    Deck,
    Process,
    Diagnostic,
    RepeatedNativeTime,
    MaximumStepGapExceeded,
    Trace,
    Artifact,
    Cleanup,
    Resource,
    Identity,
}

#[derive(Debug, Clone, Serialize)]
struct R2NativeFailure {
    key: InvocationKey,
    code: R2NativeFailureCode,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2CodeIdentityCheckpoint {
    BeforeChild,
    AfterChild,
    AfterFailedChild,
    BeforePublication,
}

/// A refusal retains the admitted inputs and review, but deliberately has no
/// successful post-child code identity or native-recipe approval assertion.
#[derive(Debug, Clone, Serialize)]
struct R2CodeIdentityFailureEvidence {
    checkpoint: R2CodeIdentityCheckpoint,
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    measured_clean_head_at_admission: String,
    implementation_review: NativeRecipeImplementationReview,
    attempt_issue_status: NativeAttemptIssueStatus,
}

#[derive(Debug, Clone, Serialize)]
struct R2NativeReadinessReport {
    format: &'static str,
    phase: &'static str,
    outcome: Readiness,
    expected_invocation_count: u64,
    completed_invocation_count: u64,
    launched_invocation_count: u64,
    reserved_invocation_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    storage_reserved_byte_upper_bound: Option<u64>,
    output_prefix_label: String,
    output_prefix_was_absent_at_admission: bool,
    attempt_label_was_absent_at_admission: bool,
    invocation_inventory: Vec<InvocationKey>,
    native_recipe_evidence: Option<NativeRecipeEvidenceBinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_identity_failure: Option<R2CodeIdentityFailureEvidence>,
    invocations: Vec<R2InvocationRecord>,
    first_failure: Option<R2NativeFailure>,
    accuracy_claim: R2AccuracyClaim,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2AccuracyClaim {
    NotEvaluated,
}

impl R2NativeReadinessReport {
    fn validate(&self) -> Result<()> {
        if self.format != "powerscope-cell-current-native-readiness-r2-v1"
            || self.phase != "readiness"
            || self.expected_invocation_count != 756
            || self.invocation_inventory.len() != 756
            || self.invocations.len() != 756
            || self.completed_invocation_count > self.expected_invocation_count
            || self.launched_invocation_count > self.expected_invocation_count
            || self.reserved_invocation_count > self.expected_invocation_count
            || self.reserved_invocation_count < self.launched_invocation_count
            || self.launched_invocation_count < self.completed_invocation_count
        {
            return Err(Error::Evidence(
                "R2 native readiness report has an invalid fixed inventory shape".into(),
            ));
        }
        if self.output_prefix_label.is_empty()
            || !self.output_prefix_was_absent_at_admission
            || !self.attempt_label_was_absent_at_admission
        {
            return Err(Error::Evidence(
                "R2 native readiness report lacks its checked unique label/output-prefix reservation".into(),
            ));
        }
        events::validate_invocation_inventory(
            InvocationPhase::Readiness,
            &self.invocation_inventory,
        )?;
        for (index, (record, key)) in self
            .invocations
            .iter()
            .zip(&self.invocation_inventory)
            .enumerate()
        {
            if record.key != *key {
                return Err(Error::Evidence(
                    "R2 native readiness records do not preserve the canonical invocation order"
                        .into(),
                ));
            }
            let should_be_launched = u64::try_from(index)
                .map_err(|_| Error::Evidence("R2 invocation index overflows u64".into()))?
                < self.completed_invocation_count;
            match (
                should_be_launched,
                &record.state,
                &record.artifact_sha256,
                &record.proof,
            ) {
                (true, R2InvocationState::Launched, Some(_), Some(proof)) => {
                    proof.verify_for_invocation(key)?;
                    if proof.maximum_timestep_proof.kind
                        != R2MaximumTimestepProofKind::SourceBoundAndObservedStepCap
                        || !proof
                            .maximum_timestep_proof
                            .observed_maximum_gap_s
                            .is_finite()
                    {
                        return Err(Error::Evidence(
                            "R2 launched invocation has an invalid maximum-step proof".into(),
                        ));
                    }
                    if proof.per_call_code_identity.is_none() {
                        return Err(Error::Evidence(
                            "R2 launched invocation lacks clean code identity measurements around its child".into(),
                        ));
                    }
                }
                (false, R2InvocationState::Unrun, None, None) => {}
                _ => {
                    return Err(Error::Evidence(
                        "R2 invocation state does not match its portable proof availability".into(),
                    ));
                }
            }
        }
        let valid_binding = match (&self.native_recipe_evidence, &self.code_identity_failure) {
            (Some(binding), None) => binding.native_recipe_approved(),
            (None, Some(failure)) => {
                self.outcome == Readiness::Blocked
                    && failure.measured_clean_head_at_admission
                        == failure.implementation_review.implementation_commit()
                    && self
                        .first_failure
                        .as_ref()
                        .is_some_and(|failure| failure.code == R2NativeFailureCode::Identity)
            }
            _ => false,
        };
        if !valid_binding {
            return Err(Error::Evidence(
                "R2 readiness requires either a checked recipe binding or an explicit terminal code-identity refusal".into(),
            ));
        }
        let completed = self
            .invocations
            .iter()
            .filter(|record| record.state == R2InvocationState::Launched)
            .count() as u64;
        if completed != self.completed_invocation_count {
            return Err(Error::Evidence(
                "R2 native readiness completed count does not match its launched proof records"
                    .into(),
            ));
        }
        match self.outcome {
            Readiness::Ready
                if self.completed_invocation_count == 756
                    && self.launched_invocation_count == 756
                    && self.first_failure.is_none() => {}
            Readiness::Blocked
                if self.first_failure.is_some()
                    && self.launched_invocation_count
                        <= self.completed_invocation_count.saturating_add(1)
                    && self
                        .first_failure
                        .as_ref()
                        .is_some_and(|failure| match failure.code {
                            // Staged deletion happens after this call's
                            // immutable artifact reservation, so it is the
                            // one valid terminal failure tied to a launched
                            // record rather than the next unrun key.
                            R2NativeFailureCode::Cleanup => self
                                .completed_invocation_count
                                .checked_sub(1)
                                .and_then(|index| self.invocation_inventory.get(index as usize))
                                .is_some_and(|key| failure.key == *key),
                            _ => self
                                .invocation_inventory
                                .get(self.completed_invocation_count as usize)
                                .is_some_and(|key| failure.key == *key),
                        }) => {}
            _ => {
                return Err(Error::Evidence(
                    "R2 native readiness outcome does not match its first-failure state".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Execute and publish the R2 readiness transaction using an injected driver.
/// This is intentionally crate-visible for fake-only state-machine tests; the
/// production wrapper below supplies the checked native driver and the actual
/// clean-tree resolver.
#[allow(clippy::too_many_arguments)]
pub(crate) fn publish_r2_native_readiness_at_with(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
    issue_status: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    code_resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    driver: &mut dyn R2NativeReadinessDriver,
) -> Result<ReadinessPublication> {
    let pre = code_resolver.measure()?;
    verify_reviewed_r2_code_state(&pre, &review)?;
    let admission = super::process::NativeAttemptAdmission::try_new_reviewed(
        inputs,
        profile,
        issue_status.clone(),
        &review,
    )?;
    let inventory = events::invocation_inventory(InvocationPhase::Readiness)?;
    events::validate_invocation_inventory(InvocationPhase::Readiness, inventory.keys())?;
    validate_r2_first_nine(inventory.keys())?;
    let cases = readiness_cases(inputs)?;
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().readiness())?;
    if super::process::amended_r2_inputs(inputs) {
        budget.enable_readiness_storage()?;
    }
    evidence::require_attempt_label_absent_creating_root(attempt_root, label)?;
    driver.reserve_output_prefix(label)?;
    let attempt = evidence::new_attempt_creating_root(attempt_root, label)?;
    let mut records = inventory
        .keys()
        .iter()
        .cloned()
        .map(|key| R2InvocationRecord {
            key,
            state: R2InvocationState::Unrun,
            artifact_sha256: None,
            proof: None,
        })
        .collect::<Vec<_>>();
    let mut first_failure = None;
    let mut completed = 0_u64;
    let mut last_post_child_code_state = None;
    let mut code_identity_failure = None;

    for (index, key) in inventory.keys().iter().enumerate() {
        let case_id = CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())?;
        let case = cases.get(&case_id).ok_or_else(|| {
            Error::case("R2 readiness inventory case is absent from the validated midpoint grid")
        })?;
        validate_readiness_request(case, usize::from(key.level()))?;
        let before_child = match measure_reviewed_r2_code_state(code_resolver, &review) {
            Ok(state) => state,
            Err(_) => {
                code_identity_failure = Some(R2CodeIdentityCheckpoint::BeforeChild);
                first_failure = Some(R2NativeFailure {
                    key: key.clone(),
                    code: R2NativeFailureCode::Identity,
                });
                budget.poison_after_terminal_failure();
                break;
            }
        };
        if budget.reserve_readiness_invocation().is_err() {
            first_failure = Some(R2NativeFailure {
                key: key.clone(),
                code: R2NativeFailureCode::Resource,
            });
            budget.poison_after_terminal_failure();
            break;
        }
        let reservations_before = budget.launch_count();
        let launches_before = budget.spawned_child_count();
        let mut proof = match driver.invoke(
            inputs,
            profile,
            &admission,
            key,
            case,
            &mut budget,
            &attempt,
        ) {
            Ok(proof) => proof,
            Err(error) => {
                if budget.spawned_child_count() == launches_before.saturating_add(1) {
                    match measure_reviewed_r2_code_state(code_resolver, &review) {
                        Ok(state) => last_post_child_code_state = Some(state),
                        Err(_) => {
                            code_identity_failure = Some(R2CodeIdentityCheckpoint::AfterFailedChild)
                        }
                    }
                }
                budget.poison_after_terminal_failure();
                first_failure = Some(R2NativeFailure {
                    key: key.clone(),
                    code: if code_identity_failure.is_some() {
                        R2NativeFailureCode::Identity
                    } else {
                        r2_failure_code(&error)
                    },
                });
                break;
            }
        };
        if budget.spawned_child_count() != launches_before.saturating_add(1)
            || budget.launch_count() != reservations_before.saturating_add(1)
        {
            return Err(Error::Evidence(
                "R2 driver returned a proof without exactly one checked child launch".into(),
            ));
        }
        let after_child = match measure_reviewed_r2_code_state(code_resolver, &review) {
            Ok(state) => state,
            Err(_) => {
                code_identity_failure = Some(R2CodeIdentityCheckpoint::AfterChild);
                first_failure = Some(R2NativeFailure {
                    key: key.clone(),
                    code: R2NativeFailureCode::Identity,
                });
                budget.poison_after_terminal_failure();
                break;
            }
        };
        let per_call_code_identity =
            reviewed_r2_code_identity(&before_child, &after_child, &review)?;
        last_post_child_code_state = Some(after_child);
        if proof
            .verify_for_invocation(key)
            .and_then(|()| proof.bind_reviewed_code_identity(per_call_code_identity))
            .is_err()
        {
            // A child did run, but its portable proof cannot be reserved for
            // this canonical key.  Retaining the staged tree is deliberate:
            // R2 permits deletion only after both the post-child identity
            // check and immutable artifact reservation succeed.
            budget.poison_after_terminal_failure();
            first_failure = Some(R2NativeFailure {
                key: key.clone(),
                code: R2NativeFailureCode::Identity,
            });
            break;
        }
        let artifact_bytes = serde_json::to_vec(&proof).map_err(|error| {
            Error::Evidence(format!(
                "R2 native invocation artifact serialization failed: {error}"
            ))
        })?;
        if budget
            .reserve_artifact(u64::try_from(artifact_bytes.len()).map_err(|_| {
                Error::Evidence("R2 native invocation artifact length overflows u64".into())
            })?)
            .is_err()
        {
            budget.poison_after_terminal_failure();
            first_failure = Some(R2NativeFailure {
                key: key.clone(),
                code: R2NativeFailureCode::Resource,
            });
            break;
        }
        let artifact_path = r2_invocation_artifact_path(key)?;
        attempt.write_new(&artifact_path, &artifact_bytes)?;
        records[index] = R2InvocationRecord {
            key: key.clone(),
            state: R2InvocationState::Launched,
            artifact_sha256: Some(sha256(
                &artifact_bytes,
                "R2 native invocation artifact sha256",
            )?),
            proof: Some(proof.clone()),
        };
        completed = completed
            .checked_add(1)
            .ok_or_else(|| Error::Evidence("R2 completed invocation count overflows u64".into()))?;
        if let Err(error) = proof.cleanup_staging(inputs) {
            budget.poison_after_terminal_failure();
            first_failure = Some(R2NativeFailure {
                key: key.clone(),
                code: R2NativeFailureCode::Cleanup,
            });
            let _ = error;
            break;
        }
        budget.release_readiness_staging_after_cleanup()?;
    }

    if code_identity_failure.is_none() && last_post_child_code_state.is_none() {
        match measure_reviewed_r2_code_state(code_resolver, &review) {
            Ok(state) => last_post_child_code_state = Some(state),
            Err(_) => {
                code_identity_failure = Some(R2CodeIdentityCheckpoint::BeforePublication);
                first_failure = Some(R2NativeFailure {
                    key: inventory.keys()[completed as usize].clone(),
                    code: R2NativeFailureCode::Identity,
                });
                budget.poison_after_terminal_failure();
            }
        }
    }
    let (recipe_evidence, code_identity_failure) = if let Some(checkpoint) = code_identity_failure {
        (
            None,
            Some(R2CodeIdentityFailureEvidence {
                checkpoint,
                input_manifest_sha256: inputs.original_bytes_sha256().clone(),
                profile_sha256: profile.profile_sha256().clone(),
                measured_clean_head_at_admission: pre.head.clone(),
                implementation_review: review,
                attempt_issue_status: issue_status,
            }),
        )
    } else {
        let post = last_post_child_code_state
            .as_ref()
            .ok_or_else(|| Error::Evidence("R2 terminal code measurement is absent".into()))?;
        let code_identity = reviewed_r2_code_identity(&pre, post, &review)?;
        (
            Some(NativeRecipeEvidenceBinding::try_new_reviewed(
                inputs,
                profile,
                issue_status,
                code_identity,
                review,
            )?),
            None,
        )
    };
    let outcome = if first_failure.is_none() && completed == 756 {
        Readiness::Ready
    } else {
        Readiness::Blocked
    };
    let report = R2NativeReadinessReport {
        format: "powerscope-cell-current-native-readiness-r2-v1",
        phase: "readiness",
        outcome,
        expected_invocation_count: 756,
        completed_invocation_count: completed,
        launched_invocation_count: budget.spawned_child_count(),
        reserved_invocation_count: budget.launch_count(),
        storage_reserved_byte_upper_bound: super::process::amended_r2_inputs(inputs)
            .then(|| budget.reserved_artifact_bytes()),
        output_prefix_label: label.to_owned(),
        output_prefix_was_absent_at_admission: true,
        attempt_label_was_absent_at_admission: true,
        invocation_inventory: inventory.keys().to_vec(),
        native_recipe_evidence: recipe_evidence,
        code_identity_failure,
        invocations: records,
        first_failure,
        accuracy_claim: R2AccuracyClaim::NotEvaluated,
    };
    report.validate()?;
    let summary = serde_json::to_vec(&report).map_err(|error| {
        Error::Evidence(format!(
            "R2 native readiness summary serialization failed: {error}"
        ))
    })?;
    let summary_bytes = u64::try_from(summary.len())
        .map_err(|_| Error::Evidence("R2 native readiness summary length overflows u64".into()))?;
    if budget.is_poisoned() {
        budget.reserve_terminal_summary(summary_bytes)?;
    } else {
        budget.reserve_summary(summary_bytes)?;
    }
    let summary_sha256 = sha256(&summary, "R2 native readiness summary sha256")?;
    let summary_len = u64::try_from(summary.len())
        .map_err(|_| Error::Evidence("R2 native readiness summary length overflows u64".into()))?;
    attempt.publish_native_readiness_summary(&summary)?;

    let readiness = match outcome {
        Readiness::Ready => {
            ReadinessReport::new(Readiness::Ready, 756, completed, BTreeSet::new())?
        }
        Readiness::Blocked => ReadinessReport::new(
            Readiness::Blocked,
            756,
            completed,
            BTreeSet::from([ReadinessBlocker::ReferenceRunnerFailed]),
        )?,
    };
    Ok(ReadinessPublication {
        readiness,
        portable_format: ReadinessPublicationFormat::NativeRecipeR2,
        attempt_label: attempt.label().to_owned(),
        summary_sha256,
        summary_len,
    })
}

/// The only production route for an R2 readiness attempt.  The CLI supplies
/// bounded file bytes for the two operator records; this function parses them
/// into closed types, measures the actual repository state, and uses the
/// checked fixed-ngspice driver.  It never accepts a caller-selected program,
/// deck, child cwd, or output directory.
pub fn publish_r2_native_readiness(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    attempt_issue_status_bytes: &[u8],
    implementation_review_bytes: &[u8],
) -> Result<ReadinessPublication> {
    let issue_status = parse_native_attempt_issue_status(attempt_issue_status_bytes)?;
    let review = NativeRecipeImplementationReview::parse(implementation_review_bytes)?;
    let repository_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(identity) = review.run_identity() {
        identity.verify_inputs(inputs, profile)?;
        let executable = std::env::current_exe()
            .map_err(|_| Error::approval("could not locate the running readiness executable"))?;
        identity.verify_executable(&executable)?;
    }
    verify_r2_governing_record_identities(&repository_root, &review)?;
    let mut resolver = RepositoryCodeIdentityResolver::new(repository_root);
    let interrupts = NativeInterruptGuard::register()?;
    let mut driver =
        CheckedR2NativeReadinessDriver::new(PathBuf::from("scratch/cell-current-native-runs"));
    driver.interrupted = interrupts.flag();
    publish_r2_native_readiness_at_with(
        inputs,
        profile,
        Path::new("scratch/cell-current"),
        label,
        issue_status,
        review,
        &mut resolver,
        &mut driver,
    )
}

/// Bind the review record to the actual checked-in governing bytes before any
/// R2 output label is reserved.  The closed review DTO already pins their
/// expected hashes; this read closes the otherwise forgeable gap between those
/// literals and the tree that would launch the fixed executable.
fn verify_r2_governing_record_identities(
    repository_root: &Path,
    review: &NativeRecipeImplementationReview,
) -> Result<()> {
    verify_regular_file_identity(
        &repository_root.join(R2_NATIVE_RECIPE_SPEC_PATH),
        review.native_recipe_spec_sha256(),
        "approved R2 native-recipe specification",
    )?;
    verify_regular_file_identity(
        &repository_root.join(R2_NATIVE_RECIPE_APPROVAL_PATH),
        review.native_recipe_approval_sha256(),
        "approved R2 native-recipe approval record",
    )
}

/// Route the fixed readiness command from its bounded operator records.  R1
/// retains its historical zero-call publisher and rejects R2-only files;
/// schema-version-2 inputs require both closed records before the production
/// driver can be selected.
pub fn publish_readiness(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    attempt_issue_status_bytes: Option<&[u8]>,
    implementation_review_bytes: Option<&[u8]>,
) -> Result<ReadinessPublication> {
    if inputs.native_input_recipe().is_some() {
        let issue_status = attempt_issue_status_bytes.ok_or_else(|| {
            Error::Approval(
                "R2 readiness requires a bounded attempt-time issue-status record".into(),
            )
        })?;
        let review = implementation_review_bytes.ok_or_else(|| {
            Error::Approval(
                "R2 readiness requires a bounded independent implementation-review record".into(),
            )
        })?;
        return publish_r2_native_readiness(inputs, profile, label, issue_status, review);
    }
    if attempt_issue_status_bytes.is_some() || implementation_review_bytes.is_some() {
        return Err(Error::Approval(
            "historical R1 readiness rejects R2-only issue-status or implementation-review records"
                .into(),
        ));
    }
    publish_blocked_readiness(inputs, profile, label)
}

/// Resolve the exact committed implementation and a fail-closed summary of
/// the worktree without handing arbitrary shell text to a native child.
struct RepositoryCodeIdentityResolver {
    repository_root: PathBuf,
}

impl RepositoryCodeIdentityResolver {
    fn new(repository_root: PathBuf) -> Self {
        Self { repository_root }
    }

    fn git_output(&self, arguments: &[&str]) -> Result<Vec<u8>> {
        let output = Command::new("git")
            .args(arguments)
            .current_dir(&self.repository_root)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .map_err(|error| {
                Error::Approval(format!(
                    "could not measure the reviewed R2 repository identity: {error}"
                ))
            })?;
        if !output.status.success() {
            return Err(Error::Approval(
                "could not measure the reviewed R2 repository identity".into(),
            ));
        }
        Ok(output.stdout)
    }
}

impl NativeRecipeCodeIdentityResolver for RepositoryCodeIdentityResolver {
    fn measure(&mut self) -> Result<NativeRecipeMeasuredCodeState> {
        let head = self.git_output(&["rev-parse", "--verify", "HEAD"])?;
        let head = std::str::from_utf8(&head)
            .map_err(|_| Error::Approval("repository HEAD is not UTF-8".into()))?
            .strip_suffix('\n')
            .ok_or_else(|| Error::Approval("repository HEAD is missing its newline".into()))?
            .to_owned();
        let status =
            self.git_output(&["status", "--porcelain=v1", "-z", "--untracked-files=all"])?;
        let (tracked_changes_present, untracked_paths) = parse_porcelain_worktree_status(&status)?;
        let untracked_files =
            measure_reviewed_non_build_untracked_files(&self.repository_root, &untracked_paths)?;
        NativeRecipeMeasuredCodeState::try_new(head, tracked_changes_present, untracked_files)
    }
}

fn parse_porcelain_worktree_status(status: &[u8]) -> Result<(bool, Vec<String>)> {
    let mut entries = status
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty());
    let mut tracked_changes_present = false;
    let mut untracked_paths = Vec::new();
    while let Some(entry) = entries.next() {
        if entry.len() < 4 || entry[2] != b' ' {
            return Err(Error::Approval(
                "repository status has an unsupported porcelain-v1 record".into(),
            ));
        }
        let x = entry[0];
        let y = entry[1];
        if x == b'?' && y == b'?' {
            let path = std::str::from_utf8(&entry[3..]).map_err(|_| {
                Error::Approval("repository status has a non-UTF-8 untracked path".into())
            })?;
            untracked_paths.push(path.to_owned());
            continue;
        }
        tracked_changes_present = true;
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            let _old_path = entries.next().ok_or_else(|| {
                Error::Approval("repository status has a truncated rename/copy record".into())
            })?;
        }
    }
    untracked_paths.sort();
    for path in &untracked_paths {
        ReviewedNonBuildUntrackedFile::validate_relative_path(
            path,
            "repository status untracked non-build file path",
        )
        .map_err(|_| {
            Error::Approval(
                "repository status includes an untracked path outside the reviewed exact non-build file form".into(),
            )
        })?;
    }
    Ok((tracked_changes_present, untracked_paths))
}

/// Measure each exact untracked exception as a no-follow regular file before
/// it can be compared to the independently reviewed allowlist.  The status
/// parser has already rejected all non-Graphify path classes; this function
/// additionally rejects directory entries, symlinks, hard links, and byte
/// growth while hashing.  It is called for the clean state before every child
/// and after every child, so an added, removed, type-changed, or changed file
/// cannot remain invisible to the code-identity proof.
fn measure_reviewed_non_build_untracked_files(
    repository_root: &Path,
    relative_paths: &[String],
) -> Result<Vec<ReviewedNonBuildUntrackedFile>> {
    let mut total_bytes = 0_u64;
    let mut files = Vec::with_capacity(relative_paths.len());
    for relative_path in relative_paths {
        ReviewedNonBuildUntrackedFile::validate_relative_path(
            relative_path,
            "repository status untracked non-build file path",
        )?;
        let (sha256, bytes) =
            hash_reviewed_non_build_untracked_file(repository_root, relative_path)?;
        total_bytes = total_bytes.checked_add(bytes).ok_or_else(|| {
            Error::Approval("reviewed non-build file byte counter overflowed".into())
        })?;
        if total_bytes > MAX_REVIEWED_NON_BUILD_UNTRACKED_TOTAL_BYTES {
            return Err(Error::Approval(
                "reviewed non-build untracked files exceed their bounded aggregate size".into(),
            ));
        }
        files.push(ReviewedNonBuildUntrackedFile::try_new(
            relative_path.clone(),
            sha256,
            "repository status untracked non-build file path",
        )?);
    }
    Ok(files)
}

fn hash_reviewed_non_build_untracked_file(
    repository_root: &Path,
    relative_path: &str,
) -> Result<(Sha256, u64)> {
    let path = checked_reviewed_non_build_untracked_file_path(repository_root, relative_path)?;
    let metadata = fs::symlink_metadata(&path).map_err(|error| {
        Error::Approval(format!(
            "could not inspect reviewed non-build untracked file {relative_path}: {error}"
        ))
    })?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() > MAX_REVIEWED_NON_BUILD_UNTRACKED_FILE_BYTES
    {
        return Err(Error::Approval(
            "reviewed non-build allowlist entry is not a bounded regular non-symlink file".into(),
        ));
    }
    #[cfg(unix)]
    if {
        use std::os::unix::fs::MetadataExt;
        metadata.nlink() != 1
    } {
        return Err(Error::Approval(
            "reviewed non-build allowlist entry is not a private single-link file".into(),
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(&path).map_err(|error| {
        Error::Approval(format!(
            "could not open reviewed non-build untracked file {relative_path} safely: {error}"
        ))
    })?;
    let opened = file.metadata().map_err(|error| {
        Error::Approval(format!(
            "could not inspect opened reviewed non-build untracked file {relative_path}: {error}"
        ))
    })?;
    if !opened.is_file() || opened.len() > MAX_REVIEWED_NON_BUILD_UNTRACKED_FILE_BYTES {
        return Err(Error::Approval(
            "reviewed non-build allowlist entry changed to an unsafe type or size while it was checked".into(),
        ));
    }
    #[cfg(unix)]
    if {
        use std::os::unix::fs::MetadataExt;
        opened.nlink() != 1
    } {
        return Err(Error::Approval(
            "reviewed non-build allowlist entry changed to a hard-linked file while it was checked"
                .into(),
        ));
    }
    let mut digest = DigestSha256::new();
    let mut bytes = 0_u64;
    let mut buffer = [0_u8; 8192];
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            Error::Approval(format!(
                "could not read reviewed non-build untracked file {relative_path}: {error}"
            ))
        })?;
        if count == 0 {
            break;
        }
        bytes = bytes
            .checked_add(u64::try_from(count).map_err(|_| {
                Error::Approval("reviewed non-build file read count overflows u64".into())
            })?)
            .ok_or_else(|| {
                Error::Approval("reviewed non-build file byte counter overflowed".into())
            })?;
        if bytes > MAX_REVIEWED_NON_BUILD_UNTRACKED_FILE_BYTES {
            return Err(Error::Approval(
                "reviewed non-build allowlist entry exceeds its configured byte cap".into(),
            ));
        }
        digest.update(&buffer[..count]);
    }
    Ok((
        Sha256::try_new(
            format!("{:x}", digest.finalize()),
            "reviewed non-build untracked file sha256",
        )?,
        bytes,
    ))
}

fn checked_reviewed_non_build_untracked_file_path(
    repository_root: &Path,
    relative_path: &str,
) -> Result<PathBuf> {
    ReviewedNonBuildUntrackedFile::validate_relative_path(
        relative_path,
        "reviewed non-build untracked file path",
    )?;
    let mut current = repository_root.to_path_buf();
    let components = Path::new(relative_path).components().collect::<Vec<_>>();
    for (index, component) in components.iter().enumerate() {
        let std::path::Component::Normal(component) = component else {
            return Err(Error::Approval(
                "reviewed non-build untracked file path contains an unsafe component".into(),
            ));
        };
        current.push(component);
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            Error::Approval(format!(
                "could not inspect reviewed non-build path component {relative_path}: {error}"
            ))
        })?;
        if metadata.file_type().is_symlink() {
            return Err(Error::Approval(
                "reviewed non-build allowlist entry contains a symlink component".into(),
            ));
        }
        if index + 1 == components.len() {
            if !metadata.is_file() {
                return Err(Error::Approval(
                    "reviewed non-build allowlist entry is not an exact regular file".into(),
                ));
            }
        } else if !metadata.is_dir() {
            return Err(Error::Approval(
                "reviewed non-build allowlist entry has a non-directory ancestor".into(),
            ));
        }
    }
    Ok(current)
}

/// The production R2 call driver owns a separately reserved output prefix and
/// creates one exclusive private directory for every fixed invocation.
struct CheckedR2NativeReadinessDriver {
    output_root: PathBuf,
    output_prefix: Option<PathBuf>,
    next_call: u64,
    collect_numerical: bool,
    numerical_failure: Option<serde_json::Value>,
    reusable: Option<R2ReusableNativeOutput>,
    interrupted: Arc<AtomicBool>,
}

impl CheckedR2NativeReadinessDriver {
    fn new(output_root: PathBuf) -> Self {
        Self {
            output_root,
            output_prefix: None,
            next_call: 0,
            collect_numerical: false,
            numerical_failure: None,
            reusable: None,
            interrupted: Arc::new(AtomicBool::new(false)),
        }
    }

    fn next_private_run_directory(&mut self) -> Result<PathBuf> {
        let prefix = self.output_prefix.as_ref().ok_or_else(|| {
            Error::Process("R2 native output prefix was not reserved before dispatch".into())
        })?;
        let ordinal = self.next_call;
        self.next_call = self
            .next_call
            .checked_add(1)
            .ok_or_else(|| Error::Process("R2 native run-directory ordinal overflowed".into()))?;
        let run_dir = prefix.join(format!("call-{ordinal:04}"));
        fs::create_dir(&run_dir).map_err(|error| {
            Error::Process(format!(
                "could not exclusively create R2 native run directory: {error}"
            ))
        })?;
        set_private_r2_directory_permissions(&run_dir)?;
        Ok(run_dir)
    }
}

impl R2NativeReadinessDriver for CheckedR2NativeReadinessDriver {
    fn reserve_output_prefix(&mut self, label: &str) -> Result<()> {
        if self.output_prefix.is_some() {
            return Err(Error::Process(
                "R2 native output prefix was reserved more than once".into(),
            ));
        }
        if !is_safe_r2_label(label) {
            return Err(Error::Process("R2 native output label is unsafe".into()));
        }
        ensure_private_r2_directory_path(&self.output_root)?;
        let prefix = self.output_root.join(label);
        match fs::symlink_metadata(&prefix) {
            Ok(_) => {
                return Err(Error::Process(
                    "R2 native output prefix is already present and cannot be reused".into(),
                ))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Error::Process(format!(
                    "could not inspect R2 native output prefix: {error}"
                )))
            }
        }
        fs::create_dir(&prefix).map_err(|error| {
            Error::Process(format!(
                "could not reserve R2 native output prefix: {error}"
            ))
        })?;
        set_private_r2_directory_permissions(&prefix)?;
        self.output_prefix = Some(prefix);
        Ok(())
    }

    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        admission: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<R2NativeInvocationProof> {
        self.invoke_reference(inputs, profile, admission, key, case, budget, attempt)
            .map(|(proof, _)| proof)
    }
}

impl CheckedR2NativeReadinessDriver {
    #[allow(clippy::too_many_arguments)]
    fn invoke_reference(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        admission: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        let call_ordinal = self.next_call;
        let run_dir = self.next_private_run_directory()?;
        let staged_tree_index = stage_native_sources(inputs, &run_dir)?;
        let rendered = render_checked_deck(inputs, profile, case, usize::from(key.level()))?;
        let deck_bytes = rendered.bytes().to_vec();
        let invocation = rendered.into_invocation();
        let deck_sha256 = invocation.deck_sha256().clone();
        write_checked_native_deck(&run_dir, &deck_bytes, &deck_sha256)?;
        let checked = CheckedRunInputs::try_new(
            inputs,
            Path::new(super::process::r2_executable_path(inputs)),
            &run_dir,
            deck_sha256.clone(),
        )?;
        let process = run_checked_native(
            &checked,
            profile,
            &run_dir,
            budget,
            &self.interrupted,
            Some(admission),
        )?;
        let streams = retain_r2_child_completion(
            inputs,
            profile,
            key,
            &deck_sha256,
            &process,
            &run_dir,
            &staged_tree_index,
            admission.records_failures() && self.collect_numerical,
            attempt,
            budget,
            &mut self.numerical_failure,
        )?;
        let direct_settings = validate_retained_r2_diagnostics(
            inputs,
            profile,
            key,
            process.stdout(),
            process.stderr(),
            &streams,
            attempt,
            budget,
        )?;
        let effective_settings = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            inputs,
            profile,
            key.level(),
            direct_settings.clone(),
        )?;
        let context = RunContext::from_canonical_invocation(
            invocation,
            inputs,
            profile,
            effective_settings.clone(),
        )?;
        let raw = read_checked_native_raw(&run_dir, &process, budget.raw_byte_cap())
            .map_err(|error| Error::Trace(format!("R2 raw identity: {error}")))?;
        let mut numerical = false;
        let parsed = parse_retained_r2_trace_classified(
            &raw,
            case,
            profile,
            &context,
            key,
            attempt,
            budget,
            &mut numerical,
        );
        let trace = match parsed {
            Ok(trace) => trace,
            Err(error) if numerical && self.collect_numerical => {
                let raw_sha256 = sha256(&raw, "failed numerical reference")?;
                if Some(&raw_sha256) != process.raw_sha256() {
                    return Err(Error::Evidence(
                        "failed numerical raw identity changed".into(),
                    ));
                }
                cleanup_staged_native_sources(inputs, &run_dir, &staged_tree_index)?;
                budget.release_readiness_staging_after_cleanup()?;
                self.numerical_failure = Some(serde_json::json!({
                    "raw_sha256": raw_sha256, "deck_sha256": deck_sha256,
                    "staged_tree_index": staged_tree_index,
                    "direct_settings": direct_settings,
                    "effective_settings": effective_settings,
                    "trace_failure_artifact": checked_native_artifact_path(profile, key)?.with_extension("trace-failure.json"),
                }));
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        let provenance = trace.provenance();
        if provenance.raw_sha256()
            != process.raw_sha256().ok_or_else(|| {
                Error::Trace("R2 checked native process did not retain a raw identity".into())
            })?
        {
            return Err(Error::Trace(
                "R2 strict raw parse does not bind the checked child raw identity".into(),
            ));
        }
        let parsed_raw_component_sha256 = provenance
            .parsed_raw_component_sha256()
            .ok_or_else(|| Error::Trace("R2 strict raw parse omitted its component proof".into()))?
            .clone();
        let maximum_step_observation =
            provenance
                .native_maximum_step_observation()
                .ok_or_else(|| {
                    Error::Trace("R2 strict raw parse omitted its maximum-step observation".into())
                })?;
        let wall_elapsed_ns = u64::try_from(process.elapsed().as_nanos()).map_err(|_| {
            Error::Process("native wall duration exceeds the evidence range".into())
        })?;
        if self.collect_numerical {
            self.reusable = Some(R2ReusableNativeOutput {
                source_key: key.clone(),
                source_call_ordinal: usize::try_from(call_ordinal)
                    .map_err(|_| Error::Process("R2 native call ordinal overflowed".into()))?,
                run_dir: run_dir.clone(),
                deck_sha256: deck_sha256.clone(),
                raw_sha256: provenance.raw_sha256().clone(),
                staged_tree_index: staged_tree_index.clone(),
                stdout: process.stdout().into(),
                stderr: process.stderr().into(),
                native_process_wall_elapsed_ns: Some(wall_elapsed_ns),
            });
        }
        let mut proof = R2NativeInvocationProof::from_checked_components(
            key.clone(),
            staged_tree_index,
            deck_sha256,
            provenance.raw_sha256().clone(),
            parsed_raw_component_sha256,
            direct_settings,
            effective_settings,
            maximum_step_observation,
            Some(run_dir),
        )?;
        proof.native_process_wall_elapsed_ns = Some(wall_elapsed_ns);
        Ok((proof, trace))
    }

    /// Answer a request from an earlier successful child of this attempt whose
    /// rendered deck is byte-identical. Only staging and the ngspice child are
    /// skipped: the request's own deck is rendered and compared, the retained
    /// streams are copied under this key and re-validated for its event, and
    /// the verified raw file is strictly re-parsed for this case and context.
    #[allow(clippy::too_many_arguments)]
    fn reuse_reference(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        key: &InvocationKey,
        case: &Case,
        source: &R2ReusableNativeOutput,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        if !budget.is_reuse_call() {
            return Err(Error::Process(
                "reused calibration output requires a reuse reservation".into(),
            ));
        }
        let rendered = render_checked_deck(inputs, profile, case, usize::from(key.level()))?;
        let invocation = rendered.into_invocation();
        let deck_sha256 = invocation.deck_sha256().clone();
        if deck_sha256 != source.deck_sha256 {
            return Err(Error::Evidence(
                "reused native output does not match the request's exact deck".into(),
            ));
        }
        let streams =
            retain_r2_diagnostic_streams(attempt, key, &source.stdout, &source.stderr, budget)?;
        let direct_settings = validate_retained_r2_diagnostics(
            inputs,
            profile,
            key,
            &source.stdout,
            &source.stderr,
            &streams,
            attempt,
            budget,
        )?;
        let effective_settings = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            inputs,
            profile,
            key.level(),
            direct_settings.clone(),
        )?;
        let context = RunContext::from_canonical_invocation(
            invocation,
            inputs,
            profile,
            effective_settings.clone(),
        )?;
        let raw = super::process::read_verified_native_raw(
            &source.run_dir,
            &source.raw_sha256,
            budget.raw_byte_cap(),
        )
        .map_err(|error| Error::Trace(format!("R2 reused raw identity: {error}")))?;
        let reused = R2ReusedNativeCall {
            source_invocation_key: source.source_key.clone(),
            source_call_ordinal: source.source_call_ordinal,
        };
        let mut numerical = false;
        let parsed = parse_retained_r2_trace_classified(
            &raw,
            case,
            profile,
            &context,
            key,
            attempt,
            budget,
            &mut numerical,
        );
        let trace = match parsed {
            Ok(trace) => trace,
            Err(error) if numerical && self.collect_numerical => {
                self.numerical_failure = Some(serde_json::json!({
                    "raw_sha256": source.raw_sha256, "deck_sha256": deck_sha256,
                    "staged_tree_index": source.staged_tree_index,
                    "direct_settings": direct_settings,
                    "effective_settings": effective_settings,
                    "reused_native_call": reused,
                    "trace_failure_artifact": checked_native_artifact_path(profile, key)?.with_extension("trace-failure.json"),
                }));
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        let provenance = trace.provenance();
        if *provenance.raw_sha256() != source.raw_sha256 {
            return Err(Error::Trace(
                "R2 strict raw parse does not bind the reused raw identity".into(),
            ));
        }
        let parsed_raw_component_sha256 = provenance
            .parsed_raw_component_sha256()
            .ok_or_else(|| Error::Trace("R2 strict raw parse omitted its component proof".into()))?
            .clone();
        let maximum_step_observation =
            provenance
                .native_maximum_step_observation()
                .ok_or_else(|| {
                    Error::Trace("R2 strict raw parse omitted its maximum-step observation".into())
                })?;
        let mut proof = R2NativeInvocationProof::from_checked_components(
            key.clone(),
            source.staged_tree_index.clone(),
            deck_sha256,
            provenance.raw_sha256().clone(),
            parsed_raw_component_sha256,
            direct_settings,
            effective_settings,
            maximum_step_observation,
            None,
        )?;
        proof.reused_native_call = Some(reused);
        proof.native_process_wall_elapsed_ns = source.native_process_wall_elapsed_ns;
        Ok((proof, trace))
    }
}

#[derive(Debug, Serialize)]
struct RetainedDiagnosticStream {
    artifact_path: PathBuf,
    sha256: Sha256,
    byte_len: u64,
}

#[derive(Debug, Serialize)]
struct RetainedR2DiagnosticStreams {
    stdout: RetainedDiagnosticStream,
    stderr: RetainedDiagnosticStream,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2DiagnosticFailureStage {
    ParseOutput,
    BindEffectiveSettings,
}

#[derive(Serialize)]
struct R2DiagnosticFailureRecord<'a> {
    format: &'static str,
    invocation_key: &'a InvocationKey,
    input_manifest_sha256: &'a Sha256,
    profile_sha256: &'a Sha256,
    stage: R2DiagnosticFailureStage,
    reason: String,
    streams: &'a RetainedR2DiagnosticStreams,
}

// Save exact bytes (including non-UTF8 or malformed output) before interpreting
// them. Paths derive only from the canonical key; write_new retains the existing
// no-follow directory anchor, exclusive creation and durable-file boundary.
fn retain_r2_diagnostic_streams(
    attempt: &evidence::Attempt,
    key: &InvocationKey,
    stdout: &[u8],
    stderr: &[u8],
    budget: &mut AttemptBudget,
) -> Result<RetainedR2DiagnosticStreams> {
    let base = checked_native_artifact_path_for(None, key)?;
    retain_r2_diagnostic_streams_at(attempt, base, stdout, stderr, budget)
}

fn retain_r2_diagnostic_streams_at(
    attempt: &evidence::Attempt,
    base: PathBuf,
    stdout: &[u8],
    stderr: &[u8],
    budget: &mut AttemptBudget,
) -> Result<RetainedR2DiagnosticStreams> {
    if stdout.len() > evidence::MAX_CASE_ARTIFACT_BYTES
        || stderr.len() > evidence::MAX_CASE_ARTIFACT_BYTES
    {
        return Err(Error::Evidence(
            "native diagnostic stream exceeds the evidence byte cap".into(),
        ));
    }
    budget.reserve_native_diagnostic_streams(stdout.len() as u64, stderr.len() as u64)?;
    let retain = |extension: &str, bytes: &[u8]| -> Result<RetainedDiagnosticStream> {
        let artifact_path = base.with_extension(extension);
        attempt.write_new(&artifact_path, bytes)?;
        Ok(RetainedDiagnosticStream {
            artifact_path,
            sha256: sha256(bytes, "retained native diagnostic stream")?,
            byte_len: bytes.len() as u64,
        })
    };
    Ok(RetainedR2DiagnosticStreams {
        stdout: retain("stdout.txt", stdout)?,
        stderr: retain("stderr.txt", stderr)?,
    })
}

/// Retain a checked child's streams and completion facts before its output is
/// used. `record_pilot_failure` is set only for an admitted pilot's pooled
/// call. Then a contained timeout or a recognized ngspice convergence abort,
/// once its failure record is retained, its staged sources removed and its
/// staging released, is described in `recorded` so the attempt can continue.
/// Every other failure, including a failure to retain that record, returns an
/// error with `recorded` untouched.
#[allow(clippy::too_many_arguments)]
fn retain_r2_child_completion(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    key: &InvocationKey,
    deck_sha256: &Sha256,
    process: &super::process::ProcessResult,
    run_dir: &Path,
    staged_tree_index: &StagedNativeSourceIndex,
    record_pilot_failure: bool,
    attempt: &evidence::Attempt,
    budget: &mut AttemptBudget,
    recorded: &mut Option<serde_json::Value>,
) -> Result<RetainedR2DiagnosticStreams> {
    let streams = retain_r2_diagnostic_streams_at(
        attempt,
        checked_native_artifact_path(profile, key)?,
        process.stdout(),
        process.stderr(),
        budget,
    )?;
    let Some(failure) = retain_r2_process_completion(
        inputs,
        profile,
        key,
        deck_sha256,
        process,
        &streams,
        attempt,
        budget,
    )?
    else {
        return Ok(streams);
    };
    let kind = if process.is_contained_timeout() {
        Some("child_timeout")
    } else if process.is_solver_convergence_abort() {
        Some("solver_abort")
    } else {
        None
    };
    if let Some(kind) = kind.filter(|_| record_pilot_failure && !budget.is_poisoned()) {
        cleanup_staged_native_sources(inputs, run_dir, staged_tree_index)?;
        budget.release_readiness_staging_after_cleanup()?;
        *recorded = Some(serde_json::json!({
            "kind": kind,
            "exit_code": process.exit_status().and_then(|status| status.code()),
            "deck_sha256": deck_sha256,
            "raw_sha256": process.raw_sha256(),
            "staged_tree_index": staged_tree_index,
            "elapsed_s": process.elapsed().as_secs_f64(),
            "required_sigkill": process.required_sigkill(),
            "process_failure_artifact": checked_native_artifact_path(profile, key)?.with_extension("process-failure.json"),
        }));
    }
    Err(failure)
}

// Retain controlled completion facts for a failed child. `Ok(None)`: the child
// succeeded. `Ok(Some(failure))`: its record was retained and `failure` is the
// hard error to report. `Err`: the record itself could not be retained. A
// missing raw hash stays diagnostic-only and can never form a reference proof.
#[allow(clippy::too_many_arguments)]
fn retain_r2_process_completion(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    key: &InvocationKey,
    deck_sha256: &Sha256,
    process: &super::process::ProcessResult,
    streams: &RetainedR2DiagnosticStreams,
    attempt: &evidence::Attempt,
    budget: &mut AttemptBudget,
) -> Result<Option<Error>> {
    let status = process.exit_status();
    let reason = if process.timed_out() {
        "R2 checked native child exceeded its timeout"
    } else if process.interrupted() {
        "R2 checked native child was interrupted"
    } else if process.required_sigkill() {
        "R2 checked native child required SIGKILL"
    } else if let Some(error) = process.stream_cleanup_error() {
        error
    } else if status.is_none() {
        "R2 checked native child did not start"
    } else if !status.unwrap().success() {
        "R2 checked native child exited unsuccessfully"
    } else {
        return Ok(None);
    };
    #[cfg(unix)]
    let signal = {
        use std::os::unix::process::ExitStatusExt;
        status.and_then(|value| value.signal())
    };
    #[cfg(not(unix))]
    let signal: Option<i32> = None;
    let record = serde_json::json!({
        "format": "powerscope-native-process-failure-v1",
        "invocation_key": key,
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "profile_sha256": profile.profile_sha256(),
        "deck_sha256": deck_sha256,
        "raw_sha256": process.raw_sha256(),
        "started": status.is_some(),
        "exit_code": status.and_then(|value| value.code()),
        "signal": signal,
        "timed_out": process.timed_out(),
        "interrupted": process.interrupted(),
        "required_sigkill": process.required_sigkill(),
        "stream_cleanup_error": process.stream_cleanup_error(),
        "elapsed_s": process.elapsed().as_secs_f64(),
        "reason": reason,
        "streams": streams,
    });
    let bytes = serde_json::to_vec(&record)
        .map_err(|_| Error::Evidence("process failure serialization failed".into()))?;
    budget.reserve_native_process_failure(bytes.len() as u64)?;
    attempt.write_new(
        &checked_native_artifact_path(profile, key)?.with_extension("process-failure.json"),
        &bytes,
    )?;
    Ok(Some(Error::Process(reason.into())))
}

#[allow(clippy::too_many_arguments)]
fn validate_retained_r2_diagnostics(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    key: &InvocationKey,
    stdout: &[u8],
    stderr: &[u8],
    streams: &RetainedR2DiagnosticStreams,
    attempt: &evidence::Attempt,
    budget: &mut AttemptBudget,
) -> Result<DirectSourceRuntimeSettingsEvidence> {
    let case = super::CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())?;
    let result = parse_native_diagnostic_with_format(
        stdout,
        stderr,
        NativeDiagnosticFormat::for_inputs(inputs),
    )
    .map_err(|error| (R2DiagnosticFailureStage::ParseOutput, error))
    .and_then(|diagnostic| {
        diagnostic
            .r2_direct_source_settings_for_case(inputs, profile, &case, usize::from(key.level()))
            .map_err(|error| (R2DiagnosticFailureStage::BindEffectiveSettings, error))
    });
    match result {
        Ok(settings) => Ok(settings),
        Err((stage, error)) => {
            // These two validators return controlled explanations and fixed
            // field labels, never the rejected native text. Keep that contract
            // separate from the private raw streams and bound the reason too.
            let reason = error.to_string();
            if reason.len() > 4096 {
                return Err(Error::Evidence(
                    "native diagnostic failure explanation exceeds its byte cap".into(),
                ));
            }
            let record = R2DiagnosticFailureRecord {
                format: "powerscope-native-diagnostic-failure-v1",
                invocation_key: key,
                input_manifest_sha256: inputs.original_bytes_sha256(),
                profile_sha256: profile.profile_sha256(),
                stage,
                reason,
                streams,
            };
            let bytes = serde_json::to_vec(&record).map_err(|_| {
                Error::Evidence("native diagnostic failure serialization failed".into())
            })?;
            budget.reserve_artifact(bytes.len() as u64)?;
            attempt.write_new(
                &checked_native_artifact_path(profile, key)?
                    .with_extension("diagnostic-failure.json"),
                &bytes,
            )?;
            Err(Error::Process(format!("R2_DIAGNOSTIC: {error}")))
        }
    }
}

#[derive(Serialize)]
struct R2TraceFailureRecord<'a> {
    format: &'static str,
    invocation_key: &'a InvocationKey,
    input_manifest_sha256: &'a Sha256,
    profile_sha256: &'a Sha256,
    deck_sha256: &'a Sha256,
    raw_sha256: Sha256,
    reason: String,
}

fn parse_retained_r2_trace(
    raw: &[u8],
    case: &Case,
    profile: &ReferenceProfile,
    context: &RunContext,
    key: &InvocationKey,
    attempt: &evidence::Attempt,
    budget: &mut AttemptBudget,
) -> Result<Trace> {
    parse_retained_r2_trace_classified(
        raw, case, profile, context, key, attempt, budget, &mut false,
    )
}

#[allow(clippy::too_many_arguments)]
fn parse_retained_r2_trace_classified(
    raw: &[u8],
    case: &Case,
    profile: &ReferenceProfile,
    context: &RunContext,
    key: &InvocationKey,
    attempt: &evidence::Attempt,
    budget: &mut AttemptBudget,
    numerical: &mut bool,
) -> Result<Trace> {
    match super::trace::parse_trace_classified(raw, case, profile, context, numerical) {
        Ok(trace) => Ok(trace),
        Err(error) => {
            // The strict trace reader reports controlled labels, not rejected
            // raw text. Keep its reason and exact input/deck/raw identities
            // before the coordinator publishes the terminal trace failure.
            let was_numerical = *numerical;
            *numerical = false;
            let reason = error.to_string();
            if reason.len() > 4096 {
                return Err(Error::Evidence(
                    "trace failure explanation exceeds its byte cap".into(),
                ));
            }
            let record = R2TraceFailureRecord {
                format: "powerscope-native-trace-failure-v1",
                invocation_key: key,
                input_manifest_sha256: context.source_sha256(),
                profile_sha256: context.profile_sha256(),
                deck_sha256: context.deck_sha256(),
                raw_sha256: sha256(raw, "retained failed native trace")?,
                reason,
            };
            let bytes = serde_json::to_vec(&record)
                .map_err(|_| Error::Evidence("trace failure serialization failed".into()))?;
            budget.reserve_artifact(bytes.len() as u64)?;
            attempt.write_new(
                &checked_native_artifact_path(profile, key)?.with_extension("trace-failure.json"),
                &bytes,
            )?;
            *numerical = was_numerical;
            Err(error)
        }
    }
}

fn is_safe_r2_label(label: &str) -> bool {
    !label.is_empty()
        && label != "."
        && label != ".."
        && label.len() <= 128
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn ensure_private_r2_directory_path(root: &Path) -> Result<()> {
    if root.is_absolute() {
        return Err(Error::Process(
            "R2 native output root must remain a fixed relative path".into(),
        ));
    }
    let mut current = PathBuf::new();
    for component in root.components() {
        let std::path::Component::Normal(component) = component else {
            return Err(Error::Process(
                "R2 native output root contains an unsafe path component".into(),
            ));
        };
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_dir() => {}
            Ok(_) => {
                return Err(Error::Process(
                    "R2 native output root contains a non-directory or symlink component".into(),
                ))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(|error| {
                    Error::Process(format!(
                        "could not create private R2 native output root component: {error}"
                    ))
                })?;
                set_private_r2_directory_permissions(&current)?;
            }
            Err(error) => {
                return Err(Error::Process(format!(
                    "could not inspect private R2 native output root component: {error}"
                )))
            }
        }
    }
    Ok(())
}

fn set_private_r2_directory_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|error| {
            Error::Process(format!(
                "could not restrict private R2 native output directory: {error}"
            ))
        })?;
    }
    Ok(())
}

fn r2_invocation_artifact_path(key: &InvocationKey) -> Result<PathBuf> {
    let kind = match key.kind() {
        CaseKind::Calibration => "calibration",
        CaseKind::CalibrationInitialControl => "calibration_initial_control",
        CaseKind::CalibrationFinalControl => "calibration_final_control",
        // Pilot keys exist only in the calibration phase (`InvocationKey`).
        CaseKind::Pilot => "pilot",
        CaseKind::PilotInitialControl => "pilot_initial_control",
        CaseKind::PilotFinalControl => "pilot_final_control",
        _ => {
            return Err(Error::case(
                "R2 readiness cannot create a held-out artifact path",
            ))
        }
    };
    let phase = match key.phase() {
        InvocationPhase::Readiness => "readiness",
        InvocationPhase::Calibration => "calibration",
        InvocationPhase::Acceptance => {
            return Err(Error::case("R2 invocation path cannot use acceptance"))
        }
    };
    Ok(PathBuf::from(format!(
        "invocations/{phase}/event-{:02}-{kind}-slew-{}-load-{}/level-{}.json",
        key.event().get(),
        key.slew_index(),
        key.load_index(),
        key.level(),
    )))
}

fn validate_r2_first_nine(keys: &[InvocationKey]) -> Result<()> {
    if keys.len() != 756 {
        return Err(Error::case(
            "R2 readiness first-nine check requires all 756 keys",
        ));
    }
    let kinds = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ];
    let expected = kinds
        .into_iter()
        .flat_map(|kind| {
            (0..3).map(move |level| {
                InvocationKey::try_new(
                    InvocationPhase::Readiness,
                    super::EventId::try_new(0)?,
                    1,
                    1,
                    kind,
                    level,
                )
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if keys[..9] != expected {
        return Err(Error::case(
            "R2 readiness inventory does not start with the exact nine-call inverter midpoint pilot",
        ));
    }
    Ok(())
}

fn verify_reviewed_r2_code_state(
    state: &NativeRecipeMeasuredCodeState,
    review: &NativeRecipeImplementationReview,
) -> Result<()> {
    if state.head != review.implementation_commit()
        || state.tracked_changes_present
        || state.untracked_files != review.reviewed_non_build_untracked_allowlist()
    {
        return Err(Error::Approval(
            "R2 native readiness requires the independently reviewed clean commit and exact reviewed untracked allowlist".into(),
        ));
    }
    Ok(())
}

fn measure_reviewed_r2_code_state(
    resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    review: &NativeRecipeImplementationReview,
) -> Result<NativeRecipeMeasuredCodeState> {
    let state = resolver.measure()?;
    verify_reviewed_r2_code_state(&state, review)?;
    Ok(state)
}

fn reviewed_r2_code_identity(
    pre: &NativeRecipeMeasuredCodeState,
    post: &NativeRecipeMeasuredCodeState,
    review: &NativeRecipeImplementationReview,
) -> Result<NativeRecipeCodeIdentity> {
    verify_reviewed_r2_code_state(pre, review)?;
    verify_reviewed_r2_code_state(post, review)?;
    NativeRecipeCodeIdentity::try_new(
        review.implementation_commit().to_owned(),
        pre.head.clone(),
        post.head.clone(),
        pre.tracked_changes_present || post.tracked_changes_present,
        review.reviewed_non_build_untracked_allowlist().to_vec(),
    )
}

fn r2_failure_code(error: &Error) -> R2NativeFailureCode {
    let message = error.to_string();
    if message.contains("REPEATED_NATIVE_TIME") {
        R2NativeFailureCode::RepeatedNativeTime
    } else if message.contains("MAXIMUM_STEP_GAP_EXCEEDED") {
        R2NativeFailureCode::MaximumStepGapExceeded
    } else if message.contains("R2_DIAGNOSTIC") {
        R2NativeFailureCode::Diagnostic
    } else if message.contains("byte cap")
        || message.contains("resource")
        || message.contains("timed out")
        || message.contains("timeout")
    {
        R2NativeFailureCode::Resource
    } else {
        match error {
            Error::Input(_) | Error::Approval(_) => R2NativeFailureCode::Identity,
            Error::Process(message) if message.contains("staged") => R2NativeFailureCode::Staging,
            Error::Process(_) => R2NativeFailureCode::Process,
            Error::Trace(_) => R2NativeFailureCode::Trace,
            Error::Evidence(_) => R2NativeFailureCode::Artifact,
            Error::Case(_) | Error::Numeric(_) => R2NativeFailureCode::Deck,
        }
    }
}

/// A reference source is intentionally constrained to a case and a validated
/// refinement level.  It cannot receive arbitrary deck text or child argv.
pub(crate) trait ReferenceRunner {
    fn reference(&mut self, case: &Case, level: usize) -> Result<Trace>;
}

#[derive(Debug, Default)]
struct NativeReadinessPreflight {
    blockers: BTreeSet<ReadinessBlocker>,
}

/// Runs the fixed readiness state machine.  The present source audit produces
/// a durable BLOCKED result before a native process can be launched.
pub(crate) fn check_readiness(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    runner: &mut dyn ReferenceRunner,
) -> Result<ReadinessReport> {
    execute_readiness(inputs, profile, runner, native_preflight(inputs, profile))
}

/// Publishes the current source-audited zero-call readiness result under a
/// caller-supplied descriptor-checked test root.  Production uses the fixed
/// `scratch/cell-current` wrapper below; this narrow form keeps fake tests
/// away from the repository scratch directory.
#[cfg(test)]
pub(crate) fn publish_blocked_readiness_at(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
) -> Result<ReadinessPublication> {
    publish_blocked_readiness_at_root(inputs, profile, attempt_root, label)
}

/// Publishes the only production readiness outcome currently permitted by the
/// reviewed source audit.  Native execution is deliberately absent until the
/// missing closure and effective-setting proofs are established.
pub fn publish_blocked_readiness(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
) -> Result<ReadinessPublication> {
    publish_blocked_readiness_at_root(inputs, profile, Path::new("scratch/cell-current"), label)
}

fn publish_blocked_readiness_at_root(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
) -> Result<ReadinessPublication> {
    let binding = verify_reviewed_readiness_binding(inputs, profile)?;
    let readiness = current_blocked_readiness(inputs, profile)?;
    let report = blocked_run_report(inputs, profile, &readiness, &binding)?;
    let prepared = report.prepare_summary()?;
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().readiness())?;
    prepared.reserve(&mut budget)?;
    let summary_len = u64::try_from(prepared.len())
        .map_err(|_| Error::Evidence("prepared readiness summary length overflows u64".into()))?;
    let summary_sha256 = sha256(prepared.bytes(), "prepared readiness summary sha256")?;

    let attempt = evidence::new_attempt_creating_root(attempt_root, label)?;
    attempt.publish_summary(&report)?;
    Ok(ReadinessPublication {
        readiness,
        portable_format: ReadinessPublicationFormat::HistoricalR1,
        attempt_label: attempt.label().to_owned(),
        summary_sha256,
        summary_len,
    })
}

fn current_blocked_readiness(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<ReadinessReport> {
    let inventory = events::invocation_inventory(InvocationPhase::Readiness)?;
    let expected_invocation_count = u64::try_from(inventory.keys().len())
        .map_err(|_| Error::case("readiness inventory length overflows u64"))?;
    let preflight = native_preflight(inputs, profile);
    if preflight.blockers.is_empty() {
        return Err(Error::case(
            "production readiness may not publish a zero-call result without a reviewed blocked prerequisite",
        ));
    }
    ReadinessReport::new(
        Readiness::Blocked,
        expected_invocation_count,
        0,
        preflight.blockers,
    )
}

fn blocked_run_report(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    readiness: &ReadinessReport,
    binding: &ReviewedReadinessBinding,
) -> Result<RunReport> {
    if readiness.outcome() != Readiness::Blocked || readiness.completed_invocation_count() != 0 {
        return Err(Error::Evidence(
            "zero-call portable readiness report requires a BLOCKED zero-call state".into(),
        ));
    }
    let inventory = events::invocation_inventory(InvocationPhase::Readiness)?;
    let case_ids = inventory
        .keys()
        .iter()
        .filter(|key| key.kind() == CaseKind::Calibration && key.level() == 0)
        .map(|key| CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index()))
        .collect::<Result<Vec<_>>>()?;
    let cases = case_ids
        .iter()
        .cloned()
        .map(|case_id| {
            CaseResult::try_new(
                case_id,
                false,
                CaseOutcome::Invalid,
                super::evidence::FailureCode::RuntimeProofMissing,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                super::evidence::TimingClassification::Unavailable,
                Availability::unavailable(),
                Availability::unavailable(),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let diagnostics = vec![DiagnosticGroup::try_new(
        super::evidence::FailureCode::RuntimeProofMissing,
        case_ids,
    )?];
    let artifact_evidence = vec![InvocationArtifactEvidence::unrun(); inventory.keys().len()];
    RunReport::try_new(
        REPORT_FORMAT_VERSION,
        ReportPhase::Readiness,
        ReportOutcome::Blocked,
        0,
        report_identities(inputs, profile, binding)?,
        readiness.portable_evidence()?,
        &inventory,
        artifact_evidence,
        cases,
        diagnostics,
        R2ClaimLimits::unavailable(),
        Vec::new(),
    )
}

fn report_identities(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    binding: &ReviewedReadinessBinding,
) -> Result<ReportIdentities> {
    ReportIdentities::try_new(ReportIdentityValues {
        input_manifest_sha256: evidence_hash(
            inputs.original_bytes_sha256(),
            "readiness input manifest sha256",
        )?,
        profile_sha256: evidence_hash(profile.profile_sha256(), "readiness profile sha256")?,
        source_snapshot_sha256: source_snapshot_identity(inputs)?,
        tool_sha256: evidence_hash(
            inputs.ngspice().executable_sha256(),
            "readiness tool sha256",
        )?,
        model_sha256: Availability::unavailable(),
        acceptance_contract_sha256: Availability::unavailable(),
        approval_sha256: Availability::unavailable(),
        measured_source_revision: binding.measured_source_revision.clone(),
    })
}

fn verify_reviewed_readiness_binding(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<ReviewedReadinessBinding> {
    if inputs.original_bytes_sha256().as_str() != REVIEWED_INPUT_MANIFEST_SHA256 {
        return Err(Error::case(
            "production readiness requires the exact reviewed Task 5 input manifest bytes",
        ));
    }
    if profile.profile_sha256().as_str() != REVIEWED_PROFILE_SHA256 {
        return Err(Error::case(
            "production readiness requires the exact reviewed provisional profile bytes",
        ));
    }
    profile.verify_inputs(inputs)?;
    verify_snapshot_inputs(inputs)?;
    if source_snapshot_identity(inputs)?.as_str() != REVIEWED_SOURCE_SNAPSHOT_SHA256 {
        return Err(Error::case(
            "production readiness source snapshot does not match the reviewed candidate",
        ));
    }
    if inputs.adapter_required() || inputs.approved_adapter_sha256().is_some() {
        return Err(Error::case(
            "the reviewed direct-HD candidate requires adapter_required=false with no adapter hash",
        ));
    }
    Ok(ReviewedReadinessBinding {
        measured_source_revision: measured_source_revision_from_manifest(inputs)?,
    })
}

fn measured_source_revision_from_manifest(
    inputs: &InputManifest,
) -> Result<MeasuredSourceRevision> {
    let mut revision: Option<&str> = None;
    for expected_path in REVIEWED_HD_CELL_SOURCES {
        let source = inputs
            .sources()
            .iter()
            .find(|source| source.relative_path().as_str() == expected_path)
            .ok_or_else(|| {
                Error::case(
                    "reviewed readiness manifest is missing one of the exact HD cell sources",
                )
            })?;
        match revision {
            None => revision = Some(source.upstream_commit()),
            Some(value) if value == source.upstream_commit() => {}
            Some(_) => {
                return Err(Error::case(
                    "reviewed readiness HD cell sources do not share one source revision",
                ));
            }
        }
    }
    MeasuredSourceRevision::try_new(
        revision
            .ok_or_else(|| Error::case("reviewed readiness source revision is absent"))?
            .to_owned(),
    )
}

fn source_snapshot_identity(inputs: &InputManifest) -> Result<EvidenceHash> {
    let mut hasher = DigestSha256::new();
    hasher.update(b"powerscope-cell-current-source-snapshot-v1\0");
    for source in inputs.sources() {
        let path = source.relative_path().as_str().as_bytes();
        let path_length = u64::try_from(path.len())
            .map_err(|_| Error::Evidence("source path length overflows u64".into()))?;
        hasher.update(path_length.to_le_bytes());
        hasher.update(path);
        hasher.update(source.sha256().as_str().as_bytes());
    }
    EvidenceHash::try_new(
        format!("{:x}", hasher.finalize()),
        "readiness verified source snapshot identity",
    )
}

fn evidence_hash(value: &Sha256, field: &str) -> Result<EvidenceHash> {
    EvidenceHash::try_new(value.as_str().to_owned(), field)
}

fn native_preflight(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> NativeReadinessPreflight {
    let mut blockers = BTreeSet::new();
    if profile.verify_inputs(inputs).is_err() || verify_snapshot_inputs(inputs).is_err() {
        blockers.insert(ReadinessBlocker::StaleManifest);
    }
    blockers.extend([
        ReadinessBlocker::SourceRecipeUnapproved,
        ReadinessBlocker::TtModelSectionUnproven,
        ReadinessBlocker::LibertyLicenseUnproven,
        ReadinessBlocker::ScaleConventionUnproven,
        ReadinessBlocker::EffectiveOperatingTemperatureUnproven,
        ReadinessBlocker::EffectiveProcessModelSectionUnproven,
        ReadinessBlocker::EffectiveIntegrationMethodUnproven,
        ReadinessBlocker::EffectiveMaximumTimestepUnproven,
        ReadinessBlocker::EffectiveRelativeToleranceUnproven,
        ReadinessBlocker::EffectiveAbsoluteToleranceUnproven,
        ReadinessBlocker::EffectiveCompatibilityUnproven,
    ]);
    NativeReadinessPreflight { blockers }
}

fn execute_readiness(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    runner: &mut dyn ReferenceRunner,
    preflight: NativeReadinessPreflight,
) -> Result<ReadinessReport> {
    let inventory = events::invocation_inventory(InvocationPhase::Readiness)?;
    let expected_invocation_count = u64::try_from(inventory.keys().len())
        .map_err(|_| Error::case("readiness inventory length overflows u64"))?;
    if !preflight.blockers.is_empty() {
        return ReadinessReport::new(
            Readiness::Blocked,
            expected_invocation_count,
            0,
            preflight.blockers,
        );
    }

    let cases = readiness_cases(inputs)?;
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().readiness())?;
    let mut completed = 0_u64;
    for key in inventory.keys() {
        let case_id = CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())?;
        let case = cases.get(&case_id).ok_or_else(|| {
            Error::case("readiness inventory case is absent from the validated case grid")
        })?;
        if validate_readiness_request(case, usize::from(key.level())).is_err() {
            return blocked_readiness(
                expected_invocation_count,
                completed,
                ReadinessBlocker::ReferenceRunnerFailed,
            );
        }
        if budget.admit_launch().is_err() {
            return blocked_readiness(
                expected_invocation_count,
                completed,
                ReadinessBlocker::ResourceExhausted,
            );
        }
        let trace = match request_readiness_reference(runner, case, usize::from(key.level())) {
            Ok(trace) => trace,
            Err(_) => {
                return blocked_readiness(
                    expected_invocation_count,
                    completed,
                    ReadinessBlocker::ReferenceRunnerFailed,
                )
            }
        };
        if !trace_matches_request(&trace, case, profile, usize::from(key.level())) {
            return blocked_readiness(
                expected_invocation_count,
                completed,
                ReadinessBlocker::TraceIdentityMismatch,
            );
        }
        completed = completed
            .checked_add(1)
            .ok_or_else(|| Error::case("readiness completed invocation count overflows u64"))?;
    }
    ReadinessReport::new(
        Readiness::Ready,
        expected_invocation_count,
        completed,
        BTreeSet::new(),
    )
}

/// Applies the readiness inventory boundary immediately before a fake or
/// native runner can see the request. This leaves no route for held-out cases
/// or arbitrary levels to become a child invocation.
fn request_readiness_reference(
    runner: &mut dyn ReferenceRunner,
    case: &Case,
    level: usize,
) -> Result<Trace> {
    validate_readiness_request(case, level)?;
    runner.reference(case, level)
}

fn blocked_readiness(
    expected_invocation_count: u64,
    completed_invocation_count: u64,
    blocker: ReadinessBlocker,
) -> Result<ReadinessReport> {
    ReadinessReport::new(
        Readiness::Blocked,
        expected_invocation_count,
        completed_invocation_count,
        BTreeSet::from([blocker]),
    )
}

fn readiness_cases(inputs: &InputManifest) -> Result<BTreeMap<CaseId, Case>> {
    let mut cases = BTreeMap::new();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(inputs, kind)? {
            if cases.insert(case.id().clone(), case).is_some() {
                return Err(Error::case("readiness case grid contains duplicate IDs"));
            }
        }
    }
    Ok(cases)
}

fn validate_readiness_request(case: &Case, level: usize) -> Result<()> {
    if level > 2
        || case.id().slew_index() != 1
        || case.id().load_index() != 1
        || !matches!(
            case.id().kind(),
            CaseKind::Calibration
                | CaseKind::CalibrationInitialControl
                | CaseKind::CalibrationFinalControl
        )
    {
        return Err(Error::case(
            "readiness may request only calibration midpoint events and their controls at levels 0, 1, and 2",
        ));
    }
    Ok(())
}

fn trace_matches_request(
    trace: &Trace,
    case: &Case,
    profile: &ReferenceProfile,
    level: usize,
) -> bool {
    let context = trace.provenance().context();
    trace.case_id() == case.id()
        && context.case_id() == case.id()
        && context.level() == level as u8
        && context.profile_sha256() == profile.profile_sha256()
        && trace_has_expected_output_truth(trace, case, profile)
}

/// `Trace` is crate-private, but fakes can construct one directly. Recheck
/// the endpoint logic bands here so a forged storage-Q waveform cannot turn a
/// syntactically valid readiness fake into READY. Native raw traces already
/// receive the stricter all-sample settling validation in `parse_trace`.
fn trace_has_expected_output_truth(trace: &Trace, case: &Case, profile: &ReferenceProfile) -> bool {
    let Some(event) = events::catalogue()
        .into_iter()
        .find(|event| event.id() == case.id().event())
    else {
        return false;
    };
    let output = trace.output_voltage_v();
    let before = match events::expected_output(&event, false) {
        Ok(value) => value,
        Err(_) => return false,
    };
    let after = match events::expected_output(&event, true) {
        Ok(value) => value,
        Err(_) => return false,
    };
    match case.id().kind() {
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
            output_matches_bit(
                output,
                profile.initial_control_recipe().settling_window(),
                before,
                profile,
            ) && output_matches_bit(
                output,
                profile.final_control_recipe().settling_window(),
                after,
                profile,
            )
        }
        CaseKind::CalibrationInitialControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::PilotInitialControl => output_matches_bit(
            output,
            profile.initial_control_recipe().settling_window(),
            before,
            profile,
        ),
        CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::PilotFinalControl => output_matches_bit(
            output,
            profile.final_control_recipe().settling_window(),
            after,
            profile,
        ),
    }
}

fn output_matches_bit(
    output: &super::types::Curve,
    window: super::types::Window,
    expected: super::types::Bit,
    profile: &ReferenceProfile,
) -> bool {
    [window.start_s(), window.end_s()]
        .into_iter()
        .all(|time_s| match output.value_at(time_s) {
            Ok(value) => match expected {
                super::types::Bit::Low => value <= profile.settling_limits().maximum_low_output_v(),
                super::types::Bit::High => {
                    value >= profile.settling_limits().minimum_high_output_v()
                }
            },
            Err(_) => false,
        })
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RuntimeOptionDiagnostic {
    matrix_solver: &'static str,
    operating_temperature_c: f64,
    model_nominal_temperature_c: f64,
    integration_method: IntegrationMethod,
    absolute_current_tolerance_a: f64,
    relative_tolerance: f64,
    charge_tolerance_c: f64,
    voltage_tolerance_v: f64,
    charge_truncation_tolerance: Option<f64>,
    transient_iteration_limit: i64,
    device_bypass: Option<bool>,
    maximum_integration_order: i64,
    trapezoidal_damping: f64,
    stdout_sha256: Sha256,
    stderr_sha256: Sha256,
}

impl RuntimeOptionDiagnostic {
    pub(crate) fn operating_temperature_c(&self) -> f64 {
        self.operating_temperature_c
    }

    pub(crate) fn model_nominal_temperature_c(&self) -> f64 {
        self.model_nominal_temperature_c
    }

    pub(crate) fn integration_method(&self) -> IntegrationMethod {
        self.integration_method
    }

    pub(crate) fn integration_method_name(&self) -> &'static str {
        match self.integration_method {
            IntegrationMethod::Gear => "GEAR",
            IntegrationMethod::Trapezoidal => "TRAPEZOIDAL",
        }
    }

    pub(crate) fn absolute_current_tolerance_a(&self) -> f64 {
        self.absolute_current_tolerance_a
    }

    pub(crate) fn relative_tolerance(&self) -> f64 {
        self.relative_tolerance
    }

    pub(crate) fn stdout_sha256(&self) -> &Sha256 {
        &self.stdout_sha256
    }

    pub(crate) fn stderr_sha256(&self) -> &Sha256 {
        &self.stderr_sha256
    }

    /// Verifies only the effective settings that `option` reports after `run`.
    /// Process/model selection, compatibility, and maximum timestep remain
    /// deliberately unproven until Task 5 has an independently observed route.
    pub(crate) fn verify_bound_options(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
    ) -> Result<()> {
        self.verify_bound_options_for_cell(inputs, profile, level, None, None)
    }

    fn verify_bound_options_for_cell(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
        cell: Option<super::Cell>,
        kind: Option<CaseKind>,
    ) -> Result<()> {
        self.verify_bound_options_for_context(inputs, profile, level, cell, kind, None)
    }

    fn verify_bound_options_for_context(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
        cell: Option<super::Cell>,
        kind: Option<CaseKind>,
        case: Option<&super::CaseId>,
    ) -> Result<()> {
        profile.verify_inputs(inputs)?;
        if profile.cell_numerical_policy() && cell.is_none() {
            return Err(option_error(
                "cell numerical policy requires the invocation's cell",
            ));
        }
        let first_cell = inputs
            .cells()
            .first()
            .ok_or_else(|| Error::Process("input manifest has no cell operating point".into()))?;
        let expected_temperature_c = first_cell.temperature_c();
        if inputs
            .cells()
            .iter()
            .any(|cell| cell.temperature_c() != expected_temperature_c)
        {
            return Err(Error::Process(
                "input manifest does not have one shared operating temperature".into(),
            ));
        }
        let expected_level = profile.level(level)?;
        if self.operating_temperature_c != expected_temperature_c {
            return Err(option_error(
                "operating temperature does not match the validated input manifest",
            ));
        }
        if self.integration_method
            != crate::cell_current::process::calibration_method_for_invocation(
                profile, level, cell, kind,
            )?
        {
            return Err(option_error(
                "integration method does not match the selected profile level",
            ));
        }
        if self.absolute_current_tolerance_a != expected_level.absolute_tolerance_a() {
            return Err(option_error(
                "absolute current tolerance does not match the selected profile level",
            ));
        }
        if self.relative_tolerance
            != crate::cell_current::process::calibration_relative_tolerance_for_invocation(
                profile, level, cell, kind,
            )?
        {
            return Err(option_error(
                "relative tolerance does not match the selected profile level",
            ));
        }
        if let Some((charge_c, voltage_v, truncation)) =
            crate::cell_current::process::calibration_precision_for_case(
                profile, level, cell, kind, case,
            )?
        {
            if self.charge_tolerance_c != charge_c
                || self.voltage_tolerance_v != voltage_v
                || self.charge_truncation_tolerance != Some(truncation)
            {
                return Err(option_error(
                    "charge/voltage/truncation settings do not match the precision profile",
                ));
            }
        }
        if let Some(order) =
            crate::cell_current::process::calibration_order_for_invocation(profile, cell, kind)?
                .or_else(|| {
                    (profile.clock_selective_midpoint_calibration()
                        || matches!(
                profile.full51_precision_arm(),
                Some(
                    crate::cell_current::full51_precision::Arm::ClockHalfNoBypassGrid
                        | crate::cell_current::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                        | crate::cell_current::full51_precision::Arm::ClockSplitNoBypassGrid
                        | crate::cell_current::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                        | crate::cell_current::full51_precision::Arm::ClockSelectiveNoBypassGrid
                        | crate::cell_current::full51_precision::Arm::ClockSelectiveFineGrid
                        | crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid
                )
            ))
                    .then_some(2)
                })
        {
            if self.maximum_integration_order != order {
                return Err(option_error(
                    "maximum integration order does not match the selected profile",
                ));
            }
        }
        if let Some(damping) =
            crate::cell_current::process::calibration_trapezoidal_damping(profile)
        {
            if self.trapezoidal_damping != damping {
                return Err(option_error(
                    "trapezoidal damping does not match the selected profile",
                ));
            }
        }
        if let Some(limit) =
            crate::cell_current::process::calibration_iteration_limit_for_invocation(
                profile, level, cell, kind,
            )?
        {
            if self.transient_iteration_limit != limit {
                return Err(option_error(
                    "transient iteration limit does not match the selected profile",
                ));
            }
        }
        if self.device_bypass
            != crate::cell_current::process::calibration_device_bypass_for_case(
                profile, level, cell, kind, case,
            )?
        {
            return Err(option_error(
                "device bypass readback does not match the canonical invocation",
            ));
        }
        Ok(())
    }
}

/// Parses the fixed `echo`/`option`/`echo` diagnostic emitted by our ngspice-47
/// deck.  The source-backed option grammar is deliberately fully consumed so
/// another command's text cannot be mistaken for effective settings evidence.
pub(crate) fn parse_option_diagnostic(
    stdout: &[u8],
    stderr: &[u8],
) -> Result<RuntimeOptionDiagnostic> {
    if stdout.len() > MAX_OPTION_DIAGNOSTIC_BYTES || stderr.len() > MAX_OPTION_DIAGNOSTIC_BYTES {
        return Err(option_error("exceeds the bounded diagnostic byte limit"));
    }
    if !stdout.ends_with(b"\n") {
        return Err(option_error(
            "does not end with the source-defined line feed",
        ));
    }
    if stdout
        .iter()
        .any(|byte| !matches!(byte, b'\n' | b' '..=b'~'))
    {
        return Err(option_error(
            "contains bytes outside the fixed ASCII grammar",
        ));
    }
    let stdout = std::str::from_utf8(stdout)
        .map_err(|_| option_error("is not valid source-defined ASCII output"))?;
    let stdout_without_final_lf = stdout
        .strip_suffix('\n')
        .ok_or_else(|| option_error("does not end with the source-defined line feed"))?;
    let lines = stdout_without_final_lf.split('\n').collect::<Vec<_>>();
    let begins = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (*line == OPTION_DIAGNOSTIC_BEGIN).then_some(index))
        .collect::<Vec<_>>();
    let ends = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (*line == OPTION_DIAGNOSTIC_END).then_some(index))
        .collect::<Vec<_>>();
    if begins.len() != 1 || ends.len() != 1 || begins[0] >= ends[0] {
        return Err(option_error(
            "must contain exactly one ordered begin/end sentinel pair",
        ));
    }

    let mut cursor = OptionCursor::new(&lines[begins[0] + 1..ends[0]]);
    cursor.exact("******************************")?;
    cursor.exact("* Current simulation options *")?;
    cursor.exact("******************************")?;
    cursor.exact("")?;
    cursor.exact("Temperatures:")?;
    let operating_temperature_k = cursor.number("temp = ")?;
    let model_nominal_temperature_k = cursor.number("tnom = ")?;
    cursor.exact("")?;
    cursor.exact("Integration method summary:")?;
    let integration_method = match cursor.line()? {
        "Integration Method = GEAR" => IntegrationMethod::Gear,
        "Integration Method = TRAPEZOIDAL" => IntegrationMethod::Trapezoidal,
        _ => return Err(option_error("has an unsupported integration-method line")),
    };
    let maximum_integration_order = cursor.integer("MaxOrder = ")?;
    let trapezoidal_damping = cursor.number("xmu = ")?;
    cursor.integer("indverbosity = ")?;
    cursor.number("epsmin = ")?;
    cursor.exact("")?;
    cursor.exact("Matrix solver:")?;
    let matrix_solver = match cursor.line()? {
        "KLU" => "klu",
        "Sparse 1.3" => "sparse",
        _ => return Err(option_error("has an unknown matrix solver line")),
    };
    cursor.exact("")?;
    cursor.exact("Tolerances (absolute):")?;
    let absolute_current_tolerance_a = cursor.number("abstol      (current) = ")?;
    let charge_tolerance_c = cursor.number("chgtol      (charge)  = ")?;
    let voltage_tolerance_v = cursor.number("vntol       (voltage) = ")?;
    cursor.number("pivtol      (pivot)   = ")?;
    cursor.exact("")?;
    cursor.exact("Tolerances (relative):")?;
    let relative_tolerance = cursor.number("reltol      (current) = ")?;
    cursor.number("pivrel      (pivot)   = ")?;
    cursor.exact("")?;
    cursor.exact("Iteration limits:")?;
    cursor.integer("itl1 (DC iterations) = ")?;
    cursor.integer("itl2 (DC transfer curve iterations) = ")?;
    let transient_iteration_limit = cursor.integer("itl4 (transient iterations) = ")?;
    cursor.integer("gminsteps = ")?;
    cursor.integer("srcsteps = ")?;
    cursor.exact("")?;
    let charge_truncation_tolerance = match cursor.line()? {
        "Truncation error correction, voltage based, is selected:" => {
            cursor.number("ltereltol = ")?;
            cursor.number("lteabstol = ")?;
            cursor.number("ltetrtol = ")?;
            None
        }
        "Truncation error correction, charge based, is selected:" => {
            Some(cursor.number("trtol = ")?)
        }
        _ => return Err(option_error("has an unknown truncation-correction branch")),
    };
    cursor.exact("")?;
    cursor.exact("Conductances:")?;
    cursor.number("gmin     (devices)  = ")?;
    cursor.number("diaggmin (stepping) = ")?;
    cursor.number("gshunt = ")?;
    cursor.number("cshunt = ")?;
    cursor.number("delmin = ")?;
    cursor.exact("")?;
    cursor.exact("Default parameters for MOS devices")?;
    cursor.number("Default M: ")?;
    cursor.number("Default L: ")?;
    cursor.number("Default W: ")?;
    cursor.number("Default AD: ")?;
    cursor.number("Default AS: ")?;
    // The closed switching-only arm appends one dynamic front-end readback.
    // Binding rejects this extension for every legacy or static-control call.
    let device_bypass = if cursor.index < cursor.lines.len() {
        Some(match cursor.integer("bypass = ")? {
            0 => false,
            1 => true,
            _ => return Err(option_error("has an unsupported device bypass value")),
        })
    } else {
        None
    };
    cursor.finish()?;

    if operating_temperature_k <= 0.0 || model_nominal_temperature_k <= 0.0 {
        return Err(option_error("reports a non-positive absolute temperature"));
    }
    if absolute_current_tolerance_a <= 0.0 || relative_tolerance <= 0.0 {
        return Err(option_error("reports a non-positive required tolerance"));
    }
    let operating_temperature_c = operating_temperature_k - KELVIN_OFFSET_C;
    let model_nominal_temperature_c = model_nominal_temperature_k - KELVIN_OFFSET_C;
    if !operating_temperature_c.is_finite() || !model_nominal_temperature_c.is_finite() {
        return Err(option_error(
            "does not convert to finite Celsius temperatures",
        ));
    }

    Ok(RuntimeOptionDiagnostic {
        matrix_solver,
        operating_temperature_c,
        model_nominal_temperature_c,
        integration_method,
        absolute_current_tolerance_a,
        relative_tolerance,
        charge_tolerance_c,
        voltage_tolerance_v,
        charge_truncation_tolerance,
        transient_iteration_limit,
        device_bypass,
        maximum_integration_order,
        trapezoidal_damping,
        stdout_sha256: sha256(stdout.as_bytes(), "option diagnostic stdout SHA-256")?,
        stderr_sha256: sha256(stderr, "option diagnostic stderr SHA-256")?,
    })
}

/// The source-bound, marker-separated native diagnostic emitted only by R2
/// decks.  It augments the existing `option` proof with the actual HSA
/// compatibility variable, effective scale, and the two scoped diagnostic
/// device/model selections. Full identity is always required from `show`;
/// the amended route additionally verifies the source-defined truncated table
/// label from `showmod`. Unknown presentations still block the attempt.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NativeRuntimeDiagnostic {
    matrix_solver: Option<&'static str>,
    format: NativeDiagnosticFormat,
    option: RuntimeOptionDiagnostic,
    release: u32,
    compatibility: String,
    scale: f64,
    nfet: NativeDeviceDiagnostic,
    pfet: NativeDeviceDiagnostic,
    stdout_sha256: Sha256,
    stderr_sha256: Sha256,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NativeDeviceDiagnostic {
    internal_name: String,
    selected_model: String,
    length_m: f64,
    width_m: f64,
    finger_count: f64,
    model_group: String,
    model_description: String,
    model_version: f64,
    model_tnom_printed: f64,
    u0: f64,
}

impl NativeRuntimeDiagnostic {
    pub(crate) fn option(&self) -> &RuntimeOptionDiagnostic {
        &self.option
    }

    pub(crate) fn release(&self) -> u32 {
        self.release
    }

    pub(crate) fn compatibility(&self) -> &str {
        &self.compatibility
    }

    pub(crate) fn scale(&self) -> f64 {
        self.scale
    }

    pub(crate) fn nfet(&self) -> &NativeDeviceDiagnostic {
        &self.nfet
    }

    pub(crate) fn pfet(&self) -> &NativeDeviceDiagnostic {
        &self.pfet
    }

    pub(crate) fn stdout_sha256(&self) -> &Sha256 {
        &self.stdout_sha256
    }

    pub(crate) fn stderr_sha256(&self) -> &Sha256 {
        &self.stderr_sha256
    }

    /// Bind all source-derived R2 facts to one exact manifest/profile pair.
    /// This intentionally does not create an `EffectiveSettingsEvidence`
    /// itself; the native runner must also bind the staged tree, deck, raw
    /// trace, and attempt evidence before a reference can be accepted.
    pub(crate) fn verify_r2_binding(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
    ) -> Result<()> {
        self.verify_r2_binding_for_cell(inputs, profile, level, None, None)
    }

    fn verify_r2_binding_for_cell(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
        cell: Option<super::Cell>,
        kind: Option<CaseKind>,
    ) -> Result<()> {
        self.verify_r2_binding_for_context(inputs, profile, level, cell, kind, None)
    }

    fn verify_r2_binding_for_context(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
        cell: Option<super::Cell>,
        kind: Option<CaseKind>,
        case: Option<&super::CaseId>,
    ) -> Result<()> {
        if inputs.format_version() != 2 {
            return Err(native_error(
                "requires input manifest schema version 2 for a native binding",
            ));
        }
        let recipe = inputs
            .native_input_recipe()
            .ok_or_else(|| native_error("requires the reviewed R2 native input recipe"))?;
        if self.format != NativeDiagnosticFormat::for_inputs(inputs)
            || (self.format == NativeDiagnosticFormat::Amended
                && !super::process::corrected_r2_profile(profile))
        {
            return Err(native_error(
                "diagnostic format does not bind the exact reviewed input/profile route",
            ));
        }
        self.option
            .verify_bound_options_for_context(inputs, profile, level, cell, kind, case)?;
        if profile.cell_numerical_policy() {
            let expected = if crate::cell_current::process::calibration_klu_for_case(
                profile, cell, kind, case,
            )? {
                "klu"
            } else {
                "sparse"
            };
            if self.matrix_solver != Some(expected) || self.option.matrix_solver != expected {
                return Err(native_error(
                    "does not report exactly the fixed cell's matrix solver",
                ));
            }
        }
        if self.release != NATIVE_RELEASE {
            return Err(native_error(
                "does not report the pinned ngspice release 47",
            ));
        }
        if self.compatibility != recipe.compatibility_command_line_value() {
            return Err(native_error(
                "does not report the reviewed ngbehavior compatibility value",
            ));
        }
        if !matches_six_significant_print(self.scale, NATIVE_DIAGNOSTIC_SCALE_M) {
            return Err(native_error(
                "does not report the required effective scale=1e-6",
            ));
        }
        let (nfet_model, pfet_model) = self.format.model_names();
        verify_native_device(
            &self.nfet,
            NATIVE_NFET_INTERNAL,
            nfet_model,
            NATIVE_NFET_U0,
            self.format,
        )?;
        verify_native_device(
            &self.pfet,
            NATIVE_PFET_INTERNAL,
            pfet_model,
            NATIVE_PFET_U0,
            self.format,
        )
    }

    /// Retain the direct-source settings that the R2 diagnostic really
    /// establishes.  It intentionally excludes Liberty metadata and maximum
    /// timestep: the former is not model-selection evidence, and the latter
    /// needs the separate deck/source/raw composite proof.
    pub(crate) fn r2_direct_source_settings_evidence(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
    ) -> Result<DirectSourceRuntimeSettingsEvidence> {
        self.r2_direct_source_settings_for_cell(inputs, profile, level, None, None)
    }

    /// Derive the cell from the validated invocation event, including controls.
    pub(crate) fn r2_direct_source_settings_for_event(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        event: super::EventId,
        level: usize,
    ) -> Result<DirectSourceRuntimeSettingsEvidence> {
        let cell = inputs
            .events()
            .iter()
            .find(|e| e.id() == event)
            .ok_or_else(|| native_error("invocation event is absent from the input manifest"))?
            .cell();
        self.r2_direct_source_settings_for_cell(inputs, profile, level, Some(cell), None)
    }

    /// Bind cell and recipe role from the canonical invocation. Older profiles
    /// retain their cell-only settings; the recipe-role profile refuses omission.
    pub(crate) fn r2_direct_source_settings_for_invocation(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        event: super::EventId,
        kind: CaseKind,
        level: usize,
    ) -> Result<DirectSourceRuntimeSettingsEvidence> {
        let cell = inputs
            .events()
            .iter()
            .find(|e| e.id() == event)
            .ok_or_else(|| native_error("invocation event is absent from the input manifest"))?
            .cell();
        self.r2_direct_source_settings_for_cell(inputs, profile, level, Some(cell), Some(kind))
    }

    /// Bind numerical settings using the exact event, role and grid coordinate.
    pub(crate) fn r2_direct_source_settings_for_case(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &super::CaseId,
        level: usize,
    ) -> Result<DirectSourceRuntimeSettingsEvidence> {
        let cell = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.event())
            .ok_or_else(|| native_error("invocation event is absent from the input manifest"))?
            .cell();
        self.r2_direct_source_settings_for_context(
            inputs,
            profile,
            level,
            Some(cell),
            Some(case.kind()),
            Some(case),
        )
    }

    fn r2_direct_source_settings_for_cell(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
        cell: Option<super::Cell>,
        kind: Option<CaseKind>,
    ) -> Result<DirectSourceRuntimeSettingsEvidence> {
        self.r2_direct_source_settings_for_context(inputs, profile, level, cell, kind, None)
    }

    fn r2_direct_source_settings_for_context(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: usize,
        cell: Option<super::Cell>,
        kind: Option<CaseKind>,
        case: Option<&super::CaseId>,
    ) -> Result<DirectSourceRuntimeSettingsEvidence> {
        self.verify_r2_binding_for_context(inputs, profile, level, cell, kind, case)?;
        let recipe = inputs
            .native_input_recipe()
            .ok_or_else(|| native_error("requires the reviewed R2 native input recipe"))?;
        DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
            self.option.operating_temperature_c(),
            recipe.model_selection_process(),
            recipe.model_selection_id().to_owned(),
            inputs.ngspice().compatibility_settings().to_vec(),
            self.option.integration_method(),
            self.option.relative_tolerance(),
            self.option.absolute_current_tolerance_a(),
            self.stdout_sha256.clone(),
            self.stderr_sha256.clone(),
        )
        .map(|evidence| evidence.with_verified_invocation_context(cell, kind))
    }
}

impl NativeDeviceDiagnostic {
    pub(crate) fn internal_name(&self) -> &str {
        &self.internal_name
    }

    pub(crate) fn selected_model(&self) -> &str {
        &self.selected_model
    }

    pub(crate) fn length_m(&self) -> f64 {
        self.length_m
    }

    pub(crate) fn width_m(&self) -> f64 {
        self.width_m
    }

    pub(crate) fn finger_count(&self) -> f64 {
        self.finger_count
    }

    pub(crate) fn model_group(&self) -> &str {
        &self.model_group
    }

    pub(crate) fn model_description(&self) -> &str {
        &self.model_description
    }

    pub(crate) fn model_version(&self) -> f64 {
        self.model_version
    }

    pub(crate) fn model_tnom_c(&self) -> f64 {
        self.model_tnom_printed
            - if self.model_group == "BSIM4v5" {
                KELVIN_OFFSET_C
            } else {
                0.0
            }
    }

    pub(crate) fn u0(&self) -> f64 {
        self.u0
    }
}

fn verify_native_device(
    device: &NativeDeviceDiagnostic,
    expected_internal_name: &str,
    expected_model: &str,
    expected_u0: f64,
    format: NativeDiagnosticFormat,
) -> Result<()> {
    if device.internal_name != expected_internal_name
        || device.selected_model != expected_model
        || device.model_group != format.model_group()
        || device.model_description != NATIVE_MODEL_DESCRIPTION
    {
        return Err(native_error(
            "does not report the required complete scoped diagnostic device/model identity",
        ));
    }
    if format == NativeDiagnosticFormat::Amended && device.model_version != NATIVE_MODEL_VERSION {
        return Err(native_error(
            "does not report the required exact model version",
        ));
    }
    for (label, actual, expected) in [
        (
            "diagnostic length",
            device.length_m,
            NATIVE_DIAGNOSTIC_SCALE_M,
        ),
        (
            "diagnostic width",
            device.width_m,
            NATIVE_DIAGNOSTIC_SCALE_M,
        ),
        (
            "diagnostic finger count",
            device.finger_count,
            NATIVE_DIAGNOSTIC_FINGERS,
        ),
        ("model version", device.model_version, NATIVE_MODEL_VERSION),
        (
            "model nominal temperature",
            device.model_tnom_printed,
            NATIVE_MODEL_TNOM_C + format.temperature_offset(),
        ),
        ("selected-bin u0", device.u0, expected_u0),
    ] {
        if !matches_six_significant_print(actual, expected) {
            return Err(native_error(&format!(
                "does not report the required rounded {label}"
            )));
        }
    }
    Ok(())
}

/// The `show` printer uses a fixed six-significant-digit real presentation.
/// This accepts only the half-unit rounding interval of that presentation,
/// plus a tiny binary parsing allowance.  It is not a numerical-model budget.
fn matches_six_significant_print(actual: f64, expected: f64) -> bool {
    if !actual.is_finite() || !expected.is_finite() || expected == 0.0 {
        return actual == expected;
    }
    let exponent = expected.abs().log10().floor();
    let unit = 10_f64.powf(exponent - 5.0);
    let tolerance = 0.500_000_1 * unit + 16.0 * f64::EPSILON * expected.abs();
    tolerance.is_finite() && (actual - expected).abs() <= tolerance
}

/// Parse the fixed R2 native block.  There is no native invocation in this
/// function. The legacy fixture and interpretation stay separate from the
/// approved amended route used for checked readiness's retained child streams.
pub(crate) fn parse_native_diagnostic(
    stdout: &[u8],
    stderr: &[u8],
) -> Result<NativeRuntimeDiagnostic> {
    parse_native_diagnostic_with_format(stdout, stderr, NativeDiagnosticFormat::Legacy)
}

fn parse_native_diagnostic_with_format(
    stdout: &[u8],
    stderr: &[u8],
    format: NativeDiagnosticFormat,
) -> Result<NativeRuntimeDiagnostic> {
    if stdout.len() > MAX_NATIVE_DIAGNOSTIC_BYTES || stderr.len() > MAX_NATIVE_DIAGNOSTIC_BYTES {
        return Err(native_error("exceeds the bounded diagnostic byte limit"));
    }
    if !stdout.ends_with(b"\n") {
        return Err(native_error("does not end with the required line feed"));
    }
    if stdout.iter().any(|byte| {
        !matches!(byte, b'\n' | b' '..=b'~')
            && !(format == NativeDiagnosticFormat::Amended && *byte == b'\r')
    }) {
        return Err(native_error(
            "contains bytes outside the fixed ASCII grammar",
        ));
    }
    let stdout_text = std::str::from_utf8(stdout)
        .map_err(|_| native_error("is not valid source-defined ASCII output"))?;
    let lines = stdout_text
        .strip_suffix('\n')
        .ok_or_else(|| native_error("does not end with the required line feed"))?
        .split('\n')
        .collect::<Vec<_>>();
    let marker_positions = native_marker_positions(&lines)?;
    let begin = marker_positions[0];
    let end = *marker_positions
        .last()
        .expect("native diagnostic marker list is nonempty");
    if format == NativeDiagnosticFormat::Amended {
        // CR is progress presentation only. Do not normalize it into valid
        // diagnostic text or let a malformed marker hide outside the block.
        if lines[begin..=end].iter().any(|line| line.contains('\r')) {
            return Err(native_error(
                "contains a control character inside the diagnostic block",
            ));
        }
        if lines.iter().any(|line| {
            line.contains("POWERSCOPE_NATIVE_") && !NATIVE_DIAGNOSTIC_MARKERS.contains(line)
        }) {
            return Err(native_error(
                "contains a malformed or unknown native diagnostic marker",
            ));
        }
    }
    for line in &lines[begin + 1..end] {
        if line.starts_with("POWERSCOPE_NATIVE_") && !NATIVE_DIAGNOSTIC_MARKERS.contains(line) {
            return Err(native_error("contains an unknown native diagnostic marker"));
        }
    }

    let version = native_single_line(
        native_section(&lines, marker_positions[1], marker_positions[2]),
        "version",
    )?;
    if version != "ngspice-47" {
        return Err(native_error("does not report exactly ngspice-47"));
    }
    let option_lines = native_section(&lines, marker_positions[2], marker_positions[3]);
    let mut option_stdout = String::from(OPTION_DIAGNOSTIC_BEGIN);
    option_stdout.push('\n');
    for line in option_lines {
        option_stdout.push_str(line);
        option_stdout.push('\n');
    }
    option_stdout.push_str(OPTION_DIAGNOSTIC_END);
    option_stdout.push('\n');
    let option = parse_option_diagnostic(option_stdout.as_bytes(), stderr)?;

    let compatibility = native_single_line(
        native_section(&lines, marker_positions[3], marker_positions[4]),
        "compatibility",
    )?;
    let scale_line = native_single_line(
        native_section(&lines, marker_positions[4], marker_positions[5]),
        "scale",
    )?;
    let scale = parse_native_number(scale_line, "scale")?;
    let (nfet_model, pfet_model) = format.model_names();
    let nfet = parse_native_device(
        native_section(&lines, marker_positions[5], marker_positions[6]),
        native_section(&lines, marker_positions[7], marker_positions[8]),
        NATIVE_NFET_INTERNAL,
        nfet_model,
        format,
    )?;
    let pfet = parse_native_device(
        native_section(&lines, marker_positions[6], marker_positions[7]),
        native_section(&lines, marker_positions[8], marker_positions[9]),
        NATIVE_PFET_INTERNAL,
        pfet_model,
        format,
    )?;

    // Missing, unknown, duplicate or conflicting backend reports cannot prove
    // the new policy. Earlier profiles retain their existing parser semantics.
    let solver_lines: Vec<_> = lines
        .iter()
        .copied()
        .filter(|line| line.starts_with("Using ") && line.contains(" as Direct Linear Solver"))
        .collect();
    let matrix_solver = match solver_lines.as_slice() {
        ["Using KLU as Direct Linear Solver"] => Some("klu"),
        ["Using SPARSE 1.3 as Direct Linear Solver"] => Some("sparse"),
        _ => None,
    };
    Ok(NativeRuntimeDiagnostic {
        matrix_solver,
        format,
        option,
        release: NATIVE_RELEASE,
        compatibility: compatibility.to_owned(),
        scale,
        nfet,
        pfet,
        stdout_sha256: sha256(stdout, "native diagnostic stdout SHA-256")?,
        stderr_sha256: sha256(stderr, "native diagnostic stderr SHA-256")?,
    })
}

fn native_marker_positions(lines: &[&str]) -> Result<[usize; 10]> {
    let positions = NATIVE_DIAGNOSTIC_MARKERS
        .iter()
        .map(|marker| {
            let matches = lines
                .iter()
                .enumerate()
                .filter_map(|(index, line)| (*line == *marker).then_some(index))
                .collect::<Vec<_>>();
            if matches.len() != 1 {
                return Err(native_error(
                    "must contain every native marker exactly once",
                ));
            }
            Ok(matches[0])
        })
        .collect::<Result<Vec<_>>>()?;
    let positions: [usize; 10] = positions.try_into().map_err(|_| {
        native_error("could not retain the fixed native diagnostic marker inventory")
    })?;
    if !positions.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err(native_error(
            "contains native diagnostic markers out of order",
        ));
    }
    Ok(positions)
}

fn native_section<'a>(lines: &'a [&'a str], start: usize, end: usize) -> &'a [&'a str] {
    &lines[start + 1..end]
}

fn native_single_line<'a>(lines: &'a [&'a str], label: &str) -> Result<&'a str> {
    match lines {
        [line] if !line.is_empty() && *line == line.trim() => Ok(*line),
        _ => Err(native_error(&format!(
            "does not contain exactly one unpadded {label} line"
        ))),
    }
}

fn parse_native_device(
    show_lines: &[&str],
    showmod_lines: &[&str],
    expected_internal_name: &str,
    expected_model: &str,
    format: NativeDiagnosticFormat,
) -> Result<NativeDeviceDiagnostic> {
    if show_lines.len() != 5 || show_lines[0] != format!("{expected_internal_name}:") {
        return Err(native_error(
            "does not report the complete expected scoped diagnostic instance",
        ));
    }
    let selected_model = parse_native_equals(show_lines[1], "model")?;
    if selected_model != expected_model {
        return Err(native_error(
            "does not report the expected selected model bin",
        ));
    }
    let length_m = parse_native_field(show_lines[2], "l")?;
    let width_m = parse_native_field(show_lines[3], "w")?;
    let finger_count = parse_native_field(show_lines[4], "nf")?;

    let nonempty = showmod_lines
        .iter()
        .copied()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    // show carries the complete scoped identity. The pinned showmod command
    // addresses that same instance, but device.c truncates its table label.
    let expected_table_name = match format {
        NativeDiagnosticFormat::Legacy => expected_model,
        NativeDiagnosticFormat::Amended => &expected_model[..NATIVE_MODEL_TABLE_WIDTH],
    };
    if nonempty.len() != 5
        || nonempty[0].trim()
            != format!(
                "{} models ({NATIVE_MODEL_DESCRIPTION})",
                format.model_group()
            )
        || parse_native_table_name(nonempty[1], "model")? != expected_table_name
    {
        return Err(native_error(
            "does not report the expected full BSIM4 model presentation",
        ));
    }
    let model_version = parse_native_field(nonempty[2], "version")?;
    let model_tnom_printed = parse_native_field(nonempty[3], "tnom")?;
    let u0 = parse_native_field(nonempty[4], "u0")?;

    Ok(NativeDeviceDiagnostic {
        internal_name: expected_internal_name.to_owned(),
        selected_model: selected_model.to_owned(),
        length_m,
        width_m,
        finger_count,
        model_group: format.model_group().to_owned(),
        model_description: NATIVE_MODEL_DESCRIPTION.to_owned(),
        model_version,
        model_tnom_printed,
        u0,
    })
}

fn parse_native_equals<'a>(line: &'a str, expected_field: &str) -> Result<&'a str> {
    let (field, value) = line
        .trim()
        .split_once('=')
        .ok_or_else(|| native_error("has a malformed diagnostic model line"))?;
    let value = value.trim();
    if field.trim() != expected_field || value.is_empty() {
        return Err(native_error("has a malformed diagnostic model field"));
    }
    Ok(value)
}

fn parse_native_table_name<'a>(line: &'a str, expected_field: &str) -> Result<&'a str> {
    let values = line.split_whitespace().collect::<Vec<_>>();
    match values.as_slice() {
        [field, value] if *field == expected_field => Ok(value),
        _ => Err(native_error("has a malformed diagnostic model table line")),
    }
}

fn parse_native_field(line: &str, expected_field: &str) -> Result<f64> {
    let values = line.split_whitespace().collect::<Vec<_>>();
    match values.as_slice() {
        [field, value] if *field == expected_field => parse_native_number(value, expected_field),
        _ => Err(native_error(
            "has a malformed or reordered diagnostic numeric field",
        )),
    }
}

fn parse_native_number(value: &str, field: &str) -> Result<f64> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return Err(native_error(&format!(
            "has a malformed {field} numeric field"
        )));
    }
    let value = value
        .parse::<f64>()
        .map_err(|_| native_error(&format!("has an unparseable {field} numeric field")))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(native_error(&format!(
            "has a non-finite {field} numeric field"
        )))
    }
}

struct OptionCursor<'a> {
    lines: &'a [&'a str],
    index: usize,
}

impl<'a> OptionCursor<'a> {
    fn new(lines: &'a [&'a str]) -> Self {
        Self { lines, index: 0 }
    }

    fn line(&mut self) -> Result<&'a str> {
        let line = self
            .lines
            .get(self.index)
            .copied()
            .ok_or_else(|| option_error("ends before the complete source-defined block"))?;
        self.index += 1;
        Ok(line)
    }

    fn exact(&mut self, expected: &str) -> Result<()> {
        if self.line()? != expected {
            return Err(option_error(&format!(
                "does not match the fixed source-defined grammar at option line {} (expected {expected:?})", self.index
            )));
        }
        Ok(())
    }

    fn number(&mut self, prefix: &str) -> Result<f64> {
        let value = self
            .line()?
            .strip_prefix(prefix)
            .ok_or_else(|| option_error(&format!("does not have the required numeric field at option line {} (expected prefix {prefix:?})", self.index)))?;
        parse_source_number(value)
    }

    fn integer(&mut self, prefix: &str) -> Result<i64> {
        let value = self
            .line()?
            .strip_prefix(prefix)
            .ok_or_else(|| option_error(&format!("does not have the required integer field at option line {} (expected prefix {prefix:?})", self.index)))?;
        if value.is_empty()
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-'))
        {
            return Err(option_error("has a malformed source-defined integer"));
        }
        value
            .parse::<i64>()
            .map_err(|_| option_error("has an out-of-range source-defined integer"))
    }

    fn finish(self) -> Result<()> {
        if self.index != self.lines.len() {
            return Err(option_error(
                "contains unknown or duplicate diagnostic fields",
            ));
        }
        Ok(())
    }
}

fn parse_source_number(value: &str) -> Result<f64> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return Err(option_error("has a malformed source-defined number"));
    }
    let value = value
        .parse::<f64>()
        .map_err(|_| option_error("has an unparseable source-defined number"))?;
    if !value.is_finite() {
        return Err(option_error("has a non-finite source-defined number"));
    }
    Ok(value)
}

fn sha256(bytes: &[u8], field: &str) -> Result<Sha256> {
    Sha256::try_new(format!("{:x}", DigestSha256::digest(bytes)), field)
}

fn option_error(message: &str) -> Error {
    Error::Process(format!("ngspice-47 option diagnostic {message}"))
}

fn native_error(message: &str) -> Error {
    Error::Process(format!("ngspice-47 native diagnostic {message}"))
}

#[cfg(test)]
mod tests {

    fn candidate54_pilot_pair() -> (
        crate::cell_current::InputManifest,
        crate::cell_current::ReferenceProfile,
        crate::cell_current::ReferenceProfile,
    ) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &std::fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let base = crate::cell_current::parse_profile(
            &std::fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        let pilot = crate::cell_current::pilot::parse(
            crate::cell_current::pilot::POLICY_BYTES,
            &inputs,
            &base,
        )
        .unwrap();
        (inputs, base, pilot)
    }

    #[test]
    fn pilot_invocation_artifacts_have_their_own_calibration_phase_paths() {
        let (inputs, _, _) = candidate54_pilot_pair();
        let pilot = crate::cell_current::events::pilot_invocation_keys(&inputs).unwrap();
        let calibration = crate::cell_current::events::invocation_inventory_for_grid(
            crate::cell_current::InvocationPhase::Calibration,
            inputs.calibration_grid(),
        )
        .unwrap();
        let calibration_paths: std::collections::BTreeSet<_> = calibration
            .keys()
            .iter()
            .map(|key| super::r2_invocation_artifact_path(key).unwrap())
            .collect();
        let mut pilot_paths = std::collections::BTreeSet::new();
        for key in &pilot {
            let path = super::r2_invocation_artifact_path(key).unwrap();
            let text = path.to_str().unwrap();
            assert!(text.starts_with("invocations/calibration/") && text.contains("-pilot"));
            assert!(!calibration_paths.contains(&path));
            assert!(pilot_paths.insert(path));
        }
        assert_eq!(pilot_paths.len(), 1305);
    }
    use super::{
        check_readiness, execute_readiness, parse_native_diagnostic, parse_option_diagnostic,
        publish_blocked_readiness_at, request_readiness_reference, NativeReadinessPreflight,
        ReadinessBlocker, ReferenceRunner,
    };
    use crate::cell_current::types::{
        Case, CaseId, ControlNumericalBudgets, Curve, EffectiveSettingsEvidence, Endpoints,
        EventGrid, EventNumericalBudgets, InputManifest, InputVoltage, IntegrationMethod,
        ObservedSettings, Point, Process, Readiness, ReferenceProfile, RefinementLevel, RunContext,
        SettlingLimits, Sha256, SignalFloors, StaticControlRecipe, StaticControlState, Trace,
        TraceLimits, Window,
    };
    use sha2::{Digest, Sha256 as DigestSha256};
    use std::{
        collections::BTreeSet,
        fs,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    struct FixedR2CodeResolver {
        state: super::NativeRecipeMeasuredCodeState,
        measurements: usize,
    }

    impl super::NativeRecipeCodeIdentityResolver for FixedR2CodeResolver {
        fn measure(&mut self) -> crate::cell_current::Result<super::NativeRecipeMeasuredCodeState> {
            self.measurements += 1;
            Ok(self.state.clone())
        }
    }

    struct FailingR2Driver {
        proof: super::R2NativeInvocationProof,
        fail_on_call: usize,
        wrong_proof_on_call: Option<usize>,
        cleanup_failure_run_dir: Option<PathBuf>,
        reservation_calls: usize,
        calls: Vec<crate::cell_current::InvocationKey>,
    }

    impl super::R2NativeReadinessDriver for FailingR2Driver {
        fn reserve_output_prefix(&mut self, label: &str) -> crate::cell_current::Result<()> {
            self.reservation_calls += 1;
            if label.is_empty() {
                return Err(crate::cell_current::Error::Process(
                    "synthetic output-prefix label is empty".to_owned(),
                ));
            }
            Ok(())
        }

        fn invoke(
            &mut self,
            _inputs: &InputManifest,
            _profile: &ReferenceProfile,
            _admission: &super::NativeAttemptAdmission,
            key: &crate::cell_current::InvocationKey,
            _case: &Case,
            budget: &mut super::AttemptBudget,
            _attempt: &crate::cell_current::evidence::Attempt,
        ) -> crate::cell_current::Result<super::R2NativeInvocationProof> {
            budget.admit_launch()?;
            budget.record_child_spawn();
            self.calls.push(key.clone());
            if self.calls.len() == self.fail_on_call {
                return Err(crate::cell_current::Error::Process(
                    "synthetic checked child failure".to_owned(),
                ));
            }
            let mut proof = self.proof.clone();
            if self.wrong_proof_on_call != Some(self.calls.len()) {
                proof.retarget_for_fake_driver(key.clone());
            }
            if let Some(run_dir) = &self.cleanup_failure_run_dir {
                proof.staged_cleanup = Some(super::R2StagedCleanup {
                    run_dir: run_dir.clone(),
                    expected_index: proof.staged_tree_index.clone(),
                });
            }
            Ok(proof)
        }
    }

    const REVIEWED_MANIFEST_PATH: &str = "fixtures/cell-current/input-manifest-r1.json";
    const REVIEWED_PROFILE_PATH: &str =
        "fixtures/cell-current/reference-profile-r1-provisional.json";
    const PREPARED_CANDIDATE_ROOT: &str =
        ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate";
    const PREPARED_ACTIVE_SOURCES: &[&str] = &[
        "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
        "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
        "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
        "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
        "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice",
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice",
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice",
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice",
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice",
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice",
        "orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib",
    ];

    struct TestRoot {
        path: PathBuf,
    }

    impl TestRoot {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock is after the Unix epoch")
                .as_nanos();
            let path = std::env::current_dir()
                .expect("read workflow test directory")
                .join(format!(
                    "powerscope-cell-current-workflow-{}-{stamp}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
            fs::create_dir(&path).expect("create disposable workflow root");
            Self { path }
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn copy_prepared_candidate(root: &TestRoot) {
        for relative in PREPARED_ACTIVE_SOURCES {
            let source = Path::new(PREPARED_CANDIDATE_ROOT).join(relative);
            let destination = root.path.join(relative);
            fs::create_dir_all(
                destination
                    .parent()
                    .expect("reviewed source path has a parent"),
            )
            .expect("create copied candidate source parent");
            fs::copy(&source, &destination).unwrap_or_else(|error| {
                panic!(
                    "copy reviewed candidate source {}: {error}",
                    source.display()
                )
            });
        }
    }

    fn load_reviewed_fixture(root: &TestRoot) -> (InputManifest, ReferenceProfile) {
        copy_prepared_candidate(root);
        let manifest = fs::read(REVIEWED_MANIFEST_PATH)
            .expect("the reviewed Task 5 input manifest fixture exists");
        let inputs = crate::cell_current::load_inputs(&manifest, &root.path)
            .expect("the reviewed manifest verifies the prepared candidate snapshot");
        let profile = fs::read(REVIEWED_PROFILE_PATH)
            .expect("the reviewed Task 5 provisional profile fixture exists");
        let profile = crate::cell_current::parse_profile(&profile, &inputs)
            .expect("the provisional profile binds the exact reviewed manifest bytes");
        (inputs, profile)
    }

    fn fake_r2_readiness_components() -> (
        InputManifest,
        ReferenceProfile,
        crate::cell_current::types::NativeAttemptIssueStatus,
        crate::cell_current::types::NativeRecipeImplementationReview,
        super::R2NativeInvocationProof,
        super::NativeRecipeMeasuredCodeState,
    ) {
        fake_r2_readiness_components_for_inputs(false)
    }

    pub(super) fn fake_r2_readiness_components_for_inputs(
        amended: bool,
    ) -> (
        InputManifest,
        ReferenceProfile,
        crate::cell_current::types::NativeAttemptIssueStatus,
        crate::cell_current::types::NativeRecipeImplementationReview,
        super::R2NativeInvocationProof,
        super::NativeRecipeMeasuredCodeState,
    ) {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::load_inputs(
            &fs::read(repository.join(if amended {
                "fixtures/cell-current/input-manifest-r2-readiness.json"
            } else {
                "fixtures/cell-current/input-manifest-r2.json"
            }))
            .expect("R2 input fixture exists"),
            &repository.join(PREPARED_CANDIDATE_ROOT),
        )
        .expect("R2 input fixture parses");
        let profile = crate::cell_current::parse_profile(
            &fs::read(repository.join(if amended {
                "fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
            } else {
                "fixtures/cell-current/reference-profile-r2-provisional.json"
            }))
            .expect("R2 profile fixture exists"),
            &inputs,
        )
        .expect("R2 profile binds the exact input bytes");
        let diagnostic = super::parse_native_diagnostic_with_format(
            &if amended {
                amended_native_diagnostic()
            } else {
                valid_native_diagnostic()
            },
            b"",
            super::NativeDiagnosticFormat::for_inputs(&inputs),
        )
        .expect("route-specific diagnostic fixture parses");
        let direct = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &profile, 0)
            .expect("R2 direct diagnostic binds");
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            &inputs,
            &profile,
            0,
            direct.clone(),
        )
        .expect("R2 effective settings bind");
        let maximum = crate::cell_current::trace::native_maximum_step_observation(
            &[0.0, profile.level(0).unwrap().maximum_timestep_s()],
            profile.level(0).unwrap().maximum_timestep_s(),
        )
        .expect("synthetic raw gap meets the cap");
        let proof = super::R2NativeInvocationProof::from_checked_components(
            crate::cell_current::InvocationKey::try_new(
                crate::cell_current::InvocationPhase::Readiness,
                crate::cell_current::EventId::try_new(0).expect("first R2 event is valid"),
                1,
                1,
                crate::cell_current::CaseKind::Calibration,
                0,
            )
            .expect("first R2 invocation key is valid"),
            crate::cell_current::types::StagedNativeSourceIndex::from_r2_manifest(&inputs)
                .expect("R2 staged index derives"),
            hash('a'),
            hash('b'),
            hash('c'),
            direct,
            effective,
            maximum,
            None,
        )
        .expect("synthetic checked invocation proof is valid");
        let issue = inputs
            .license_assumption()
            .expect("R2 has the user assumption")
            .upstream_issue_url()
            .to_owned();
        let issue_status = crate::cell_current::types::NativeAttemptIssueStatus::try_new(
            crate::cell_current::types::UpstreamIssueStatus::RepliedNonContradictory,
            issue,
            vec![
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465847439".to_owned(),
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465895330".to_owned(),
            ],
            "Both recorded maintainer replies are non-contradictory provenance leads and do not bind the exact pinned blob to a licensed build.".to_owned(),
        )
        .expect("closed no-reply issue snapshot is valid");
        let review = crate::cell_current::types::NativeRecipeImplementationReview::parse(
            br#"{
                "implementation_commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "independent_code_review_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "reviewer":"gpt_5_6_sol",
                "verdict":"approved",
                "native_recipe_spec_sha256":"78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a",
                "native_recipe_approval_sha256":"46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd",
                "reviewed_non_build_untracked_allowlist":[]
            }"#,
        )
        .expect("synthetic independent review record is exact and closed");
        let review = if amended {
            let mut value = serde_json::to_value(&review).unwrap();
            value["format_version"] = serde_json::json!(2);
            value["reviewer"] = serde_json::json!("independent");
            value["run_identity"] = serde_json::json!({
                "input_manifest_sha256": inputs.original_bytes_sha256().as_str(),
                "profile_sha256": profile.profile_sha256().as_str(),
                "native_tool_sha256": inputs.ngspice().executable_sha256().as_str(),
                "executable_sha256": "c".repeat(64),
                "executable_byte_len": 1
            });
            crate::cell_current::types::NativeRecipeImplementationReview::parse(
                &serde_json::to_vec(&value).unwrap(),
            )
            .unwrap()
        } else {
            review
        };
        let state =
            super::NativeRecipeMeasuredCodeState::try_new("a".repeat(40), false, Vec::new())
                .expect("synthetic clean reviewed code state is valid");
        (inputs, profile, issue_status, review, proof, state)
    }

    struct NeverRunner {
        calls: usize,
    }

    impl ReferenceRunner for NeverRunner {
        fn reference(&mut self, _case: &Case, _level: usize) -> crate::cell_current::Result<Trace> {
            self.calls += 1;
            panic!("the audited blocked readiness path must not launch a reference call")
        }
    }

    struct RecordingRunner<'a> {
        inputs: &'a InputManifest,
        profile: &'a ReferenceProfile,
        calls: Vec<(CaseId, usize)>,
    }

    impl ReferenceRunner for RecordingRunner<'_> {
        fn reference(&mut self, case: &Case, level: usize) -> crate::cell_current::Result<Trace> {
            self.calls.push((case.id().clone(), level));
            Ok(synthetic_trace(self.inputs, self.profile, case, level)
                .expect("recording fake must construct a trace with the requested identity"))
        }
    }

    struct WrongStorageOutputRunner<'a> {
        inputs: &'a InputManifest,
        profile: &'a ReferenceProfile,
        wrong_case_id: CaseId,
        calls: Vec<(CaseId, usize)>,
    }

    impl ReferenceRunner for WrongStorageOutputRunner<'_> {
        fn reference(&mut self, case: &Case, level: usize) -> crate::cell_current::Result<Trace> {
            self.calls.push((case.id().clone(), level));
            let output_override = if case.id() == &self.wrong_case_id {
                Some(synthetic_flat_curve(self.profile, case, 0.0))
            } else {
                None
            };
            Ok(
                synthetic_trace_with_output(
                    self.inputs,
                    self.profile,
                    case,
                    level,
                    output_override,
                )
                .expect("recording fake must construct a trace with the requested identity"),
            )
        }
    }

    #[test]
    fn audited_native_readiness_is_blocked_before_any_reference_launch() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let mut runner = NeverRunner { calls: 0 };

        let report = check_readiness(&inputs, &profile, &mut runner)
            .expect("source-audit uncertainty is a BLOCKED result, not a native launch error");

        assert_eq!(report.outcome(), Readiness::Blocked);
        assert_eq!(report.completed_invocation_count(), 0);
        assert_eq!(runner.calls, 0);
        assert!(report
            .blockers()
            .contains(&ReadinessBlocker::SourceRecipeUnapproved));
        assert!(report
            .blockers()
            .contains(&ReadinessBlocker::EffectiveMaximumTimestepUnproven));
        assert!(report.blockers().contains(&ReadinessBlocker::StaleManifest));
    }

    #[test]
    fn readiness_rejects_every_held_out_kind_before_recording_fake_launch() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let mut runner = NeverRunner { calls: 0 };

        for kind in [
            crate::cell_current::CaseKind::HeldOut,
            crate::cell_current::CaseKind::HeldOutInitialControl,
            crate::cell_current::CaseKind::HeldOutFinalControl,
        ] {
            let case = crate::cell_current::cases(&inputs, kind)
                .expect("the canonical held-out case grid exists")
                .into_iter()
                .next()
                .expect("every held-out kind has a first case");
            assert!(request_readiness_reference(&mut runner, &case, 0).is_err());
        }
        assert_eq!(runner.calls, 0, "held-out requests must fail before launch");
    }

    #[test]
    fn recording_fake_stops_at_the_checked_resource_cap() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events()
            .with_test_readiness_maximum_child_invocations(1);
        let profile = profile_for(&inputs);
        let mut runner = RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
        };

        let report = execute_readiness(
            &inputs,
            &profile,
            &mut runner,
            NativeReadinessPreflight::default(),
        )
        .expect("resource exhaustion is a bounded BLOCKED report");

        assert_eq!(report.outcome(), Readiness::Blocked);
        assert_eq!(report.completed_invocation_count(), 1);
        assert_eq!(runner.calls.len(), 1);
        assert_eq!(report.blockers(), &[ReadinessBlocker::ResourceExhausted]);
    }

    #[test]
    fn readiness_rejects_an_unexpected_storage_q_from_a_fake_trace() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let event = inputs
            .events()
            .iter()
            .find(|event| {
                event.cell() == crate::cell_current::Cell::Edfxtp1
                    && crate::cell_current::expected_output(event, true)
                        .expect("canonical storage event has expected Q")
                        == crate::cell_current::Bit::High
            })
            .expect("synthetic catalogue has a storage event that drives Q high");
        let case = crate::cell_current::cases(&inputs, crate::cell_current::CaseKind::Calibration)
            .expect("the calibration grid exists")
            .into_iter()
            .find(|case| {
                case.id().event() == event.id()
                    && case.id().slew_index() == 1
                    && case.id().load_index() == 1
            })
            .expect("the selected storage event has a midpoint calibration case");
        let mut runner = WrongStorageOutputRunner {
            inputs: &inputs,
            profile: &profile,
            wrong_case_id: case.id().clone(),
            calls: Vec::new(),
        };

        let report = execute_readiness(
            &inputs,
            &profile,
            &mut runner,
            NativeReadinessPreflight::default(),
        )
        .expect("a fake trace mismatch becomes a bounded BLOCKED report");

        assert_eq!(report.outcome(), Readiness::Blocked);
        assert_eq!(
            report.blockers(),
            &[ReadinessBlocker::TraceIdentityMismatch]
        );
        assert_eq!(
            runner.calls.len(),
            usize::try_from(report.completed_invocation_count()).unwrap() + 1,
            "the invalid fake output is rejected immediately after its one launch"
        );
        assert!(runner.calls.len() < 756);
    }

    #[test]
    fn reviewed_blocked_readiness_publishes_a_zero_call_durable_summary() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (inputs, profile) = load_reviewed_fixture(&root);

        let publication = publish_blocked_readiness_at(&inputs, &profile, &root.path, "blocked")
            .expect("the exact reviewed source gate publishes a durable zero-call BLOCKED report");
        assert_eq!(publication.readiness().outcome(), Readiness::Blocked);
        assert_eq!(publication.readiness().completed_invocation_count(), 0);
        assert!(publication.summary_len() > 0);

        let summary = fs::read(root.path.join("blocked/summary.json"))
            .expect("the immutable blocked summary is published last");
        assert_eq!(
            publication.summary_sha256_hex(),
            format!("{:x}", DigestSha256::digest(&summary)),
            "the portable renderer binds the exact durable summary bytes"
        );
        let json: serde_json::Value =
            serde_json::from_slice(&summary).expect("the durable summary is complete JSON");
        assert_eq!(json["phase"], "readiness");
        assert_eq!(json["outcome"], "blocked");
        assert_eq!(json["launched_invocation_count"], 0);
        assert_eq!(
            json["identities"]["input_manifest_sha256"],
            super::REVIEWED_INPUT_MANIFEST_SHA256
        );
        assert_eq!(
            json["identities"]["profile_sha256"],
            super::REVIEWED_PROFILE_SHA256
        );
        assert_eq!(
            json["identities"]["source_snapshot_sha256"],
            super::REVIEWED_SOURCE_SNAPSHOT_SHA256
        );
        assert_eq!(
            json["identities"]["measured_source_revision"],
            "cda3df2a40a56fbc51a320205445be338492363e",
            "the report derives the revision from the reviewed HD source entries"
        );
        assert_eq!(
            json["readiness"]["value"]["source_audit_sha256"],
            "9332faae6c7d7a818ab4819bead348bc2aa1f1995d9bf65c7b61f0ddb0f71b4e"
        );
        assert_eq!(
            json["readiness"]["value"]["source_inventory_sha256"],
            "76e8bd0a6869c76720641c94fad3cac9c621d4799640c91eb3cda2caf7f9f40c"
        );
        assert_eq!(json["readiness"]["value"]["native_recipe_approved"], false);
        assert!(json["expected_invocation_artifacts"]
            .as_array()
            .expect("canonical invocation artifacts are an array")
            .iter()
            .all(|artifact| {
                artifact["state"] == "unrun"
                    && artifact["artifact_sha256"]["availability"] == "unavailable"
                    && artifact["deck_sha256"]["availability"] == "unavailable"
            }));
        assert!(!root.path.join("blocked/invocations").exists());

        let portable = publication.render_portable();
        assert!(portable.contains("outcome=blocked"));
        assert!(portable.contains(publication.summary_sha256_hex()));
        assert!(portable.contains("source_recipe_unapproved"));
        assert!(!portable.contains(root.path.to_str().expect("test root is UTF-8")));
    }

    #[test]
    fn audited_publication_rejects_unreviewed_schema_valid_inputs_before_attempt_creation() {
        let root = TestRoot::new();
        let inputs = crate::cell_current::inputs::test_manifest_for_events()
            .with_test_readiness_attempt_byte_cap(2 * 1024 * 1024);
        let profile = profile_for(&inputs);

        assert!(
            publish_blocked_readiness_at(&inputs, &profile, &root.path, "unreviewed").is_err(),
            "a schema-valid synthetic manifest/profile must not inherit the fixed native audit"
        );
        assert!(
            !root.path.join("unreviewed").exists(),
            "input provenance rejection must happen before attempt creation"
        );
    }

    #[test]
    fn reviewed_fixture_pair_loads_the_prepared_candidate_snapshot() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (_inputs, _profile) = load_reviewed_fixture(&root);
    }

    #[test]
    fn reviewed_candidate_publishes_only_a_zero_call_blocked_source_recipe_report() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (inputs, profile) = load_reviewed_fixture(&root);

        let publication = publish_blocked_readiness_at(&inputs, &profile, &root.path, "reviewed")
            .expect("the exact reviewed candidate has a durable blocked readiness result");

        assert_eq!(publication.outcome(), Readiness::Blocked);
        assert_eq!(publication.readiness().completed_invocation_count(), 0);
        assert!(!inputs.adapter_required());
        assert!(inputs.approved_adapter_sha256().is_none());
        let portable = publication.render_portable();
        assert!(portable.contains("source_recipe_unapproved"));
        assert!(
            !portable
                .lines()
                .any(|line| line.starts_with("blocker=adapter")),
            "the direct HD candidate has matching primitive names and needs no adapter blocker"
        );
    }

    #[test]
    fn reviewed_publication_rejects_a_changed_profile_before_attempt_creation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        copy_prepared_candidate(&root);
        let manifest = fs::read(REVIEWED_MANIFEST_PATH).expect("read reviewed manifest");
        let inputs = crate::cell_current::load_inputs(&manifest, &root.path)
            .expect("reviewed manifest loads before profile mutation");
        let mut profile = fs::read(REVIEWED_PROFILE_PATH).expect("read reviewed profile");
        profile.push(b'\n');
        let profile = crate::cell_current::parse_profile(&profile, &inputs)
            .expect("whitespace-only profile mutation remains schema-valid");

        assert!(
            publish_blocked_readiness_at(&inputs, &profile, &root.path, "changed-profile").is_err(),
            "a changed provisional profile cannot receive the fixed source audit"
        );
        assert!(
            !root.path.join("changed-profile").exists(),
            "profile binding must reject before attempt creation"
        );
    }

    #[test]
    fn reviewed_publication_rejects_a_changed_manifest_before_attempt_creation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        copy_prepared_candidate(&root);
        let mut manifest: serde_json::Value = serde_json::from_slice(
            &fs::read(REVIEWED_MANIFEST_PATH).expect("read reviewed manifest"),
        )
        .expect("reviewed manifest is JSON");
        manifest["sources"][0]["license"] = serde_json::json!("BSD-3-Clause");
        let manifest = serde_json::to_vec(&manifest).expect("changed manifest serializes");
        let inputs = crate::cell_current::load_inputs(&manifest, &root.path)
            .expect("a schema-valid changed manifest still verifies its candidate bytes");

        let mut profile: serde_json::Value = serde_json::from_slice(
            &fs::read(REVIEWED_PROFILE_PATH).expect("read reviewed profile"),
        )
        .expect("reviewed profile is JSON");
        profile["input_manifest_sha256"] =
            serde_json::json!(format!("{:x}", DigestSha256::digest(&manifest)));
        let profile = serde_json::to_vec(&profile).expect("changed profile serializes");
        let profile = crate::cell_current::parse_profile(&profile, &inputs)
            .expect("a matching schema-valid profile parses with the changed manifest");

        assert!(
            publish_blocked_readiness_at(&inputs, &profile, &root.path, "changed-manifest")
                .is_err(),
            "a changed manifest cannot receive the fixed source audit"
        );
        assert!(
            !root.path.join("changed-manifest").exists(),
            "manifest binding must reject before attempt creation"
        );
    }

    #[test]
    fn reviewed_publication_rejects_a_changed_snapshot_before_attempt_creation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (inputs, profile) = load_reviewed_fixture(&root);
        let snapshot = inputs
            .snapshot_root()
            .expect("reviewed manifest owns a private verified snapshot");
        fs::write(
            snapshot.join("hd/cells/inv/sky130_fd_sc_hd__inv_1.spice"),
            b"* changed after snapshot verification\n",
        )
        .expect("mutate only the disposable verified snapshot");

        assert!(
            publish_blocked_readiness_at(&inputs, &profile, &root.path, "changed-snapshot")
                .is_err(),
            "a changed candidate snapshot cannot be relabeled as a source-audited block"
        );
        assert!(
            !root.path.join("changed-snapshot").exists(),
            "snapshot binding must reject before attempt creation"
        );
    }

    #[test]
    fn proven_readiness_fake_uses_the_exact_756_calibration_and_control_calls() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let mut runner = RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
        };

        let report = execute_readiness(
            &inputs,
            &profile,
            &mut runner,
            NativeReadinessPreflight::default(),
        )
        .expect("the fake has one valid trace for every fixed readiness invocation");

        assert_eq!(
            report.outcome(),
            Readiness::Ready,
            "unexpected readiness blockers: {:?}",
            report.blockers()
        );
        assert_eq!(report.expected_invocation_count(), 756);
        assert_eq!(report.completed_invocation_count(), 756);
        assert_eq!(runner.calls.len(), 756);
        assert_eq!(
            runner.calls.iter().collect::<BTreeSet<_>>().len(),
            756,
            "the readiness fake must never reuse an invocation"
        );
        assert!(runner.calls.iter().all(|(case_id, level)| {
            *level < 3
                && case_id.slew_index() == 1
                && case_id.load_index() == 1
                && matches!(
                    case_id.kind(),
                    crate::cell_current::CaseKind::Calibration
                        | crate::cell_current::CaseKind::CalibrationInitialControl
                        | crate::cell_current::CaseKind::CalibrationFinalControl
                )
        }));
        let first_nine = &runner.calls[..9];
        assert!(first_nine
            .iter()
            .all(|(case_id, _)| case_id.event().get() == 0));
        assert_eq!(
            first_nine
                .iter()
                .map(|(case_id, level)| (case_id.kind(), *level))
                .collect::<Vec<_>>(),
            vec![
                (crate::cell_current::CaseKind::Calibration, 0),
                (crate::cell_current::CaseKind::Calibration, 1),
                (crate::cell_current::CaseKind::Calibration, 2),
                (crate::cell_current::CaseKind::CalibrationInitialControl, 0),
                (crate::cell_current::CaseKind::CalibrationInitialControl, 1),
                (crate::cell_current::CaseKind::CalibrationInitialControl, 2),
                (crate::cell_current::CaseKind::CalibrationFinalControl, 0),
                (crate::cell_current::CaseKind::CalibrationFinalControl, 1),
                (crate::cell_current::CaseKind::CalibrationFinalControl, 2),
            ],
            "the approved pilot begins with the inverter midpoint and both controls at all levels"
        );
    }

    #[test]
    fn ngspice47_option_diagnostic_requires_one_complete_effective_settings_block() {
        let stdout = valid_option_diagnostic();

        let diagnostic = parse_option_diagnostic(stdout, b"")
            .expect("the exact ngspice-47 option grammar parses");
        assert_eq!(diagnostic.operating_temperature_c(), 25.0);
        assert_eq!(diagnostic.model_nominal_temperature_c(), 30.0);
        assert_eq!(diagnostic.integration_method_name(), "GEAR");
        assert_eq!(diagnostic.absolute_current_tolerance_a(), 1.0e-12);
        assert_eq!(diagnostic.relative_tolerance(), 1.0e-5);

        let missing_temperature = stdout
            .windows(b"temp = 298.150000".len())
            .position(|window| window == b"temp = 298.150000")
            .map(|index| {
                let mut bytes = stdout.to_vec();
                bytes.splice(
                    index..index + b"temp = 298.150000".len(),
                    std::iter::empty(),
                );
                bytes
            })
            .expect("fixture has the required temperature field");
        let duplicate_temperature = {
            let mut bytes = stdout.to_vec();
            let insertion = b"temp = 298.150000\n";
            let marker = b"tnom = 303.150000\n";
            let index = bytes
                .windows(marker.len())
                .position(|window| window == marker)
                .expect("fixture has the model nominal temperature field");
            bytes.splice(index..index, insertion.iter().copied());
            bytes
        };
        let unknown_line = {
            let mut bytes = stdout.to_vec();
            let marker = b"KLU\n";
            let index = bytes
                .windows(marker.len())
                .position(|window| window == marker)
                .expect("fixture has the source-supported matrix solver line");
            bytes.splice(
                index..index + marker.len(),
                b"UNKNOWN_SOLVER\n".iter().copied(),
            );
            bytes
        };
        for malformed in [missing_temperature, duplicate_temperature, unknown_line] {
            assert!(parse_option_diagnostic(&malformed, b"").is_err());
        }
    }

    fn amended_native_diagnostic() -> Vec<u8> {
        include_bytes!("../../fixtures/cell-current/ngspice-47-r2-readiness-diagnostic.txt")
            .to_vec()
    }

    fn amended_diagnostic_inputs() -> (InputManifest, ReferenceProfile) {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-readiness.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        (inputs, profile)
    }

    fn settling_diagnostic_inputs() -> (InputManifest, ReferenceProfile) {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-readiness.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        (inputs, profile)
    }

    fn parse_amended_diagnostic(
        stdout: &[u8],
    ) -> crate::cell_current::Result<super::NativeRuntimeDiagnostic> {
        super::parse_native_diagnostic_with_format(
            stdout,
            b"",
            super::NativeDiagnosticFormat::Amended,
        )
    }

    #[test]
    fn raw_header_replay_correction_is_bound_to_the_exact_amended_pair() {
        let (inputs, profile) = amended_diagnostic_inputs();
        assert_eq!(profile.ngspice_command_header(), "ngspice-47, Build ");
        let (_, settling_profile) = settling_diagnostic_inputs();
        assert_eq!(
            settling_profile.ngspice_command_header(),
            "ngspice-47, Build "
        );
        let legacy_inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2.json"
        ))
        .unwrap();
        let legacy_profile = crate::cell_current::parse_profile(
            include_bytes!("../../fixtures/cell-current/reference-profile-r2-provisional.json"),
            &legacy_inputs,
        )
        .unwrap();
        assert_eq!(
            legacy_profile.ngspice_command_header(),
            "ngspice-47, Build KLU CIDER-1.b1 XSPICE"
        );
        let mut changed = include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
        )
        .to_vec();
        changed.push(b' ');
        let changed_profile = crate::cell_current::parse_profile(&changed, &inputs).unwrap();
        assert_eq!(
            changed_profile.ngspice_command_header(),
            legacy_profile.ngspice_command_header()
        );
        let mut changed = include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
        )
        .to_vec();
        changed.push(b' ');
        let changed_profile = crate::cell_current::parse_profile(&changed, &inputs).unwrap();
        assert_eq!(
            changed_profile.ngspice_command_header(),
            legacy_profile.ngspice_command_header()
        );
    }

    #[test]
    fn approved_settling_window_replays_the_exact_failed_native_trace() {
        let raw =
            include_bytes!("../../fixtures/cell-current/ngspice-47-r2-settling-trace.raw.txt");
        assert_eq!(
            format!("{:x}", DigestSha256::digest(raw)),
            "ec2e1b1aa9c4973a966764c37aadff78d6820a7f9e50f5e6f06dbb75660fd41d"
        );
        let (inputs, profile) = settling_diagnostic_inputs();
        let case = super::readiness_cases(&inputs)
            .unwrap()
            .values()
            .find(|case| {
                case.id().event().get() == 3
                    && case.id().kind() == super::CaseKind::CalibrationFinalControl
                    && case.id().slew_index() == 1
                    && case.id().load_index() == 1
            })
            .unwrap()
            .clone();
        let stdout = include_bytes!("../../docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-5/invocations/readiness/event-03-calibration_final_control-slew-1-load-1/level-0.stdout.txt");
        let diagnostic = parse_amended_diagnostic(stdout).unwrap();
        let direct = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &profile, 0)
            .unwrap();
        let effective =
            EffectiveSettingsEvidence::from_verified_r2_direct_source(&inputs, &profile, 0, direct)
                .unwrap();
        let rendered = super::render_checked_deck(&inputs, &profile, &case, 0).unwrap();
        assert_eq!(
            rendered.bytes(),
            include_bytes!("../../docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-5/native/call-0033/deck.cir")
        );
        let context = super::RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            &inputs,
            &profile,
            effective,
        )
        .unwrap();
        let trace = super::parse_trace(raw, &case, &profile, &context)
            .expect("the approved later settling window accepts the unchanged saved trace");
        assert_eq!(
            trace.provenance().raw_sha256().as_str(),
            "ec2e1b1aa9c4973a966764c37aadff78d6820a7f9e50f5e6f06dbb75660fd41d"
        );

        let old_profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        let direct = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &old_profile, 0)
            .unwrap();
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            &inputs,
            &old_profile,
            0,
            direct,
        )
        .unwrap();
        let rendered = super::render_checked_deck(&inputs, &old_profile, &case, 0).unwrap();
        let old_context = super::RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            &inputs,
            &old_profile,
            effective,
        )
        .unwrap();
        assert!(super::parse_trace(raw, &case, &old_profile, &old_context)
            .unwrap_err()
            .to_string()
            .contains("output voltage spread exceeds its settling limit"));
    }

    #[test]
    fn raw_header_replay_checks_saved_waveform_and_rejects_foreign_headers() {
        let raw = include_bytes!("../../docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-3/trace.raw.txt");
        assert_eq!(
            format!("{:x}", DigestSha256::digest(raw)),
            "98c308ef53ba410778f9faca6de3794a93c24f4e0206dd7797b208e8054b0eed"
        );
        let (inputs, profile) = amended_diagnostic_inputs();
        let cases = super::readiness_cases(&inputs).unwrap();
        let case = cases
            .values()
            .find(|case| {
                case.id().event().get() == 0
                    && case.id().kind() == super::CaseKind::Calibration
                    && case.id().slew_index() == 1
                    && case.id().load_index() == 1
            })
            .unwrap();
        let diagnostic = parse_amended_diagnostic(&amended_native_diagnostic()).unwrap();
        let direct = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &profile, 0)
            .unwrap();
        let effective =
            EffectiveSettingsEvidence::from_verified_r2_direct_source(&inputs, &profile, 0, direct)
                .unwrap();
        let rendered = super::render_checked_deck(&inputs, &profile, case, 0).unwrap();
        assert_eq!(rendered.bytes(), include_bytes!("../../docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-3/deck.cir"));
        let context = super::RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            &inputs,
            &profile,
            effective,
        )
        .unwrap();
        let trace = super::parse_trace(raw, case, &profile, &context)
            .expect("saved waveform passes the reviewed raw reader and semantic checks");
        assert_eq!(
            trace.provenance().raw_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(raw))
        );
        assert!(trace.provenance().parsed_raw_component_sha256().is_some());
        assert!(trace
            .provenance()
            .native_maximum_step_observation()
            .is_some());
        let root = TestRoot::new();
        let attempt =
            crate::cell_current::evidence::new_attempt(&root.path, "raw-failure").unwrap();
        let key = crate::cell_current::InvocationKey::try_new(
            crate::cell_current::InvocationPhase::Readiness,
            case.id().event(),
            1,
            1,
            super::CaseKind::Calibration,
            0,
        )
        .unwrap();
        let mut budget = super::AttemptBudget::try_new(inputs.phase_limits().readiness()).unwrap();
        budget.enable_readiness_storage().unwrap();
        budget.reserve_readiness_invocation().unwrap();
        let reserved = budget.reserved_artifact_bytes();
        let foreign_raw = std::str::from_utf8(raw).unwrap().replacen(
            "Command: ngspice-47, Build ",
            "Command: /Users/synthetic/private",
            1,
        );
        let error = super::parse_retained_r2_trace(
            foreign_raw.as_bytes(),
            case,
            &profile,
            &context,
            &key,
            &attempt,
            &mut budget,
        )
        .unwrap_err();
        assert!(matches!(error, crate::cell_current::Error::Trace(_)));
        let record_path = root.path.join("raw-failure").join(
            super::r2_invocation_artifact_path(&key)
                .unwrap()
                .with_extension("trace-failure.json"),
        );
        let bytes = fs::read(&record_path).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("/Users/"));
        let record: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(record["format"], "powerscope-native-trace-failure-v1");
        assert!(record["reason"]
            .as_str()
            .unwrap()
            .contains("command header"));
        assert_eq!(
            record["invocation_key"],
            serde_json::to_value(&key).unwrap()
        );
        assert_eq!(
            record["input_manifest_sha256"],
            inputs.original_bytes_sha256().as_str()
        );
        assert_eq!(record["profile_sha256"], profile.profile_sha256().as_str());
        assert_eq!(record["deck_sha256"], context.deck_sha256().as_str());
        assert_eq!(
            record["raw_sha256"],
            format!("{:x}", DigestSha256::digest(foreign_raw.as_bytes()))
        );
        assert_eq!(budget.reserved_artifact_bytes(), reserved);
        assert!(budget.reserve_artifact(1).is_err());
        assert_eq!(fs::read(record_path).unwrap(), bytes);
        let original = std::str::from_utf8(raw).unwrap();
        for header in [
            "ngspice-46, Build ",
            "ngspice-47, Build foreign",
            "ngspice-47, Build KLU CIDER-1.b1 XSPICE",
            "ngspice-47, Build",
        ] {
            let changed = original.replacen(
                "Command: ngspice-47, Build \n",
                &format!("Command: {header}\n"),
                1,
            );
            let error =
                super::parse_trace(changed.as_bytes(), case, &profile, &context).unwrap_err();
            assert!(error.to_string().contains("command header"));
        }
    }

    #[test]
    fn amended_diagnostic_replays_exact_saved_output_without_crossing_legacy_routes() {
        let stdout = amended_native_diagnostic();
        assert_eq!(
            format!("{:x}", DigestSha256::digest(&stdout)),
            "03f150cc31a5c680ddcfca15d6ffb3618a1c6d129a469bea3dc732c35ad0771d"
        );
        let (inputs, profile) = amended_diagnostic_inputs();
        let diagnostic = parse_amended_diagnostic(&stdout).unwrap();
        let settings = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &profile, 0)
            .unwrap();
        assert_eq!(
            settings.diagnostic_stdout_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(&stdout))
        );
        assert_eq!(
            diagnostic.nfet().selected_model(),
            super::NATIVE_NFET_SCOPED_MODEL
        );
        assert_eq!(
            diagnostic.pfet().selected_model(),
            super::NATIVE_PFET_SCOPED_MODEL
        );
        assert_eq!(diagnostic.nfet().model_group(), "BSIM4v5");
        assert_eq!(diagnostic.nfet().model_tnom_c(), 30.0);
        assert_eq!(diagnostic.pfet().model_tnom_c(), 30.0);
        assert_eq!(settings.operating_temperature_c(), 25.0);
        assert!(parse_native_diagnostic(&stdout, b"").is_err());
        assert!(parse_amended_diagnostic(&valid_native_diagnostic()).is_err());

        let legacy_inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2.json"
        ))
        .unwrap();
        let legacy_profile = crate::cell_current::parse_profile(
            include_bytes!("../../fixtures/cell-current/reference-profile-r2-provisional.json"),
            &legacy_inputs,
        )
        .unwrap();
        let legacy = parse_native_diagnostic(&valid_native_diagnostic(), b"").unwrap();
        legacy
            .verify_r2_binding(&legacy_inputs, &legacy_profile, 0)
            .unwrap();
        assert!(legacy.verify_r2_binding(&inputs, &profile, 0).is_err());
        assert!(diagnostic
            .verify_r2_binding(&legacy_inputs, &legacy_profile, 0)
            .is_err());
        let mut changed_profile = include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
        )
        .to_vec();
        changed_profile.push(b' ');
        let changed_profile =
            crate::cell_current::parse_profile(&changed_profile, &inputs).unwrap();
        assert!(diagnostic
            .verify_r2_binding(&inputs, &changed_profile, 0)
            .is_err());
    }

    #[test]
    fn amended_diagnostic_keeps_controls_and_marker_spoofing_out_of_the_block() {
        let original = String::from_utf8(amended_native_diagnostic()).unwrap();
        // Surrounding progress CRs remain hashed, not stripped or interpreted.
        let surrounded = format!("progress 0\rprogress 1\r\n{original}done\r\n");
        let parsed = parse_amended_diagnostic(surrounded.as_bytes()).unwrap();
        assert_eq!(
            parsed.stdout_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(surrounded.as_bytes()))
        );
        let mut malformed = vec![
            original.replace("ngspice-47\n", "ngspice-47\r\n"),
            original.replace(
                "POWERSCOPE_NATIVE_VERSION\n",
                "POWERSCOPE_NATIVE_VERSION\r\n",
            ),
            original.replace("POWERSCOPE_NATIVE_SCALE\n", "POWERSCOPE_NATIVE_OTHER\n"),
            original.replace(
                "POWERSCOPE_NATIVE_SCALE\n",
                "POWERSCOPE_NATIVE_SCALE\nPOWERSCOPE_NATIVE_SCALE\n",
            ),
            original.replace("POWERSCOPE_NATIVE_SCALE\n", ""),
            original
                .replace("POWERSCOPE_NATIVE_OPTIONS\n", "POWERSCOPE_NATIVE_SCALE\n")
                .replacen(
                    "POWERSCOPE_NATIVE_SCALE\n1E-06",
                    "POWERSCOPE_NATIVE_OPTIONS\n1E-06",
                    1,
                ),
            format!("{original}POWERSCOPE_NATIVE_VERSION\r\n"),
            format!("{original}prefix POWERSCOPE_NATIVE_VERSION\n"),
            format!("{original}POWERSCOPE_NATIVE_DIAGNOSTIC_END\n"),
            original.trim_end_matches('\n').to_owned(),
        ];
        for control in ['\t', '\0', '\x1b', '\x7f'] {
            malformed.push(format!("progress{control}\n{original}"));
            malformed.push(original.replace("ngspice-47\n", &format!("ngspice-47{control}\n")));
        }
        for value in malformed {
            assert!(
                parse_amended_diagnostic(value.as_bytes()).is_err(),
                "accepted malformed diagnostic"
            );
        }
        let mut non_ascii = original.into_bytes();
        non_ascii.insert(0, 0xff);
        assert!(parse_amended_diagnostic(&non_ascii).is_err());
        assert!(
            parse_amended_diagnostic(&vec![b'x'; super::MAX_NATIVE_DIAGNOSTIC_BYTES + 1]).is_err()
        );
    }

    #[test]
    fn amended_diagnostic_requires_full_scoped_identity_before_truncated_table() {
        let original = String::from_utf8(amended_native_diagnostic()).unwrap();
        for (from, to) in [
            (super::NATIVE_NFET_SCOPED_MODEL, super::NATIVE_NFET_MODEL),
            (
                super::NATIVE_NFET_SCOPED_MODEL,
                "xpowerscope_n_scale:sky130_fd_pr__nfet_01v8__model.59",
            ),
            (super::NATIVE_NFET_SCOPED_MODEL, "xpowerscope_n_scale:s"),
            (
                super::NATIVE_NFET_SCOPED_MODEL,
                super::NATIVE_PFET_SCOPED_MODEL,
            ),
            (
                "m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8:",
                "m.foreign.msky130_fd_pr__nfet_01v8:",
            ),
            ("model xpowerscope_n_scale:s", "model xpowerscope_p_scale:s"),
            ("model xpowerscope_n_scale:s", "model xpowerscope_n_scale:"),
            (
                "model xpowerscope_n_scale:s",
                "model xpowerscope_n_scale:sk",
            ),
            (
                "model xpowerscope_n_scale:s",
                "model xpowerscope_n_scale:sky130_fd_pr__nfet_01v8__model.58",
            ),
            (
                "model xpowerscope_n_scale:s",
                "model xpowerscope_n_scale:s\n      model xpowerscope_n_scale:s",
            ),
            ("BSIM4v5 models", "BSIM4 models"),
            ("BSIM4v5 models", "BSIM4v6 models"),
            ("Berkeley Short Channel IGFET Model-4", "foreign model"),
        ] {
            assert!(original.contains(from));
            assert!(
                parse_amended_diagnostic(original.replacen(from, to, 1).as_bytes()).is_err(),
                "accepted identity mutation: {to}"
            );
        }
    }

    #[test]
    fn amended_diagnostic_preserves_settings_and_printed_kelvin_rounding_limits() {
        let (inputs, profile) = amended_diagnostic_inputs();
        let original = String::from_utf8(amended_native_diagnostic()).unwrap();
        let check = |value: &str| {
            parse_amended_diagnostic(value.as_bytes())
                .and_then(|parsed| parsed.verify_r2_binding(&inputs, &profile, 0))
        };
        for (from, to) in [
            ("temp = 298.150000", "temp = 299.150000"),
            (
                "Integration Method = GEAR",
                "Integration Method = TRAPEZOIDAL",
            ),
            (
                "reltol      (current) = 1e-05",
                "reltol      (current) = 1e-04",
            ),
            (
                "abstol      (current) = 1e-12",
                "abstol      (current) = 1e-11",
            ),
            (
                "POWERSCOPE_NATIVE_SCALE\n1E-06",
                "POWERSCOPE_NATIVE_SCALE\n2E-06",
            ),
            (
                "POWERSCOPE_NATIVE_COMPATIBILITY\nhsa",
                "POWERSCOPE_NATIVE_COMPATIBILITY\nhs",
            ),
            (
                "version                   4.5",
                "version                   4.6",
            ),
            (
                "version                   4.5",
                "version                   4.500001",
            ),
            ("tnom                303.15", "tnom                30"),
            (
                "tnom                303.15",
                "tnom                303.150501",
            ),
            (
                "tnom                303.15",
                "tnom                303.149499",
            ),
            ("u0              0.028598", "u0              0.04"),
            ("l                 1e-06", "l                 2e-06"),
            ("w                 1e-06", "w                 2e-06"),
            ("nf                     1", "nf                     2"),
            ("tnom                303.15", "tnom                NaN"),
        ] {
            assert!(original.contains(from));
            assert!(
                check(&original.replacen(from, to, 1)).is_err(),
                "accepted settings mutation: {to}"
            );
        }
        // Existing half-unit rounding, applied before Kelvin-to-Celsius conversion.
        for value in ["303.150499", "303.149501"] {
            check(&original.replace(
                "tnom                303.15",
                &format!("tnom                {value}"),
            ))
            .unwrap();
        }
    }

    #[test]
    fn r2_native_diagnostic_requires_the_source_derived_selected_bins_and_full_names() {
        let diagnostic = parse_native_diagnostic(&valid_native_diagnostic(), b"")
            .expect("the complete source-derived R2 diagnostic parses");
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
                .expect("R2 input fixture exists"),
        )
        .expect("R2 input fixture parses");
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
                .expect("R2 profile fixture exists"),
            &inputs,
        )
        .expect("R2 profile binds its manifest");
        diagnostic
            .verify_r2_binding(&inputs, &profile, 0)
            .expect("all selected-bin and settings facts bind to the exact R2 inputs");
        assert_eq!(diagnostic.release(), 47);
        assert_eq!(diagnostic.compatibility(), "hsa");
        assert_eq!(
            diagnostic.nfet().selected_model(),
            "sky130_fd_pr__nfet_01v8__model.58"
        );
        assert_eq!(
            diagnostic.pfet().selected_model(),
            "sky130_fd_pr__pfet_01v8_hvt__model.76"
        );
        assert_eq!(diagnostic.nfet().model_group(), "BSIM4");
        assert_eq!(
            diagnostic.nfet().model_description(),
            "Berkeley Short Channel IGFET Model-4"
        );
        assert_eq!(diagnostic.nfet().finger_count(), 1.0);

        for (from, to) in [
            (
                b"sky130_fd_pr__nfet_01v8__model.58".as_slice(),
                b"sky130_fd_pr__nfet_01v8__model.00".as_slice(),
            ),
            (
                b"m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt".as_slice(),
                b"m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvx".as_slice(),
            ),
        ] {
            let mut malformed = valid_native_diagnostic().to_vec();
            replace_once(&mut malformed, from, to);
            assert!(parse_native_diagnostic(&malformed, b"").is_err());
        }
    }

    #[test]
    fn r2_native_diagnostic_builds_direct_source_settings_without_using_liberty_metadata() {
        let diagnostic = parse_native_diagnostic(&valid_native_diagnostic(), b"")
            .expect("the complete source-derived R2 diagnostic parses");
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
                .expect("R2 input fixture exists"),
        )
        .expect("R2 input fixture parses");
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
                .expect("R2 profile fixture exists"),
            &inputs,
        )
        .expect("R2 profile binds its manifest");

        let direct = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &profile, 0)
            .expect("R2 diagnostics create direct-source settings evidence");
        assert_eq!(direct.process(), Process::Typical);
        assert_eq!(direct.legacy_tt_section(), None);
        assert_eq!(
            direct.direct_model_selection_id(),
            Some("direct_tt_nfet_01v8_pfet_01v8_hvt")
        );
        assert_eq!(
            direct.diagnostic_stdout_sha256(),
            diagnostic.stdout_sha256()
        );
        let portable = serde_json::to_value(&direct)
            .expect("direct-source runtime settings serialize for a later evidence package");
        assert_eq!(portable["operating_temperature_c"], 25.0);
        assert_eq!(portable["process"], "tt");
        assert_eq!(
            portable["direct_model_selection_id"],
            "direct_tt_nfet_01v8_pfet_01v8_hvt"
        );
        assert_eq!(portable["compatibility_settings"][0]["key"], "ngbehavior");
        assert_eq!(portable["compatibility_settings"][0]["value"], "hsa");
        assert!(portable.get("tt_section").is_none());
        assert!(portable.get("maximum_timestep_s").is_none());
    }

    #[test]
    fn r2_native_readiness_stops_on_first_checked_child_failure_and_publishes_no_retry_inventory() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::load_inputs(
            &fs::read(repository.join("fixtures/cell-current/input-manifest-r2.json"))
                .expect("R2 input fixture exists"),
            &repository.join(PREPARED_CANDIDATE_ROOT),
        )
        .expect("R2 input fixture parses");
        let profile = crate::cell_current::parse_profile(
            &fs::read(
                repository.join("fixtures/cell-current/reference-profile-r2-provisional.json"),
            )
            .expect("R2 profile fixture exists"),
            &inputs,
        )
        .expect("R2 profile binds the exact input bytes");
        let diagnostic = parse_native_diagnostic(&valid_native_diagnostic(), b"")
            .expect("synthetic source-derived diagnostic parses");
        let direct = diagnostic
            .r2_direct_source_settings_evidence(&inputs, &profile, 0)
            .expect("R2 direct diagnostic binds");
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            &inputs,
            &profile,
            0,
            direct.clone(),
        )
        .expect("R2 effective settings bind");
        let maximum = crate::cell_current::trace::native_maximum_step_observation(
            &[0.0, profile.level(0).unwrap().maximum_timestep_s()],
            profile.level(0).unwrap().maximum_timestep_s(),
        )
        .expect("synthetic raw gap meets the cap");
        let proof = super::R2NativeInvocationProof::from_checked_components(
            crate::cell_current::InvocationKey::try_new(
                crate::cell_current::InvocationPhase::Readiness,
                crate::cell_current::EventId::try_new(0).expect("first R2 event is valid"),
                1,
                1,
                crate::cell_current::CaseKind::Calibration,
                0,
            )
            .expect("first R2 invocation key is valid"),
            crate::cell_current::types::StagedNativeSourceIndex::from_r2_manifest(&inputs)
                .expect("R2 staged index derives"),
            hash('a'),
            hash('b'),
            hash('c'),
            direct,
            effective,
            maximum,
            None,
        )
        .expect("synthetic checked invocation proof is valid");
        let issue = inputs
            .license_assumption()
            .expect("R2 has the user assumption")
            .upstream_issue_url()
            .to_owned();
        let issue_status = crate::cell_current::types::NativeAttemptIssueStatus::try_new(
            crate::cell_current::types::UpstreamIssueStatus::RepliedNonContradictory,
            issue,
            vec![
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465847439".to_owned(),
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465895330".to_owned(),
            ],
            "Both recorded maintainer replies are non-contradictory provenance leads and do not bind the exact pinned blob to a licensed build.".to_owned(),
        )
        .expect("closed no-reply issue snapshot is valid");
        let review = crate::cell_current::types::NativeRecipeImplementationReview::parse(
            br#"{
                "implementation_commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "independent_code_review_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "reviewer":"gpt_5_6_sol",
                "verdict":"approved",
                "native_recipe_spec_sha256":"78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a",
                "native_recipe_approval_sha256":"46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd",
                "reviewed_non_build_untracked_allowlist":[]
            }"#,
        )
        .expect("synthetic independent review record is exact and closed");
        let state =
            super::NativeRecipeMeasuredCodeState::try_new("a".repeat(40), false, Vec::new())
                .expect("synthetic clean reviewed code state is valid");
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let mut driver = FailingR2Driver {
            proof,
            fail_on_call: 10,
            wrong_proof_on_call: None,
            cleanup_failure_run_dir: None,
            reservation_calls: 0,
            calls: Vec::new(),
        };

        let publication = super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "r2-first-failure",
            issue_status,
            review,
            &mut resolver,
            &mut driver,
        )
        .expect("first failed synthetic child publishes a bounded BLOCKED record");

        assert_eq!(publication.outcome(), Readiness::Blocked);
        assert_eq!(driver.calls.len(), 10);
        assert_eq!(
            resolver.measurements, 21,
            "the transaction records clean code state before and after every launched child"
        );
        let summary = fs::read(root.path.join("r2-first-failure/summary.json"))
            .expect("R2 summary is immutable and published last");
        let portable: serde_json::Value =
            serde_json::from_slice(&summary).expect("R2 summary is portable JSON");
        assert_eq!(portable["completed_invocation_count"], 9);
        assert_eq!(portable["launched_invocation_count"], 10);
        assert_eq!(portable["first_failure"]["code"], "process");
        assert_eq!(portable["invocations"].as_array().unwrap().len(), 756);
        assert_eq!(portable["invocations"][9]["state"], "unrun");
        assert_eq!(portable["accuracy_claim"], "not_evaluated");
        assert_eq!(
            portable["native_recipe_evidence"]["license_assumption"]["display"],
            "Apache-2.0 — user-assumed; upstream unconfirmed"
        );
        assert_eq!(
            portable["native_recipe_evidence"]["native_recipe_approved"],
            true
        );
        assert_eq!(
            portable["native_recipe_evidence"]["implementation_review"]
                ["native_recipe_spec_sha256"],
            "78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a"
        );
        assert_eq!(
            portable["native_recipe_evidence"]["implementation_review"]
                ["native_recipe_approval_sha256"],
            "46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd"
        );
        assert!(portable["output_prefix_was_absent_at_admission"]
            .as_bool()
            .expect("the R2 summary records its exclusive output reservation"));
        assert!(portable["attempt_label_was_absent_at_admission"]
            .as_bool()
            .expect("the R2 summary records its separate label-absence check"));
        assert!(portable["invocations"]
            .as_array()
            .expect("R2 inventory is an array")[..9]
            .iter()
            .all(|record| record["state"] == "launched"));
        assert!(portable["invocations"]
            .as_array()
            .expect("R2 inventory is an array")[9..]
            .iter()
            .all(|record| record["state"] == "unrun"));
        assert_eq!(
            portable["first_failure"]["key"], portable["invocations"][9]["key"],
            "the durable first failure is the first unrun key in canonical order"
        );

        let public_record = publication.render_portable();
        assert!(public_record.starts_with("powerscope-cell-current-native-readiness-r2-v1\n"));
        assert!(public_record.contains("outcome=blocked\n"));
        assert!(public_record.contains("expected_invocations=756\n"));
        assert!(public_record.contains("completed_invocations=9\n"));
        assert!(!public_record.contains(root.path.to_str().expect("test root is UTF-8")));
    }

    #[test]
    fn r2_cleanup_failure_keeps_the_completed_artifact_and_names_its_launched_key() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (inputs, profile, issue_status, review, proof, state) = fake_r2_readiness_components();
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let mut driver = FailingR2Driver {
            proof,
            fail_on_call: usize::MAX,
            wrong_proof_on_call: None,
            cleanup_failure_run_dir: Some(root.path.join("missing-staged-run")),
            reservation_calls: 0,
            calls: Vec::new(),
        };

        let publication = super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "r2-cleanup-failure",
            issue_status,
            review,
            &mut resolver,
            &mut driver,
        )
        .expect("a post-artifact cleanup failure publishes one bounded BLOCKED summary");

        assert_eq!(publication.outcome(), Readiness::Blocked);
        assert_eq!(
            driver.calls.len(),
            1,
            "cleanup failure stops before another child"
        );
        let summary = fs::read(root.path.join("r2-cleanup-failure/summary.json"))
            .expect("the terminal cleanup failure is durably summarized");
        let portable: serde_json::Value =
            serde_json::from_slice(&summary).expect("cleanup failure summary is portable JSON");
        assert_eq!(portable["completed_invocation_count"], 1);
        assert_eq!(portable["launched_invocation_count"], 1);
        assert_eq!(portable["first_failure"]["code"], "cleanup");
        assert_eq!(portable["invocations"][0]["state"], "launched");
        assert_eq!(portable["invocations"][1]["state"], "unrun");
        assert_eq!(
            portable["first_failure"]["key"],
            portable["invocations"][0]["key"]
        );
    }

    #[test]
    fn r2_final_invocation_cleanup_failure_publishes_blocked_with_all_proofs_retained() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        struct LastCleanupDriver {
            inner: FailingR2Driver,
            missing: PathBuf,
        }
        impl super::R2NativeReadinessDriver for LastCleanupDriver {
            fn reserve_output_prefix(&mut self, label: &str) -> crate::cell_current::Result<()> {
                self.inner.reserve_output_prefix(label)
            }
            fn invoke(
                &mut self,
                inputs: &InputManifest,
                profile: &ReferenceProfile,
                admission: &super::NativeAttemptAdmission,
                key: &crate::cell_current::InvocationKey,
                case: &Case,
                budget: &mut super::AttemptBudget,
                attempt: &crate::cell_current::evidence::Attempt,
            ) -> crate::cell_current::Result<super::R2NativeInvocationProof> {
                if self.inner.calls.len() == 755 {
                    self.inner.cleanup_failure_run_dir = Some(self.missing.clone());
                }
                self.inner
                    .invoke(inputs, profile, admission, key, case, budget, attempt)
            }
        }
        let root = TestRoot::new();
        let (inputs, profile, issue_status, review, proof, state) = fake_r2_readiness_components();
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let mut driver = LastCleanupDriver {
            inner: FailingR2Driver {
                proof,
                fail_on_call: usize::MAX,
                wrong_proof_on_call: None,
                cleanup_failure_run_dir: None,
                reservation_calls: 0,
                calls: Vec::new(),
            },
            missing: root.path.join("missing-final-staging"),
        };
        let publication = super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "last-cleanup",
            issue_status,
            review,
            &mut resolver,
            &mut driver,
        )
        .unwrap();
        assert_eq!(publication.outcome(), Readiness::Blocked);
        let portable: serde_json::Value =
            serde_json::from_slice(&fs::read(root.path.join("last-cleanup/summary.json")).unwrap())
                .unwrap();
        assert_eq!(portable["completed_invocation_count"], 756);
        assert_eq!(portable["launched_invocation_count"], 756);
        assert_eq!(portable["first_failure"]["code"], "cleanup");
        assert_eq!(
            portable["first_failure"]["key"],
            portable["invocations"][755]["key"]
        );
        assert!(portable["invocations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["state"] == "launched"));
    }

    #[test]
    fn r2_code_identity_failure_preserves_partial_evidence_without_claiming_clean_post_child() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        struct ChangingResolver {
            state: super::NativeRecipeMeasuredCodeState,
            calls: usize,
            fail_at: usize,
            unavailable: bool,
        }
        impl super::NativeRecipeCodeIdentityResolver for ChangingResolver {
            fn measure(
                &mut self,
            ) -> crate::cell_current::Result<super::NativeRecipeMeasuredCodeState> {
                self.calls += 1;
                if self.calls == self.fail_at {
                    if self.unavailable {
                        return Err(crate::cell_current::Error::Approval(
                            "synthetic private detail must not be published".into(),
                        ));
                    }
                    let mut changed = self.state.clone();
                    changed.head = "c".repeat(40);
                    return Ok(changed);
                }
                Ok(self.state.clone())
            }
        }
        for unavailable in [false, true] {
            for (fail_at, driver_failure, launched, completed, checkpoint) in [
                (2, usize::MAX, 0, 0, "before_child"),
                (3, usize::MAX, 1, 0, "after_child"),
                (4, usize::MAX, 1, 1, "before_child"),
                (5, usize::MAX, 2, 1, "after_child"),
                (5, 2, 2, 1, "after_failed_child"),
            ] {
                let root = TestRoot::new();
                let (inputs, profile, issue_status, review, proof, state) =
                    fake_r2_readiness_components();
                let mut resolver = ChangingResolver {
                    state,
                    calls: 0,
                    fail_at,
                    unavailable,
                };
                let mut driver = FailingR2Driver {
                    proof,
                    fail_on_call: driver_failure,
                    wrong_proof_on_call: None,
                    cleanup_failure_run_dir: None,
                    reservation_calls: 0,
                    calls: Vec::new(),
                };
                let publication = super::publish_r2_native_readiness_at_with(
                    &inputs,
                    &profile,
                    &root.path,
                    "changed-code",
                    issue_status,
                    review,
                    &mut resolver,
                    &mut driver,
                )
                .unwrap();
                assert_eq!(publication.outcome(), Readiness::Blocked);
                assert_eq!(driver.calls.len(), launched);
                assert_eq!(
                    resolver.calls, fail_at,
                    "no remeasurement can erase a terminal failure"
                );
                let bytes = fs::read(root.path.join("changed-code/summary.json")).unwrap();
                assert!(!String::from_utf8_lossy(&bytes).contains("synthetic private detail"));
                let portable: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(portable["completed_invocation_count"], completed);
                assert_eq!(portable["launched_invocation_count"], launched);
                assert!(portable["native_recipe_evidence"].is_null());
                assert_eq!(portable["code_identity_failure"]["checkpoint"], checkpoint);
                assert_eq!(
                    portable["code_identity_failure"]["measured_clean_head_at_admission"],
                    "a".repeat(40)
                );
                assert_eq!(portable["first_failure"]["code"], "identity");
                assert_eq!(
                    portable["first_failure"]["key"],
                    portable["invocations"][completed]["key"]
                );
                assert!(portable["invocations"].as_array().unwrap()[..completed]
                    .iter()
                    .all(|row| row["state"] == "launched"));
                assert!(portable["invocations"].as_array().unwrap()[completed..]
                    .iter()
                    .all(|row| row["state"] == "unrun"));
            }
        }
    }

    #[test]
    fn r2_cancellation_before_spawn_reports_a_consumed_reservation_but_zero_launches() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        struct CancelledDriver;
        impl super::R2NativeReadinessDriver for CancelledDriver {
            fn reserve_output_prefix(&mut self, _: &str) -> crate::cell_current::Result<()> {
                Ok(())
            }
            fn invoke(
                &mut self,
                _: &InputManifest,
                _: &ReferenceProfile,
                _: &super::NativeAttemptAdmission,
                _: &crate::cell_current::InvocationKey,
                _: &Case,
                budget: &mut super::AttemptBudget,
                _attempt: &crate::cell_current::evidence::Attempt,
            ) -> crate::cell_current::Result<super::R2NativeInvocationProof> {
                budget.admit_launch()?;
                Err(crate::cell_current::Error::Process(
                    "cancelled before spawn".into(),
                ))
            }
        }
        let root = TestRoot::new();
        let (inputs, profile, issue_status, review, _, state) = fake_r2_readiness_components();
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let publication = super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "cancelled-before-spawn",
            issue_status,
            review,
            &mut resolver,
            &mut CancelledDriver,
        )
        .unwrap();
        assert_eq!(publication.outcome(), Readiness::Blocked);
        let portable: serde_json::Value = serde_json::from_slice(
            &fs::read(root.path.join("cancelled-before-spawn/summary.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(portable["reserved_invocation_count"], 1);
        assert_eq!(portable["launched_invocation_count"], 0);
        assert_eq!(portable["completed_invocation_count"], 0);
        assert!(portable["first_failure"].is_object());
        assert_eq!(portable["invocations"].as_array().unwrap().len(), 756);
    }

    #[test]
    fn r2_proof_key_mismatch_after_a_child_is_a_terminal_identity_blocker() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (inputs, profile, issue_status, review, proof, state) = fake_r2_readiness_components();
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let mut driver = FailingR2Driver {
            proof,
            fail_on_call: usize::MAX,
            wrong_proof_on_call: Some(2),
            cleanup_failure_run_dir: None,
            reservation_calls: 0,
            calls: Vec::new(),
        };

        let publication = super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "r2-proof-key-mismatch",
            issue_status,
            review,
            &mut resolver,
            &mut driver,
        )
        .expect("a mismatched post-child proof publishes a bounded identity BLOCKED record");

        assert_eq!(publication.outcome(), Readiness::Blocked);
        assert_eq!(driver.calls.len(), 2, "proof mismatch stops before a retry");
        let summary = fs::read(root.path.join("r2-proof-key-mismatch/summary.json"))
            .expect("the identity failure is durably summarized");
        let portable: serde_json::Value =
            serde_json::from_slice(&summary).expect("proof mismatch summary is portable JSON");
        assert_eq!(portable["completed_invocation_count"], 1);
        assert_eq!(portable["launched_invocation_count"], 2);
        assert_eq!(portable["first_failure"]["code"], "identity");
        assert_eq!(
            portable["first_failure"]["key"],
            portable["invocations"][1]["key"]
        );
        assert_eq!(portable["invocations"][0]["state"], "launched");
        assert_eq!(portable["invocations"][1]["state"], "unrun");
    }

    #[test]
    fn r2_full_fake_inventory_can_publish_ready_only_with_all_756_keyed_proofs() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let (inputs, profile, issue_status, review, proof, state) = fake_r2_readiness_components();
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let mut driver = FailingR2Driver {
            proof,
            fail_on_call: usize::MAX,
            wrong_proof_on_call: None,
            cleanup_failure_run_dir: None,
            reservation_calls: 0,
            calls: Vec::new(),
        };

        let publication = super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "r2-ready-fake",
            issue_status,
            review,
            &mut resolver,
            &mut driver,
        )
        .expect("only synthetic checked proofs are dispatched by this test");

        assert_eq!(publication.outcome(), Readiness::Ready);
        assert_eq!(driver.calls.len(), 756);
        assert_eq!(resolver.measurements, 1513);
        let summary = fs::read(root.path.join("r2-ready-fake/summary.json"))
            .expect("all fake invocation proofs are durably summarized");
        let portable: serde_json::Value =
            serde_json::from_slice(&summary).expect("READY summary is portable JSON");
        assert_eq!(portable["completed_invocation_count"], 756);
        assert_eq!(portable["launched_invocation_count"], 756);
        assert!(portable["first_failure"].is_null());
        assert!(portable["invocations"]
            .as_array()
            .expect("R2 inventory is an array")
            .iter()
            .all(|record| {
                record["state"] == "launched" && record["proof"]["invocation_key"] == record["key"]
            }));
        let public_record = publication.render_portable();
        assert!(public_record.contains("outcome=ready\n"));
        assert!(!public_record.contains("blocker="));
    }

    #[test]
    fn diagnostic_retention_preserves_failed_native_output_and_stops_dispatch() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        struct DiagnosticDriver {
            proof: super::R2NativeInvocationProof,
            calls: usize,
            failure_stdout: Vec<u8>,
        }
        impl super::R2NativeReadinessDriver for DiagnosticDriver {
            fn reserve_output_prefix(&mut self, _: &str) -> crate::cell_current::Result<()> {
                Ok(())
            }
            fn invoke(
                &mut self,
                inputs: &InputManifest,
                profile: &ReferenceProfile,
                _: &super::NativeAttemptAdmission,
                key: &crate::cell_current::InvocationKey,
                _: &Case,
                budget: &mut super::AttemptBudget,
                attempt: &crate::cell_current::evidence::Attempt,
            ) -> crate::cell_current::Result<super::R2NativeInvocationProof> {
                budget.admit_launch()?;
                budget.record_child_spawn(); // synthetic checked process result, no native execution
                self.calls += 1;
                let stdout = if self.calls == 3 {
                    self.failure_stdout.clone()
                } else {
                    amended_native_diagnostic()
                };
                let stderr = b"private fake stderr /Users/synthetic/never-publish \xff";
                let streams =
                    super::retain_r2_diagnostic_streams(attempt, key, &stdout, stderr, budget)?;
                let settings = super::validate_retained_r2_diagnostics(
                    inputs, profile, key, &stdout, stderr, &streams, attempt, budget,
                )?;
                assert_eq!(settings.diagnostic_stdout_sha256(), &streams.stdout.sha256);
                assert_eq!(settings.diagnostic_stderr_sha256(), &streams.stderr.sha256);
                let mut proof = self.proof.clone();
                proof.retarget_for_fake_driver(key.clone());
                Ok(proof)
            }
        }
        let (inputs, profile, issue, review, proof, state) =
            fake_r2_readiness_components_for_inputs(true);
        let malformed = b"private fake stdout /Users/synthetic/never-publish\t\xff\n".to_vec();
        let wrong_scale = String::from_utf8(amended_native_diagnostic())
            .unwrap()
            .replace(
                "POWERSCOPE_NATIVE_SCALE\n1E-06\n",
                "POWERSCOPE_NATIVE_SCALE\n2e-06\n",
            )
            .into_bytes();
        for (stdout, stage, reason) in [
            (malformed, "parse_output", "fixed ASCII grammar"),
            (
                wrong_scale,
                "bind_effective_settings",
                "required effective scale=1e-6",
            ),
        ] {
            let root = TestRoot::new();
            let mut driver = DiagnosticDriver {
                proof: proof.clone(),
                calls: 0,
                failure_stdout: stdout.clone(),
            };
            let mut resolver = FixedR2CodeResolver {
                state: state.clone(),
                measurements: 0,
            };
            let publication = super::publish_r2_native_readiness_at_with(
                &inputs,
                &profile,
                &root.path,
                "diagnostic-retention",
                issue.clone(),
                review.clone(),
                &mut resolver,
                &mut driver,
            )
            .unwrap();
            assert_eq!(publication.outcome(), Readiness::Blocked);
            assert_eq!(driver.calls, 3);
            let base = root.path.join("diagnostic-retention");
            let summary: serde_json::Value =
                serde_json::from_slice(&fs::read(base.join("summary.json")).unwrap()).unwrap();
            assert_eq!(summary["completed_invocation_count"], 2);
            assert_eq!(summary["launched_invocation_count"], 3);
            assert_eq!(summary["first_failure"]["code"], "diagnostic");
            let keys = crate::cell_current::events::invocation_inventory(
                crate::cell_current::InvocationPhase::Readiness,
            )
            .unwrap();
            let failed = super::r2_invocation_artifact_path(&keys.keys()[2]).unwrap();
            let failure_bytes =
                fs::read(base.join(failed.with_extension("diagnostic-failure.json"))).unwrap();
            let failure: serde_json::Value = serde_json::from_slice(&failure_bytes).unwrap();
            assert_eq!(failure["stage"], stage);
            assert!(failure["reason"].as_str().unwrap().contains(reason));
            assert!(!String::from_utf8(failure_bytes)
                .unwrap()
                .contains("/Users/"));
            assert_eq!(failure["invocation_key"], summary["first_failure"]["key"]);
            assert_eq!(
                failure["input_manifest_sha256"],
                inputs.original_bytes_sha256().as_str()
            );
            assert_eq!(failure["profile_sha256"], profile.profile_sha256().as_str());
            assert_eq!(
                fs::read(base.join(failed.with_extension("stdout.txt"))).unwrap(),
                stdout
            );
            for stream in ["stdout", "stderr"] {
                let entry = &failure["streams"][stream];
                let bytes = fs::read(base.join(entry["artifact_path"].as_str().unwrap())).unwrap();
                assert_eq!(
                    entry["sha256"],
                    format!("{:x}", DigestSha256::digest(&bytes))
                );
                assert_eq!(entry["byte_len"], bytes.len());
            }
            assert!(!base.join(&failed).exists()); // failed evidence is not a validated invocation proof
            assert!(base
                .join(super::r2_invocation_artifact_path(&keys.keys()[0]).unwrap())
                .exists());
            assert_eq!(
                summary["storage_reserved_byte_upper_bound"],
                8 * 1024 * 1024 + 256 + 3 * 21 * 1024 * 1024 + 64 * 1024 * 1024
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn process_completion_retains_failure_facts_without_making_a_proof() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        use std::os::unix::process::ExitStatusExt;
        use std::process::ExitStatus;
        let (inputs, profile, _, _, _, _) = fake_r2_readiness_components_for_inputs(true);
        let keys = crate::cell_current::events::invocation_inventory(
            crate::cell_current::InvocationPhase::Readiness,
        )
        .unwrap();
        let key = &keys.keys()[0];
        for (name, status, timeout, interrupted, killed, cleanup_error, reason) in [
            ("success", Some(0), false, false, false, None, None),
            (
                "nonzero",
                Some(7 << 8),
                false,
                false,
                false,
                None,
                Some("exited unsuccessfully"),
            ),
            (
                "signal",
                Some(15),
                false,
                false,
                false,
                None,
                Some("exited unsuccessfully"),
            ),
            (
                "timeout",
                Some(15),
                true,
                false,
                false,
                None,
                Some("exceeded its timeout"),
            ),
            (
                "peer",
                Some(15),
                false,
                true,
                false,
                None,
                Some("was interrupted"),
            ),
            (
                "kill",
                Some(9),
                false,
                false,
                true,
                None,
                Some("required SIGKILL"),
            ),
            (
                "unstarted",
                None,
                false,
                false,
                false,
                None,
                Some("did not start"),
            ),
            (
                "late-success",
                Some(0),
                true,
                false,
                false,
                None,
                Some("exceeded its timeout"),
            ),
            (
                "incomplete-stderr",
                Some(0),
                false,
                false,
                false,
                Some("native stderr pipe remained open after process-group cleanup"),
                Some("stderr pipe remained open"),
            ),
        ] {
            let root = TestRoot::new();
            let attempt = crate::cell_current::evidence::new_attempt(&root.path, name).unwrap();
            let mut budget =
                super::AttemptBudget::try_new(inputs.phase_limits().readiness()).unwrap();
            budget.enable_readiness_storage().unwrap();
            budget.reserve_readiness_invocation().unwrap();
            if timeout || interrupted || killed || cleanup_error.is_some() {
                // Match run_checked's state after a real incomplete child.
                budget.poison_after_terminal_failure();
                assert!(budget.reserve_artifact(1).is_err());
            }
            let reserved_before = budget.reserved_artifact_bytes();
            let process = crate::cell_current::process::ProcessResult::synthetic_completion(
                status.map(ExitStatus::from_raw),
                timeout,
                interrupted,
                killed,
                cleanup_error,
            );
            let streams = super::retain_r2_diagnostic_streams(
                &attempt,
                key,
                process.stdout(),
                process.stderr(),
                &mut budget,
            )
            .unwrap();
            let deck = super::sha256(b"synthetic deck", "test").unwrap();
            let result = super::retain_r2_process_completion(
                &inputs,
                &profile,
                key,
                &deck,
                &process,
                &streams,
                &attempt,
                &mut budget,
            );
            let path = root.path.join(name).join(
                super::r2_invocation_artifact_path(key)
                    .unwrap()
                    .with_extension("process-failure.json"),
            );
            if let Some(reason) = reason {
                assert!(result.unwrap().unwrap().to_string().contains(reason));
                let bytes = fs::read(&path).unwrap();
                let record: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(record["format"], "powerscope-native-process-failure-v1");
                assert_eq!(record["started"], status.is_some());
                assert_eq!(
                    record["exit_code"],
                    serde_json::json!(process.exit_status().and_then(|s| s.code()))
                );
                assert_eq!(
                    record["signal"],
                    serde_json::json!(process.exit_status().and_then(|s| s.signal()))
                );
                assert_eq!(record["timed_out"], timeout);
                assert_eq!(record["interrupted"], interrupted);
                assert_eq!(record["required_sigkill"], killed);
                assert_eq!(
                    record["stream_cleanup_error"],
                    serde_json::json!(cleanup_error)
                );
                assert_eq!(record["elapsed_s"], 0.123);
                assert_eq!(budget.reserved_artifact_bytes(), reserved_before);
                if timeout || interrupted || killed || cleanup_error.is_some() {
                    assert!(budget.is_poisoned());
                    assert!(budget.admit_launch().is_err());
                    assert!(budget.reserve_artifact(1).is_err());
                }
                let bindings = attempt.calibration_artifact_bindings().unwrap();
                let relative = super::r2_invocation_artifact_path(key)
                    .unwrap()
                    .with_extension("process-failure.json");
                assert_eq!(
                    bindings[relative.to_str().unwrap()],
                    super::sha256(&bytes, "retained completion").unwrap()
                );
                assert!(record["raw_sha256"].is_null());
                assert_eq!(record["deck_sha256"], deck.as_str());
                assert_eq!(
                    record["streams"]["stdout"]["sha256"],
                    streams.stdout.sha256.as_str()
                );
                assert_eq!(
                    record["streams"]["stderr"]["sha256"],
                    streams.stderr.sha256.as_str()
                );
                assert!(super::retain_r2_process_completion(
                    &inputs,
                    &profile,
                    key,
                    &deck,
                    &process,
                    &streams,
                    &attempt,
                    &mut budget
                )
                .is_err());
                assert_eq!(fs::read(path).unwrap(), bytes);
            } else {
                assert!(result.unwrap().is_none());
                assert!(!path.exists());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_a_retained_pilot_timeout_is_recorded_for_continuation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        use std::os::unix::process::ExitStatusExt;
        use std::process::ExitStatus;
        let (inputs, profile, _, _, _, _) = fake_r2_readiness_components_for_inputs(true);
        let keys = crate::cell_current::events::invocation_inventory(
            crate::cell_current::InvocationPhase::Readiness,
        )
        .unwrap();
        let key = &keys.keys()[0];
        let deck = super::sha256(b"synthetic deck", "test").unwrap();
        let record_path = super::r2_invocation_artifact_path(key)
            .unwrap()
            .with_extension("process-failure.json");
        // (name, pilot pooled call, interrupted, record path blocked) -> recorded
        for (name, pilot, interrupted, blocked, recorded) in [
            ("pilot-timeout", true, false, false, true),
            ("record-refused", true, false, true, false),
            ("not-pilot", false, false, false, false),
            ("interrupted", true, true, false, false),
        ] {
            let root = TestRoot::new();
            let attempt = crate::cell_current::evidence::new_attempt(&root.path, name).unwrap();
            if blocked {
                // The create-new record publication meets an existing directory.
                fs::create_dir_all(root.path.join(name).join(&record_path)).unwrap();
            }
            let run_dir = root.path.join("run");
            fs::create_dir(&run_dir).unwrap();
            let index = super::stage_native_sources(&inputs, &run_dir).unwrap();
            let mut budget =
                super::AttemptBudget::try_new(inputs.phase_limits().readiness()).unwrap();
            budget.enable_readiness_storage().unwrap();
            budget.reserve_readiness_invocation().unwrap();
            if !pilot || interrupted {
                // Match run_checked's state after a real incomplete child.
                budget.poison_after_terminal_failure();
            }
            let process = crate::cell_current::process::ProcessResult::synthetic_completion(
                Some(ExitStatus::from_raw(libc::SIGTERM)),
                true,
                interrupted,
                false,
                None,
            );
            let mut evidence = None;
            let result = super::retain_r2_child_completion(
                &inputs,
                &profile,
                key,
                &deck,
                &process,
                &run_dir,
                &index,
                pilot,
                &attempt,
                &mut budget,
                &mut evidence,
            );
            let error = result
                .err()
                .expect("a failed child never returns its streams");
            assert_eq!(evidence.is_some(), recorded, "{name}");
            assert_eq!(!run_dir.join("sources").exists(), recorded, "{name}");
            let bindings = attempt.calibration_artifact_bindings().unwrap();
            let bound = bindings.contains_key(record_path.to_str().unwrap());
            if recorded {
                assert!(error.to_string().contains("exceeded its timeout"));
                let evidence = evidence.unwrap();
                assert_eq!(evidence["kind"], "child_timeout");
                assert_eq!(evidence["deck_sha256"], deck.as_str());
                assert!(bound);
                assert!(!budget.is_poisoned());
                // Staging was released, so the attempt can reserve another call.
                budget.reserve_readiness_invocation().unwrap();
            } else if blocked {
                // Streams were retained; only the record publication failed.
                assert!(!error.to_string().contains("exceeded its timeout"));
                let stdout = super::r2_invocation_artifact_path(key)
                    .unwrap()
                    .with_extension("stdout.txt");
                assert!(bindings.contains_key(stdout.to_str().unwrap()), "{error}");
                assert!(!bound);
            } else {
                assert!(bound && budget.is_poisoned());
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_a_recognized_pilot_solver_abort_is_recorded_for_continuation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        use std::os::unix::process::ExitStatusExt;
        use std::process::ExitStatus;
        let (inputs, profile, _, _, _, _) = fake_r2_readiness_components_for_inputs(true);
        let keys = crate::cell_current::events::invocation_inventory(
            crate::cell_current::InvocationPhase::Readiness,
        )
        .unwrap();
        let key = &keys.keys()[0];
        let deck = super::sha256(b"synthetic deck", "test").unwrap();
        let record_path = super::r2_invocation_artifact_path(key)
            .unwrap()
            .with_extension("process-failure.json");
        let abort = crate::cell_current::process::R2_2_TIMESTEP_ABORT_STDERR;
        let raw_error = [
            abort,
            b"trace.raw: Too many open files in system\n".as_slice(),
        ]
        .concat();
        // (name, pilot pooled call, stderr, record path blocked) -> recorded
        for (name, pilot, stderr, blocked, recorded) in [
            ("pilot-abort", true, abort, false, true),
            ("record-refused", true, abort, true, false),
            ("not-pilot", false, abort, false, false),
            ("raw-write-error", true, raw_error.as_slice(), false, false),
            (
                "other-error",
                true,
                b"Error: unknown subckt\n".as_slice(),
                false,
                false,
            ),
        ] {
            let root = TestRoot::new();
            let attempt = crate::cell_current::evidence::new_attempt(&root.path, name).unwrap();
            if blocked {
                fs::create_dir_all(root.path.join(name).join(&record_path)).unwrap();
            }
            let run_dir = root.path.join("run");
            fs::create_dir(&run_dir).unwrap();
            let index = super::stage_native_sources(&inputs, &run_dir).unwrap();
            let mut budget =
                super::AttemptBudget::try_new(inputs.phase_limits().readiness()).unwrap();
            budget.enable_readiness_storage().unwrap();
            budget.reserve_readiness_invocation().unwrap();
            // An unsuccessful exit does not poison the budget in run_checked.
            let process = crate::cell_current::process::ProcessResult::synthetic_completion(
                Some(ExitStatus::from_raw(1 << 8)),
                false,
                false,
                false,
                None,
            )
            .with_stderr(stderr);
            let mut evidence = None;
            let error = super::retain_r2_child_completion(
                &inputs,
                &profile,
                key,
                &deck,
                &process,
                &run_dir,
                &index,
                pilot,
                &attempt,
                &mut budget,
                &mut evidence,
            )
            .err()
            .expect("a failed child never returns its streams");
            assert!(
                error.to_string().contains("exited unsuccessfully") || blocked,
                "{name}"
            );
            assert_eq!(evidence.is_some(), recorded, "{name}");
            assert_eq!(!run_dir.join("sources").exists(), recorded, "{name}");
            let bound = attempt
                .calibration_artifact_bindings()
                .unwrap()
                .contains_key(record_path.to_str().unwrap());
            assert_eq!(bound, !blocked, "{name}");
            if recorded {
                let evidence = evidence.unwrap();
                assert_eq!(evidence["kind"], "solver_abort");
                assert_eq!(evidence["exit_code"], 1);
                assert!(!budget.is_poisoned());
                budget.reserve_readiness_invocation().unwrap();
            }
        }
    }

    #[test]
    fn diagnostic_retention_refuses_oversize_and_existing_stream_paths() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, _, _, _, _, _) = fake_r2_readiness_components_for_inputs(true);
        let keys = crate::cell_current::events::invocation_inventory(
            crate::cell_current::InvocationPhase::Readiness,
        )
        .unwrap();
        let key = &keys.keys()[0];
        let root = TestRoot::new();
        let attempt =
            crate::cell_current::evidence::new_attempt(&root.path, "retention-bounds").unwrap();
        let budget = || {
            let mut value =
                super::AttemptBudget::try_new(inputs.phase_limits().readiness()).unwrap();
            value.enable_readiness_storage().unwrap();
            value.reserve_readiness_invocation().unwrap();
            value
        };
        let oversized = vec![0; crate::cell_current::evidence::MAX_CASE_ARTIFACT_BYTES + 1];
        assert!(super::retain_r2_diagnostic_streams(
            &attempt,
            key,
            b"first",
            &oversized,
            &mut budget()
        )
        .is_err());
        let base = super::r2_invocation_artifact_path(key).unwrap();
        assert!(!root
            .path
            .join("retention-bounds")
            .join(base.with_extension("stdout.txt"))
            .exists());
        let stdout = vec![b'x'; crate::cell_current::evidence::MAX_CASE_ARTIFACT_BYTES];
        let mut original_budget = budget();
        let reserved = original_budget.reserved_artifact_bytes();
        let streams =
            super::retain_r2_diagnostic_streams(&attempt, key, &stdout, b"", &mut original_budget)
                .unwrap();
        assert_eq!(original_budget.reserved_artifact_bytes(), reserved);
        assert!(super::retain_r2_diagnostic_streams(
            &attempt,
            key,
            b"replacement",
            b"",
            &mut budget()
        )
        .is_err());
        assert_eq!(
            fs::read(
                root.path
                    .join("retention-bounds")
                    .join(streams.stdout.artifact_path)
            )
            .unwrap(),
            stdout
        );
    }

    #[test]
    #[cfg(unix)]
    fn diagnostic_retention_rejects_symlinked_stream_destination() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, _, _, _, _, _) = fake_r2_readiness_components_for_inputs(true);
        let root = TestRoot::new();
        let attempt =
            crate::cell_current::evidence::new_attempt(&root.path, "retention-symlink").unwrap();
        let keys = crate::cell_current::events::invocation_inventory(
            crate::cell_current::InvocationPhase::Readiness,
        )
        .unwrap();
        let key = &keys.keys()[0];
        let destination = root.path.join("retention-symlink").join(
            super::r2_invocation_artifact_path(key)
                .unwrap()
                .with_extension("stdout.txt"),
        );
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        let outside = root.path.join("outside");
        fs::write(&outside, b"preserve outside").unwrap();
        std::os::unix::fs::symlink(&outside, &destination).unwrap();
        let mut budget = super::AttemptBudget::try_new(inputs.phase_limits().readiness()).unwrap();
        budget.enable_readiness_storage().unwrap();
        budget.reserve_readiness_invocation().unwrap();
        assert!(super::retain_r2_diagnostic_streams(
            &attempt,
            key,
            b"new stream",
            b"",
            &mut budget
        )
        .is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"preserve outside");
        assert!(fs::symlink_metadata(destination)
            .unwrap()
            .file_type()
            .is_symlink());
    }

    #[test]
    fn diagnostic_retention_reports_expected_option_line_without_echoing_rejected_text() {
        let stdout = String::from_utf8(valid_native_diagnostic())
            .unwrap()
            .replace("Temperatures:", "/Users/synthetic/private-untrusted-value");
        let error = parse_native_diagnostic(stdout.as_bytes(), b"")
            .unwrap_err()
            .to_string();
        assert!(error.contains("option line 5"));
        assert!(error.contains("Temperatures:"));
        assert!(!error.contains("/Users/"));
    }

    #[test]
    fn amended_readiness_routes_exact_inputs_and_preserves_partial_evidence() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        for fail_on_call in [3, usize::MAX] {
            let root = TestRoot::new();
            let (inputs, profile, issue, review, proof, state) =
                fake_r2_readiness_components_for_inputs(true);
            let mut resolver = FixedR2CodeResolver {
                state,
                measurements: 0,
            };
            let mut driver = FailingR2Driver {
                proof,
                fail_on_call,
                wrong_proof_on_call: None,
                cleanup_failure_run_dir: None,
                reservation_calls: 0,
                calls: Vec::new(),
            };
            let result = super::publish_r2_native_readiness_at_with(
                &inputs,
                &profile,
                &root.path,
                "amended-fake",
                issue,
                review,
                &mut resolver,
                &mut driver,
            )
            .unwrap();
            let report: serde_json::Value = serde_json::from_slice(
                &fs::read(root.path.join("amended-fake/summary.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(
                report["native_recipe_evidence"]["executable_path"],
                "/opt/homebrew/Cellar/ngspice/47/bin/ngspice"
            );
            assert_eq!(
                report["native_recipe_evidence"]["input_manifest_sha256"],
                inputs.original_bytes_sha256().as_str()
            );
            assert_eq!(
                report["native_recipe_evidence"]["implementation_review"]["format_version"],
                2
            );
            let calls = if fail_on_call == 3 { 3 } else { 756 };
            let completed = if fail_on_call == 3 { 2 } else { 756 };
            let retained = 8 * 1024 * 1024
                + 256
                + calls * 21 * 1024 * 1024
                + if fail_on_call == 3 {
                    64 * 1024 * 1024
                } else {
                    0
                };
            assert_eq!(report["storage_reserved_byte_upper_bound"], retained);
            assert_eq!(report["completed_invocation_count"], completed);
            assert_eq!(driver.calls.len(), calls);
            assert_eq!(
                result.outcome(),
                if fail_on_call == 3 {
                    Readiness::Blocked
                } else {
                    Readiness::Ready
                }
            );
        }
    }

    #[test]
    fn amended_readiness_rejects_legacy_or_mismatched_review_before_reservation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, profile, issue, review, proof, state) =
            fake_r2_readiness_components_for_inputs(true);
        for legacy in [true, false] {
            let root = TestRoot::new();
            let mut value = serde_json::to_value(&review).unwrap();
            if legacy {
                value.as_object_mut().unwrap().remove("format_version");
                value.as_object_mut().unwrap().remove("run_identity");
                value["reviewer"] = serde_json::json!("gpt_5_6_sol");
            } else {
                value["run_identity"]["profile_sha256"] = serde_json::json!("e".repeat(64));
            }
            let wrong = crate::cell_current::types::NativeRecipeImplementationReview::parse(
                &serde_json::to_vec(&value).unwrap(),
            )
            .unwrap();
            let mut resolver = FixedR2CodeResolver {
                state: state.clone(),
                measurements: 0,
            };
            let mut driver = FailingR2Driver {
                proof: proof.clone(),
                fail_on_call: 1,
                wrong_proof_on_call: None,
                cleanup_failure_run_dir: None,
                reservation_calls: 0,
                calls: Vec::new(),
            };
            assert!(super::publish_r2_native_readiness_at_with(
                &inputs,
                &profile,
                &root.path,
                "amended-refusal",
                issue.clone(),
                wrong,
                &mut resolver,
                &mut driver
            )
            .is_err());
            assert_eq!(driver.reservation_calls, 0);
            assert!(driver.calls.is_empty());
            assert!(!root.path.join("amended-refusal").exists());
        }
    }

    #[test]
    fn approved_settling_profile_requires_its_exact_version_two_identity() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, _, _, review, _, _) = fake_r2_readiness_components_for_inputs(true);
        let profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
            ),
            &inputs,
        )
        .unwrap();

        assert!(
            crate::cell_current::process::verify_r2_review_inputs(&inputs, &profile, &review)
                .is_err()
        );
        let mut value = serde_json::to_value(&review).unwrap();
        value["run_identity"]["profile_sha256"] =
            serde_json::json!(profile.profile_sha256().as_str());
        let exact_review = crate::cell_current::types::NativeRecipeImplementationReview::parse(
            &serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
        crate::cell_current::process::verify_r2_review_inputs(&inputs, &profile, &exact_review)
            .unwrap();

        let mut changed_bytes = include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
        )
        .to_vec();
        changed_bytes.push(b' ');
        let changed_profile = crate::cell_current::parse_profile(&changed_bytes, &inputs).unwrap();
        value["run_identity"]["profile_sha256"] =
            serde_json::json!(changed_profile.profile_sha256().as_str());
        let changed_review = crate::cell_current::types::NativeRecipeImplementationReview::parse(
            &serde_json::to_vec(&value).unwrap(),
        )
        .unwrap();
        assert!(crate::cell_current::process::verify_r2_review_inputs(
            &inputs,
            &changed_profile,
            &changed_review
        )
        .is_err());
    }

    #[test]
    fn r2_existing_evidence_label_stops_before_any_output_prefix_or_child_reservation() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let root = TestRoot::new();
        let _existing =
            crate::cell_current::evidence::new_attempt_creating_root(&root.path, "already-used")
                .expect("create a prior descriptor-anchored label");
        let (inputs, profile, issue_status, review, proof, state) = fake_r2_readiness_components();
        let mut resolver = FixedR2CodeResolver {
            state,
            measurements: 0,
        };
        let mut driver = FailingR2Driver {
            proof,
            fail_on_call: usize::MAX,
            wrong_proof_on_call: None,
            cleanup_failure_run_dir: None,
            reservation_calls: 0,
            calls: Vec::new(),
        };

        assert!(super::publish_r2_native_readiness_at_with(
            &inputs,
            &profile,
            &root.path,
            "already-used",
            issue_status,
            review,
            &mut resolver,
            &mut driver,
        )
        .is_err());
        assert_eq!(driver.reservation_calls, 0);
        assert!(driver.calls.is_empty());
    }

    #[test]
    fn r2_repository_status_parser_accepts_both_rename_positions_and_rejects_unreviewed_paths() {
        let (tracked, untracked) = super::parse_porcelain_worktree_status(
            b" M src/lib.rs\0?? graphify-out/memory/query.md\0 R renamed.rs\0original.rs\0R  new-name.rs\0old-name.rs\0",
        )
        .expect("both porcelain-v1 rename positions are tracked changes, not malformed records");
        assert!(tracked);
        assert_eq!(untracked, vec!["graphify-out/memory/query.md"]);
        assert!(super::parse_porcelain_worktree_status(b"?? src/unsafe.rs\0").is_err());
    }

    #[test]
    fn r2_clean_identity_rehashes_each_exact_regular_graphify_file() {
        let root = TestRoot::new();
        let graphify_file = root.path.join("graphify-out/memory/query.md");
        fs::create_dir_all(
            graphify_file
                .parent()
                .expect("Graphify test file has a parent directory"),
        )
        .expect("create exact Graphify test parent");
        fs::write(&graphify_file, b"first reviewed bytes")
            .expect("write first exact Graphify test file");
        let paths = vec!["graphify-out/memory/query.md".to_owned()];
        let first = super::measure_reviewed_non_build_untracked_files(&root.path, &paths)
            .expect("one regular exact Graphify file is measured");
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].relative_path(), paths[0]);

        fs::write(&graphify_file, b"changed reviewed bytes")
            .expect("mutate exact Graphify test file");
        let changed = super::measure_reviewed_non_build_untracked_files(&root.path, &paths)
            .expect("changed exact Graphify file is remeasured");
        assert_ne!(first[0].sha256(), changed[0].sha256());
        assert!(super::measure_reviewed_non_build_untracked_files(
            &root.path,
            &["graphify-out/memory".to_owned()],
        )
        .is_err());

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link = root.path.join("graphify-out/memory/link.md");
            symlink(&graphify_file, &link).expect("create Graphify symlink test entry");
            assert!(super::measure_reviewed_non_build_untracked_files(
                &root.path,
                &["graphify-out/memory/link.md".to_owned()],
            )
            .is_err());
        }
    }

    #[test]
    fn r2_checked_driver_reserves_one_private_absent_prefix_without_a_native_child() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = PathBuf::from(format!(
            "scratch/cell-current-native-runs-test-{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        let mut driver = super::CheckedR2NativeReadinessDriver::new(path.clone());
        super::R2NativeReadinessDriver::reserve_output_prefix(&mut driver, "fake-only")
            .expect("a fresh portable prefix is reserved exclusively");
        assert!(path.join("fake-only").is_dir());
        assert!(
            super::R2NativeReadinessDriver::reserve_output_prefix(&mut driver, "fake-only")
                .is_err()
        );

        let mut second = super::CheckedR2NativeReadinessDriver::new(path.clone());
        assert!(
            super::R2NativeReadinessDriver::reserve_output_prefix(&mut second, "fake-only")
                .is_err()
        );
        let mut unsafe_label = super::CheckedR2NativeReadinessDriver::new(path.clone());
        assert!(super::R2NativeReadinessDriver::reserve_output_prefix(
            &mut unsafe_label,
            "../escape"
        )
        .is_err());
        fs::remove_dir_all(&path).expect("remove the fake-only output prefix root");
    }

    #[test]
    fn r2_governing_spec_and_approval_bytes_are_measured_before_production_dispatch() {
        let review = crate::cell_current::types::NativeRecipeImplementationReview::parse(
            br#"{
                "implementation_commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "independent_code_review_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "reviewer":"gpt_5_6_sol",
                "verdict":"approved",
                "native_recipe_spec_sha256":"78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a",
                "native_recipe_approval_sha256":"46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd",
                "reviewed_non_build_untracked_allowlist":[]
            }"#,
        )
        .expect("synthetic review record has the frozen governing identities");
        let missing = TestRoot::new();
        assert!(super::verify_r2_governing_record_identities(&missing.path, &review).is_err());
        super::verify_r2_governing_record_identities(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &review,
        )
        .expect("the exact checked-in R2 governing records bind the production route");
    }

    #[test]
    fn r2_native_diagnostic_rejects_missing_duplicate_unknown_reordered_and_extra_fields() {
        let valid = valid_native_diagnostic();
        let mut missing = valid.clone();
        let missing_marker = b"POWERSCOPE_NATIVE_SCALE\n";
        let missing_index = missing
            .windows(missing_marker.len())
            .position(|window| window == missing_marker)
            .expect("fixture has the scale marker");
        missing.drain(missing_index..missing_index + missing_marker.len());

        let mut duplicate = valid.clone();
        let duplicate_marker = b"POWERSCOPE_NATIVE_COMPATIBILITY\n";
        let duplicate_index = duplicate
            .windows(duplicate_marker.len())
            .position(|window| window == duplicate_marker)
            .expect("fixture has the compatibility marker");
        duplicate.splice(
            duplicate_index..duplicate_index,
            duplicate_marker.iter().copied(),
        );

        let mut unknown = valid.clone();
        let end_marker = b"POWERSCOPE_NATIVE_DIAGNOSTIC_END\n";
        let end_index = unknown
            .windows(end_marker.len())
            .position(|window| window == end_marker)
            .expect("fixture has the end marker");
        unknown.splice(
            end_index..end_index,
            b"POWERSCOPE_NATIVE_UNKNOWN\n".iter().copied(),
        );

        let mut reordered = valid.clone();
        replace_once(
            &mut reordered,
            b"POWERSCOPE_NATIVE_N_SHOW",
            b"POWERSCOPE_NATIVE_X_SHOW",
        );
        replace_once(
            &mut reordered,
            b"POWERSCOPE_NATIVE_P_SHOW",
            b"POWERSCOPE_NATIVE_N_SHOW",
        );
        replace_once(
            &mut reordered,
            b"POWERSCOPE_NATIVE_X_SHOW",
            b"POWERSCOPE_NATIVE_P_SHOW",
        );

        let mut extra = valid.clone();
        let field = b"                  nf 1\n";
        let field_index = extra
            .windows(field.len())
            .position(|window| window == field)
            .expect("fixture has the N diagnostic nf field");
        extra.splice(
            field_index + field.len()..field_index + field.len(),
            b"extra 1\n".iter().copied(),
        );

        let mut nonfinite = valid.clone();
        replace_once(&mut nonfinite, b"1e-06", b"1e999");

        for malformed in [missing, duplicate, unknown, reordered, extra, nonfinite] {
            assert!(
                parse_native_diagnostic(&malformed, b"").is_err(),
                "the fixed native grammar must fail closed"
            );
        }

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
                .expect("R2 input fixture exists"),
        )
        .expect("R2 input fixture parses");
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
                .expect("R2 profile fixture exists"),
            &inputs,
        )
        .expect("R2 profile binds its manifest");
        let mut wrong_sentinel = valid;
        replace_once(&mut wrong_sentinel, b"0.028598", b"0.000000");
        let parsed = parse_native_diagnostic(&wrong_sentinel, b"")
            .expect("a syntactically valid altered sentinel still parses for typed binding");
        assert!(parsed.verify_r2_binding(&inputs, &profile, 0).is_err());
    }

    #[test]
    fn replay_integration_override_requires_runtime_method_and_order() {
        use crate::cell_current::process::replay_integration_override as setting;
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-recovery-charge4-provisional.json"
        ), &inputs).unwrap();
        let original = String::from_utf8(amended_native_diagnostic())
            .unwrap()
            .replace(
                "chgtol      (charge)  = 1e-14",
                "chgtol      (charge)  = 4e-22",
            )
            .replace(
                "reltol      (current) = 1e-05",
                "reltol      (current) = 1e-06",
            )
            .replace(
                "itl4 (transient iterations) = 10\n",
                "itl4 (transient iterations) = 1000000\n",
            )
            .replace("trtol = 7.000000", "trtol = 1.000000");
        for order in [1, 2] {
            let _reset = setting::enable(order);
            let text = original
                .replace(
                    "Integration Method = GEAR",
                    "Integration Method = TRAPEZOIDAL",
                )
                .replace("MaxOrder = 2", &format!("MaxOrder = {order}"));
            let valid = parse_amended_diagnostic(text.as_bytes()).unwrap();
            assert!(valid
                .option()
                .verify_bound_options(&inputs, &profile, 0)
                .is_ok());
            for bad in [
                text.replace(
                    "Integration Method = TRAPEZOIDAL",
                    "Integration Method = GEAR",
                ),
                text.replace(&format!("MaxOrder = {order}"), "MaxOrder = 3"),
            ] {
                assert!(parse_amended_diagnostic(bad.as_bytes())
                    .unwrap()
                    .option()
                    .verify_bound_options(&inputs, &profile, 0)
                    .is_err());
            }
        }
        assert_eq!(setting::get(), None);
        assert!(parse_amended_diagnostic(original.as_bytes())
            .unwrap()
            .option()
            .verify_bound_options(&inputs, &profile, 0)
            .is_ok());
    }

    #[test]
    fn cell_policy_runtime_requires_correct_cell_charge_and_both_solver_reports() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        for filename in [
            "reference-profile-r2-calibration-fine-grid-cell-policy-provisional.json",
            "reference-profile-r2-calibration-fine-grid-nand-charge4e18-provisional.json",
            "reference-profile-r2-calibration-fine-grid-nand-charge4e20-provisional.json",
            "reference-profile-r2-calibration-fine-grid-mux-charge8-provisional.json",
            "reference-profile-r2-calibration-fine-grid-mux-timing-provisional.json",
            "reference-profile-r2-calibration-fine-grid-clkbuf-klu-fast-provisional.json",
            "reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json",
            "reference-profile-r2-calibration-fine-grid-edf-charge4-fast-provisional.json",
        ] {
            let edf_charge4 = filename.contains("edf-charge4");
            let profile = crate::cell_current::parse_profile(
                &fs::read(root.join("fixtures/cell-current").join(filename)).unwrap(),
                &inputs,
            )
            .unwrap();
            for cell in crate::cell_current::Cell::ALL {
                let event = inputs
                    .events()
                    .iter()
                    .find(|event| event.cell() == cell)
                    .unwrap()
                    .id();
                for level in 0..3 {
                    let charge = if cell == crate::cell_current::Cell::Edfxtp1 {
                        if edf_charge4 {
                            4e-22
                        } else {
                            2e-22
                        }
                    } else if cell == crate::cell_current::Cell::Nand2_1
                        && filename.contains("nand-charge4e18")
                    {
                        4e-18
                    } else if cell == crate::cell_current::Cell::Nand2_1
                        && (filename.contains("nand-charge4e20")
                            || (filename.contains("mux-charge8")
                                || filename.contains("mux-timing")
                                || filename.contains("clkbuf")
                                || edf_charge4))
                    {
                        4e-20
                    } else if cell == crate::cell_current::Cell::Mux2_2
                        && (filename.contains("mux-charge8")
                            || filename.contains("mux-timing")
                            || filename.contains("clkbuf")
                            || edf_charge4)
                    {
                        8e-22
                    } else if cell == crate::cell_current::Cell::Clkbuf16
                        && (filename.contains("clkbuf-precision") || edf_charge4)
                    {
                        4e-20
                    } else {
                        4e-22
                    };
                    let voltage = [1e-6, 5e-7, 2.5e-7][level]
                        * if cell == crate::cell_current::Cell::Clkbuf16
                            && (filename.contains("clkbuf-precision") || edf_charge4)
                        {
                            0.25
                        } else {
                            1.0
                        };
                    let mut text = String::from_utf8(amended_native_diagnostic())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 1e-06",
                        )
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        )
                        .replace("trtol = 7.000000", "trtol = 1.000000");
                    let (banner, other, option, wrong_option) = if cell
                        == crate::cell_current::Cell::Nand2_1
                        || (cell == crate::cell_current::Cell::Clkbuf16
                            && filename.contains("clkbuf-klu"))
                    {
                        text = text
                            .replace(
                                "Using SPARSE 1.3 as Direct Linear Solver",
                                "Using KLU as Direct Linear Solver",
                            )
                            .replace("Matrix solver:\nSparse 1.3\n", "Matrix solver:\nKLU\n");
                        (
                            "Using KLU as Direct Linear Solver",
                            "Using SPARSE 1.3 as Direct Linear Solver",
                            "Matrix solver:\nKLU\n",
                            "Matrix solver:\nSparse 1.3\n",
                        )
                    } else {
                        (
                            "Using SPARSE 1.3 as Direct Linear Solver",
                            "Using KLU as Direct Linear Solver",
                            "Matrix solver:\nSparse 1.3\n",
                            "Matrix solver:\nKLU\n",
                        )
                    };
                    let valid = parse_amended_diagnostic(text.as_bytes()).unwrap();
                    assert!(valid
                        .r2_direct_source_settings_for_event(&inputs, &profile, event, level)
                        .is_ok());
                    assert!(valid
                        .r2_direct_source_settings_evidence(&inputs, &profile, level)
                        .is_err());
                    // The rejected looser candidate must not be accepted as this profile.
                    if charge == 4e-20 {
                        let rejected_charge = text.replace(
                            &format!("chgtol      (charge)  = {charge}"),
                            "chgtol      (charge)  = 4e-18",
                        );
                        assert_ne!(rejected_charge, text);
                        assert!(parse_amended_diagnostic(rejected_charge.as_bytes())
                            .unwrap()
                            .r2_direct_source_settings_for_event(&inputs, &profile, event, level)
                            .is_err());
                    }
                    let wrong_charge = if charge == 4e-22 { 2e-22 } else { 4e-22 };
                    for bad in [
                        text.replace(banner, other),
                        text.replace(option, wrong_option),
                        text.replace(banner, ""),
                        text.replace(banner, &format!("{banner}\n{banner}")),
                        text.replace(banner, &format!("{banner}\n{other}")),
                        text.replace(
                            &format!("chgtol      (charge)  = {charge}"),
                            &format!("chgtol      (charge)  = {wrong_charge}"),
                        ),
                        text.replace(
                            &format!("vntol       (voltage) = {voltage}"),
                            &format!("vntol       (voltage) = {}", voltage * 2.0),
                        ),
                    ] {
                        assert_ne!(bad, text);
                        let parsed = parse_amended_diagnostic(bad.as_bytes()).unwrap();
                        assert!(parsed
                            .r2_direct_source_settings_for_event(&inputs, &profile, event, level)
                            .is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn edf_role_runtime_requires_canonical_role_and_exact_settings() {
        check_edf_runtime_settings(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-role-fast-provisional.json"));
    }

    #[test]
    fn edf_precision_runtime_requires_canonical_context_and_exact_settings() {
        check_edf_runtime_settings(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-precision-fast-provisional.json"));
    }

    #[test]
    fn edf_step_runtime_requires_canonical_context_and_exact_settings() {
        check_edf_runtime_settings(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-step-fast-provisional.json"));
    }

    #[test]
    fn edf_half_step_runtime_requires_canonical_context_and_exact_settings() {
        check_edf_runtime_settings(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-half-step-fast-provisional.json"));
    }

    #[test]
    fn edf_charge2e20_runtime_requires_canonical_context_and_exact_settings() {
        check_edf_runtime_settings(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-charge2e20-fast-provisional.json"));
    }

    fn check_edf_runtime_settings(profile_bytes: &[u8]) {
        use crate::cell_current::CaseKind;

        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(profile_bytes, &inputs).unwrap();
        let role_policy = crate::cell_current::process::calibration_role_policy(&profile);
        for cell in crate::cell_current::Cell::ALL {
            let event = inputs
                .events()
                .iter()
                .find(|event| event.cell() == cell)
                .unwrap()
                .id();
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                for level in 0..3 {
                    let charge = match cell {
                        crate::cell_current::Cell::Edfxtp1
                            if role_policy && kind == CaseKind::Calibration =>
                        {
                            2e-22
                        }
                        crate::cell_current::Cell::Edfxtp1
                            if profile.profile_sha256().as_str()
                                == crate::cell_current::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 =>
                        {
                            2e-20
                        }
                        crate::cell_current::Cell::Edfxtp1 if !role_policy => 4e-20,
                        crate::cell_current::Cell::Nand2_1
                        | crate::cell_current::Cell::Clkbuf16 => 4e-20,
                        crate::cell_current::Cell::Mux2_2 => 8e-22,
                        _ => 4e-22,
                    };
                    let voltage = [1e-6, 5e-7, 2.5e-7][level]
                        * if cell == crate::cell_current::Cell::Clkbuf16 {
                            0.25
                        } else {
                            1.0
                        };
                    let mut text = String::from_utf8(amended_native_diagnostic())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 1e-06",
                        )
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        )
                        .replace("trtol = 7.000000", "trtol = 1.000000");
                    if cell == crate::cell_current::Cell::Nand2_1 {
                        text = text
                            .replace(
                                "Using SPARSE 1.3 as Direct Linear Solver",
                                "Using KLU as Direct Linear Solver",
                            )
                            .replace("Matrix solver:\nSparse 1.3\n", "Matrix solver:\nKLU\n");
                    }
                    let parsed = parse_amended_diagnostic(text.as_bytes()).unwrap();
                    assert!(parsed
                        .r2_direct_source_settings_for_invocation(
                            &inputs, &profile, event, kind, level
                        )
                        .is_ok());
                    assert!(parsed
                        .r2_direct_source_settings_for_event(&inputs, &profile, event, level)
                        .is_err());
                    assert!(parsed
                        .r2_direct_source_settings_evidence(&inputs, &profile, level)
                        .is_err());
                    assert!(parsed
                        .r2_direct_source_settings_for_invocation(
                            &inputs,
                            &profile,
                            event,
                            CaseKind::HeldOut,
                            level
                        )
                        .is_err());
                    if role_policy && cell == crate::cell_current::Cell::Edfxtp1 {
                        let swapped = if kind == CaseKind::Calibration {
                            CaseKind::CalibrationFinalControl
                        } else {
                            CaseKind::Calibration
                        };
                        assert!(parsed
                            .r2_direct_source_settings_for_invocation(
                                &inputs, &profile, event, swapped, level
                            )
                            .is_err());
                    }
                    let wrong_charge = if charge == 2e-22 { 4e-22 } else { 2e-22 };
                    for bad in [
                        text.replace(
                            &format!("chgtol      (charge)  = {charge}"),
                            &format!("chgtol      (charge)  = {wrong_charge}"),
                        ),
                        text.replace(
                            &format!("vntol       (voltage) = {voltage}"),
                            &format!("vntol       (voltage) = {}", voltage * 2.0),
                        ),
                    ] {
                        assert_ne!(bad, text);
                        assert!(parse_amended_diagnostic(bad.as_bytes())
                            .unwrap()
                            .r2_direct_source_settings_for_invocation(
                                &inputs, &profile, event, kind, level
                            )
                            .is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn calibration_precision_options_require_observed_charge_voltage_and_truncation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(root.join("fixtures/cell-current/input-manifest-r2-calibration.json"))
                .unwrap(),
        )
        .unwrap();
        for name in [
            "precision",
            "charge",
            "discontinuous",
            "discontinuous-newton",
            "discontinuous-slopes",
            "discontinuous-settling",
            "discontinuous-raw-first",
            "discontinuous-prepared",
            "discontinuous-guard",
            "discontinuous-fine-charge",
            "discontinuous-iterations",
            "discontinuous-charge-scale",
            "discontinuous-coarse-charge",
            "discontinuous-corners",
            "discontinuous-excursions",
            "discontinuous-mixed",
            "discontinuous-aggregate",
            "discontinuous-excursion-timing",
            "discontinuous-cluster-estimation",
            "discontinuous-finest-charge",
            "discontinuous-binary-step",
            "discontinuous-supplemental-timing",
            "discontinuous-refined-step",
            "discontinuous-backward-euler",
            "discontinuous-parallel-backward-euler",
            "discontinuous-parallel-trapezoidal",
            "discontinuous-parallel-damped-trapezoidal",
            "uniform-charge",
            "uniform-charge-iterations",
            "uniform-charge-iterations-1000",
            "uniform-charge-5e22",
            "fine-grid",
            "fine-grid-iterations-1000",
            "fine-grid-guard10fs",
            "fine-grid-guard20fs",
            "fine-grid-recovery",
        ] {
            let path = format!(
                "fixtures/cell-current/reference-profile-r2-calibration-{name}-provisional.json"
            );
            let selected_inputs = if name.starts_with("fine-grid") {
                crate::cell_current::parse_inputs(
                    &fs::read(root.join(
                        "fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json",
                    ))
                    .unwrap(),
                )
                .unwrap()
            } else {
                inputs.clone()
            };
            let inputs = &selected_inputs;
            let profile =
                crate::cell_current::parse_profile(&fs::read(root.join(path)).unwrap(), inputs)
                    .unwrap();
            for level in 0..3 {
                let settings = profile.level(level).unwrap();
                let (charge, voltage, truncation) =
                    crate::cell_current::process::calibration_precision_tolerances(&profile, level)
                        .unwrap();
                let valid = String::from_utf8(valid_option_diagnostic().to_vec())
                    .unwrap()
                    .replace(
                        "abstol      (current) = 1e-12",
                        &format!(
                            "abstol      (current) = {}",
                            settings.absolute_tolerance_a()
                        ),
                    )
                    .replace(
                        "reltol      (current) = 1e-05",
                        &format!("reltol      (current) = {}", settings.relative_tolerance()),
                    )
                    .replace(
                        "chgtol      (charge)  = 1e-14",
                        &format!("chgtol      (charge)  = {charge}"),
                    )
                    .replace(
                        "vntol       (voltage) = 1e-06",
                        &format!("vntol       (voltage) = {voltage}"),
                    )
                    .replace("trtol = 7.000000", &format!("trtol = {truncation}"));
                let iteration_limit =
                    crate::cell_current::process::calibration_transient_iteration_limit(&profile);
                let valid = valid.replace(
                    "itl4 (transient iterations) = 10\n",
                    &format!(
                        "itl4 (transient iterations) = {}\n",
                        iteration_limit.unwrap_or(10)
                    ),
                );
                let order =
                    crate::cell_current::process::calibration_maximum_integration_order(&profile);
                let valid = valid
                    .replace(
                        "MaxOrder = 2\n",
                        &format!("MaxOrder = {}\n", order.unwrap_or(2)),
                    )
                    .replace(
                        "Integration Method = GEAR\n",
                        &format!(
                            "Integration Method = {}\n",
                            match settings.integration_method() {
                                IntegrationMethod::Gear => "GEAR",
                                IntegrationMethod::Trapezoidal => "TRAPEZOIDAL",
                            }
                        ),
                    );
                let damping =
                    crate::cell_current::process::calibration_trapezoidal_damping(&profile);
                let valid = valid.replace(
                    "xmu = 0.5\n",
                    &format!("xmu = {}\n", damping.unwrap_or(0.5)),
                );
                let check = |text: &str| {
                    parse_option_diagnostic(text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options(&inputs, &profile, level)
                };
                assert!(check(&valid).is_ok());
                if let Some(damping) = damping {
                    for wrong in [0.0, 0.49, 0.5, 1.0] {
                        assert!(check(
                            &valid.replace(
                                &format!("xmu = {damping}\n"),
                                &format!("xmu = {wrong}\n")
                            )
                        )
                        .is_err());
                    }
                    assert!(parse_option_diagnostic(
                        valid.replace(&format!("xmu = {damping}\n"), "").as_bytes(),
                        b""
                    )
                    .is_err());
                } else {
                    assert!(check(&valid.replace("xmu = 0.5\n", "xmu = 0.495\n")).is_ok());
                }
                if let Some(order) = order {
                    for wrong in [-1, 0, 1, 2, 6].into_iter().filter(|value| *value != order) {
                        let altered = valid.replace(
                            &format!("MaxOrder = {order}\n"),
                            &format!("MaxOrder = {wrong}\n"),
                        );
                        assert!(check(&altered).is_err());
                    }
                    let missing = valid.replace(&format!("MaxOrder = {order}\n"), "");
                    assert!(parse_option_diagnostic(missing.as_bytes(), b"").is_err());
                    let wrong_method = valid.replace(
                        "Integration Method = TRAPEZOIDAL\n",
                        "Integration Method = GEAR\n",
                    );
                    assert!(check(&wrong_method).is_err());
                } else {
                    // Old profiles parsed this field without binding it.
                    assert!(check(&valid.replace("MaxOrder = 2\n", "MaxOrder = 1\n")).is_ok());
                }
                if let Some(limit) = iteration_limit {
                    for wrong in [0, 10, 99, 100, 101, 200, 400]
                        .into_iter()
                        .filter(|value| *value != limit)
                    {
                        let altered = valid.replace(
                            &format!("itl4 (transient iterations) = {limit}\n"),
                            &format!("itl4 (transient iterations) = {wrong}\n"),
                        );
                        assert_ne!(altered, valid);
                        assert!(check(&altered).is_err());
                    }
                    let missing =
                        valid.replace(&format!("itl4 (transient iterations) = {limit}\n"), "");
                    assert!(parse_option_diagnostic(missing.as_bytes(), b"").is_err());
                } else {
                    // Earlier profiles did not bind this diagnostic setting.
                    let altered = valid.replace(
                        "itl4 (transient iterations) = 10\n",
                        "itl4 (transient iterations) = 100\n",
                    );
                    assert!(check(&altered).is_ok());
                }
                for (field, value) in [
                    ("chgtol      (charge)  = ", charge),
                    ("vntol       (voltage) = ", voltage),
                    ("trtol = ", truncation),
                ] {
                    let altered = valid.replace(
                        &format!("{field}{value}\n"),
                        &format!("{field}{}\n", value * 2.0),
                    );
                    assert_ne!(altered, valid);
                    assert!(check(&altered).is_err());
                }
                let wrong_mode = valid.replace(
                &format!("Truncation error correction, charge based, is selected:\ntrtol = {truncation}"),
                "Truncation error correction, voltage based, is selected:\nltereltol = 1e-7\nlteabstol = 1e-9\nltetrtol = 1",
            );
                assert_ne!(wrong_mode, valid);
                assert!(check(&wrong_mode).is_err());
            }
        }
    }

    #[test]
    fn option_diagnostic_rejects_values_that_conflict_with_validated_inputs_and_level() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let diagnostic = parse_option_diagnostic(valid_option_diagnostic(), b"")
            .expect("source-backed diagnostic fixture parses");
        diagnostic
            .verify_bound_options(&inputs, &profile, 0)
            .expect("matching effective options bind to the validated profile level");

        let mut wrong_temperature = valid_option_diagnostic().to_vec();
        replace_once(
            &mut wrong_temperature,
            b"temp = 298.150000",
            b"temp = 299.150000",
        );
        let wrong_temperature = parse_option_diagnostic(&wrong_temperature, b"")
            .expect("syntactically valid mismatched temperature parses");
        assert!(wrong_temperature
            .verify_bound_options(&inputs, &profile, 0)
            .is_err());

        let mut wrong_tolerance = valid_option_diagnostic().to_vec();
        replace_once(
            &mut wrong_tolerance,
            b"abstol      (current) = 1e-12",
            b"abstol      (current) = 1e-11",
        );
        let wrong_tolerance = parse_option_diagnostic(&wrong_tolerance, b"")
            .expect("syntactically valid mismatched tolerance parses");
        assert!(wrong_tolerance
            .verify_bound_options(&inputs, &profile, 0)
            .is_err());
    }

    fn profile_for(inputs: &InputManifest) -> ReferenceProfile {
        let analysis_window = Window::try_new(-2.0e-9, 2.0e-9).expect("valid analysis window");
        let event_grids = inputs
            .events()
            .iter()
            .map(|event| {
                EventGrid::try_new(
                    event.id(),
                    1.0e-8,
                    analysis_window,
                    1.0e-9,
                    Window::try_new(-0.99e-9, -0.9e-9).expect("valid preparation window"),
                    vec![-2.0e-9, 0.0, 2.0e-9],
                )
                .expect("valid event grid")
            })
            .collect();
        let levels = (0..3)
            .map(|level| {
                RefinementLevel::try_new(
                    level,
                    1.0e-12 / (level as f64 + 1.0),
                    IntegrationMethod::Gear,
                    1.0e-5,
                    1.0e-12,
                    1.0e-6,
                    1.0e-3,
                )
                .expect("valid level")
            })
            .collect();
        let initial_window = Window::try_new(-1.5e-9, -1.0e-9).expect("valid settling window");
        let final_window = Window::try_new(1.0e-9, 1.5e-9).expect("valid settling window");

        ReferenceProfile::try_new(
            inputs,
            hash('a'),
            event_grids,
            levels,
            StaticControlRecipe::try_new(StaticControlState::Initial, initial_window, true)
                .expect("valid initial recipe"),
            StaticControlRecipe::try_new(StaticControlState::Final, final_window, true)
                .expect("valid final recipe"),
            SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6)
                .expect("valid settling limits"),
            TraceLimits::try_new(1024 * 1024, 10_000).expect("valid trace limits"),
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).expect("valid floors"),
            EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6)
                .expect("valid event budgets"),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8)
                .expect("valid control budgets"),
        )
        .expect("valid profile")
    }

    fn synthetic_trace(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: usize,
    ) -> crate::cell_current::Result<Trace> {
        synthetic_trace_with_output(inputs, profile, case, level, None)
    }

    fn synthetic_trace_with_output(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: usize,
        output_override: Option<Curve>,
    ) -> crate::cell_current::Result<Trace> {
        let settings = profile.level(level)?;
        let operating_temperature_c = inputs
            .cells()
            .first()
            .expect("synthetic manifest has five cells")
            .temperature_c();
        let observed = ObservedSettings::try_new(
            operating_temperature_c,
            Process::Typical,
            inputs.tt_section().to_owned(),
            inputs.ngspice().compatibility_settings().to_vec(),
            settings.integration_method(),
            settings.maximum_timestep_s(),
            settings.relative_tolerance(),
            settings.absolute_tolerance_a(),
        )?;
        let effective = EffectiveSettingsEvidence::try_new(
            inputs,
            profile,
            level as u8,
            observed,
            hash('e'),
            hash('f'),
        )?;
        let current_curve = Curve::new(vec![
            Point::try_new(-2.0e-9, 0.0)?,
            Point::try_new(2.0e-9, 0.0)?,
        ])?;
        let context = RunContext::from_canonical_invocation(
            crate::cell_current::deck::render_checked_deck(inputs, profile, case, level)?
                .into_invocation(),
            inputs,
            profile,
            effective,
        )?;
        let origin_s = context.nominal_event_origin_s();
        let input_voltages = context
            .emitted_inputs()
            .inputs()
            .iter()
            .map(|input| {
                InputVoltage::try_new(
                    input.pin(),
                    Curve::new(
                        input
                            .curve_v()
                            .points()
                            .iter()
                            .map(|point| Point::try_new(point.t_s() - origin_s, point.value()))
                            .collect::<crate::cell_current::Result<Vec<_>>>()?,
                    )?,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()?;
        crate::cell_current::trace::synthetic_trace_for_test(
            case.id().clone(),
            context,
            hash('a'),
            input_voltages,
            output_override.unwrap_or(synthetic_expected_output_curve(inputs, profile, case)),
            current_curve,
            Endpoints::try_new(0.0, 0.0)?,
        )
    }

    fn synthetic_expected_output_curve(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
    ) -> Curve {
        let event = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.id().event())
            .expect("every synthetic case has a canonical event");
        let before = bit_voltage(
            crate::cell_current::expected_output(event, false)
                .expect("canonical event has a pre-event output"),
        );
        let after = bit_voltage(
            crate::cell_current::expected_output(event, true)
                .expect("canonical event has a post-event output"),
        );
        let grid = profile
            .event_grid(case.id().event())
            .expect("synthetic profile has every canonical event grid");
        let start = grid.analysis_window().start_s();
        let end = grid.analysis_window().end_s();
        let initial_end = profile.initial_control_recipe().settling_window().end_s();
        let final_start = profile.final_control_recipe().settling_window().start_s();
        let points = match case.id().kind() {
            crate::cell_current::CaseKind::Calibration
            | crate::cell_current::CaseKind::HeldOut
            | crate::cell_current::CaseKind::Pilot
                if before != after =>
            {
                vec![
                    Point::try_new(start, before).expect("synthetic point is finite"),
                    Point::try_new(initial_end, before).expect("synthetic point is finite"),
                    Point::try_new(final_start, after).expect("synthetic point is finite"),
                    Point::try_new(end, after).expect("synthetic point is finite"),
                ]
            }
            crate::cell_current::CaseKind::Calibration
            | crate::cell_current::CaseKind::HeldOut
            | crate::cell_current::CaseKind::Pilot
            | crate::cell_current::CaseKind::CalibrationInitialControl
            | crate::cell_current::CaseKind::HeldOutInitialControl
            | crate::cell_current::CaseKind::PilotInitialControl => vec![
                Point::try_new(start, before).expect("synthetic point is finite"),
                Point::try_new(end, before).expect("synthetic point is finite"),
            ],
            crate::cell_current::CaseKind::CalibrationFinalControl
            | crate::cell_current::CaseKind::HeldOutFinalControl
            | crate::cell_current::CaseKind::PilotFinalControl => vec![
                Point::try_new(start, after).expect("synthetic point is finite"),
                Point::try_new(end, after).expect("synthetic point is finite"),
            ],
        };
        Curve::new(points).expect("synthetic output curve spans the validated windows")
    }

    fn synthetic_flat_curve(profile: &ReferenceProfile, case: &Case, value: f64) -> Curve {
        let grid = profile
            .event_grid(case.id().event())
            .expect("synthetic profile has every canonical event grid");
        Curve::new(vec![
            Point::try_new(grid.analysis_window().start_s(), value)
                .expect("synthetic point is finite"),
            Point::try_new(grid.analysis_window().end_s(), value)
                .expect("synthetic point is finite"),
        ])
        .expect("synthetic flat curve spans the validated windows")
    }

    fn bit_voltage(bit: crate::cell_current::Bit) -> f64 {
        match bit {
            crate::cell_current::Bit::Low => 0.0,
            crate::cell_current::Bit::High => 1.8,
        }
    }

    fn hash(character: char) -> Sha256 {
        Sha256::try_new(std::iter::repeat_n(character, 64).collect(), "test hash")
            .expect("valid test hash")
    }

    fn replace_once(bytes: &mut Vec<u8>, from: &[u8], to: &[u8]) {
        assert_eq!(
            from.len(),
            to.len(),
            "test replacement preserves raw grammar"
        );
        let index = bytes
            .windows(from.len())
            .position(|window| window == from)
            .expect("fixture contains target field");
        bytes.splice(index..index + from.len(), to.iter().copied());
    }

    #[test]
    fn clock_first_order_grid_requires_observed_order_and_canonical_context() {
        use crate::cell_current::CaseKind;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-full51-clock-first-order-grid.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                let cell = crate::cell_current::Cell::Clkbuf16;
                let (charge, voltage, truncation) =
                    crate::cell_current::process::calibration_precision_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind),
                    )
                    .unwrap()
                    .unwrap();
                let text = String::from_utf8(valid_option_diagnostic().to_vec())
                    .unwrap()
                    .replace(
                        "chgtol      (charge)  = 1e-14",
                        &format!("chgtol      (charge)  = {charge}"),
                    )
                    .replace(
                        "vntol       (voltage) = 1e-06",
                        &format!("vntol       (voltage) = {voltage}"),
                    )
                    .replace(
                        "reltol      (current) = 1e-05",
                        "reltol      (current) = 7.5e-07",
                    )
                    .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                    .replace(
                        "itl4 (transient iterations) = 10\n",
                        "itl4 (transient iterations) = 1000000\n",
                    )
                    .replace("MaxOrder = 2", "MaxOrder = 1");
                let check = |value: &str| {
                    parse_option_diagnostic(value.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                };
                assert!(check(&text).is_ok());
                assert!(check(&text.replace("MaxOrder = 1", "MaxOrder = 2")).is_err());
                assert!(check(&text.replace(
                    "Integration Method = GEAR",
                    "Integration Method = TRAPEZOIDAL"
                ))
                .is_err());
                let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                assert!(parsed
                    .verify_bound_options(&inputs, &profile, level)
                    .is_err());
                assert!(parsed
                    .verify_bound_options_for_cell(
                        &inputs,
                        &profile,
                        level,
                        Some(cell),
                        Some(CaseKind::HeldOut)
                    )
                    .is_err());
            }
        }
    }

    #[test]
    fn clock_iteration_grid_requires_observed_cell_iteration_limit_and_context() {
        use crate::cell_current::{CaseKind, Cell};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-full51-clock-iteration-grid.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                for cell in [
                    Cell::Inv1,
                    Cell::Nand2_1,
                    Cell::Mux2_2,
                    Cell::Clkbuf16,
                    Cell::Edfxtp1,
                ] {
                    let iterations = if cell == Cell::Clkbuf16 {
                        100_000
                    } else {
                        1_000_000
                    };
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_invocation(
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                        .unwrap()
                        .unwrap();
                    let text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            &format!("itl4 (transient iterations) = {iterations}\n"),
                        );
                    let check = |value: &str| {
                        parse_option_diagnostic(value.as_bytes(), b"")
                            .unwrap()
                            .verify_bound_options_for_cell(
                                &inputs,
                                &profile,
                                level,
                                Some(cell),
                                Some(kind),
                            )
                    };
                    assert!(check(&text).is_ok());
                    for wrong in [1000, 100_000, 1_000_000] {
                        if wrong != iterations {
                            assert!(check(&text.replace(
                                &format!("itl4 (transient iterations) = {iterations}\n"),
                                &format!("itl4 (transient iterations) = {wrong}\n")
                            ))
                            .is_err());
                        }
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    assert!(parsed
                        .verify_bound_options(&inputs, &profile, level)
                        .is_err());
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(CaseKind::HeldOut)
                        )
                        .is_err());
                }
            }
        }
    }

    #[test]
    fn clock_no_bypass_grid_requires_exact_switching_readback_and_context() {
        use crate::cell_current::{CaseKind, Cell};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-full51-clock-no-bypass-grid.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                for cell in [
                    Cell::Inv1,
                    Cell::Nand2_1,
                    Cell::Mux2_2,
                    Cell::Clkbuf16,
                    Cell::Edfxtp1,
                ] {
                    let iterations = 1_000_000;
                    let expected_bypass = cell == Cell::Clkbuf16 && kind == CaseKind::Calibration;
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_invocation(
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                        .unwrap()
                        .unwrap();
                    let text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            &format!("itl4 (transient iterations) = {iterations}\n"),
                        );
                    let text = if expected_bypass {
                        text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        )
                    } else {
                        text
                    };
                    let check = |value: &str| {
                        parse_option_diagnostic(value.as_bytes(), b"").and_then(|parsed| {
                            parsed.verify_bound_options_for_cell(
                                &inputs,
                                &profile,
                                level,
                                Some(cell),
                                Some(kind),
                            )
                        })
                    };
                    assert!(check(&text).is_ok());
                    if expected_bypass {
                        for malformed in [
                            "",
                            "bypass = 1\n",
                            "bypass = 2\n",
                            "bypass = false\n",
                            "bypass = 0\nbypass = 0\n",
                            "bypass = 0.0\n",
                        ] {
                            assert!(check(&text.replace("bypass = 0\n", malformed)).is_err());
                        }
                        let legacy = crate::cell_current::parse_profile(
                                &fs::read(root.join("fixtures/cell-current/reference-profile-r2-full51-clock-quarter-grid.json")).unwrap(),
                                &inputs,
                            ).unwrap();

                        let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                        assert!(parsed
                            .verify_bound_options_for_cell(
                                &inputs,
                                &legacy,
                                level,
                                Some(cell),
                                Some(kind)
                            )
                            .is_err());
                    } else {
                        assert!(check(&text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n"
                        ))
                        .is_err());
                    }

                    for wrong in [1000, 100_000, 1_000_000] {
                        if wrong != iterations {
                            assert!(check(&text.replace(
                                &format!("itl4 (transient iterations) = {iterations}\n"),
                                &format!("itl4 (transient iterations) = {wrong}\n")
                            ))
                            .is_err());
                        }
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    assert!(parsed
                        .verify_bound_options(&inputs, &profile, level)
                        .is_err());
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(CaseKind::HeldOut)
                        )
                        .is_err());
                }
            }
        }
    }

    #[test]
    fn clock_split_no_bypass_grid_readback_requires_matching_case_coordinates() {
        use crate::cell_current::{CaseId, CaseKind, Cell, EventId};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-full51-clock-split-no-bypass-grid.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for (slew, load) in [(2, 6), (1, 1)] {
                let case =
                    CaseId::try_new(EventId::try_new(34).unwrap(), kind, slew, load).unwrap();
                for level in 0..3 {
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_case(
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap()
                        .unwrap();
                    let mut text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        );
                    if kind == CaseKind::Calibration {
                        text = text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        );
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    parsed
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap();
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind)
                        )
                        .is_err());
                    let wrong = if truncation == 0.375 { 0.5 } else { 0.375 };
                    let wrong_text = text.replace(
                        &format!("trtol = {truncation}"),
                        &format!("trtol = {wrong}"),
                    );
                    assert!(parse_option_diagnostic(wrong_text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case)
                        )
                        .is_err());
                    if kind == CaseKind::Calibration {
                        let other = CaseId::try_new(
                            EventId::try_new(34).unwrap(),
                            kind,
                            if slew == 2 { 1 } else { 2 },
                            if load == 6 { 1 } else { 6 },
                        )
                        .unwrap();
                        assert!(parsed
                            .verify_bound_options_for_context(
                                &inputs,
                                &profile,
                                level,
                                Some(Cell::Clkbuf16),
                                Some(kind),
                                Some(&other)
                            )
                            .is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn clock_split_coarse_no_bypass_grid_readback_requires_matching_case_coordinates() {
        use crate::cell_current::{CaseId, CaseKind, Cell, EventId};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-full51-clock-split-coarse-no-bypass-grid.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for (slew, load) in [(2, 6), (3, 1), (1, 1)] {
                let case =
                    CaseId::try_new(EventId::try_new(34).unwrap(), kind, slew, load).unwrap();
                for level in 0..3 {
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_case(
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap()
                        .unwrap();
                    let mut text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        );
                    if kind == CaseKind::Calibration {
                        text = text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        );
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    parsed
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap();
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind)
                        )
                        .is_err());
                    let wrong = if truncation == 0.375 { 0.5 } else { 0.375 };
                    let wrong_text = text.replace(
                        &format!("trtol = {truncation}"),
                        &format!("trtol = {wrong}"),
                    );
                    assert!(parse_option_diagnostic(wrong_text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case)
                        )
                        .is_err());
                    if kind == CaseKind::Calibration {
                        let other = CaseId::try_new(
                            EventId::try_new(34).unwrap(),
                            kind,
                            if truncation == 0.375 { 1 } else { 2 },
                            if truncation == 0.375 { 1 } else { 6 },
                        )
                        .unwrap();
                        assert!(parsed
                            .verify_bound_options_for_context(
                                &inputs,
                                &profile,
                                level,
                                Some(Cell::Clkbuf16),
                                Some(kind),
                                Some(&other)
                            )
                            .is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn clock_selective_no_bypass_grid_readback_requires_matching_case_coordinates() {
        use crate::cell_current::{CaseId, CaseKind, Cell, EventId};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-full51-clock-selective-no-bypass-grid.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for (slew, load) in [(2, 6), (3, 1), (3, 3), (1, 1)] {
                let case =
                    CaseId::try_new(EventId::try_new(34).unwrap(), kind, slew, load).unwrap();
                for level in 0..3 {
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_case(
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap()
                        .unwrap();
                    let mut text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        );
                    if kind == CaseKind::Calibration {
                        text = text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        );
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    parsed
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap();
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind)
                        )
                        .is_err());
                    let wrong = if truncation == 0.375 { 0.5 } else { 0.375 };
                    let wrong_text = text.replace(
                        &format!("trtol = {truncation}"),
                        &format!("trtol = {wrong}"),
                    );
                    assert!(parse_option_diagnostic(wrong_text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case)
                        )
                        .is_err());
                    if kind == CaseKind::Calibration {
                        let other = CaseId::try_new(
                            EventId::try_new(34).unwrap(),
                            kind,
                            if truncation == 0.375 { 1 } else { 2 },
                            if truncation == 0.375 { 1 } else { 6 },
                        )
                        .unwrap();
                        assert!(parsed
                            .verify_bound_options_for_context(
                                &inputs,
                                &profile,
                                level,
                                Some(Cell::Clkbuf16),
                                Some(kind),
                                Some(&other)
                            )
                            .is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn clock_selective_fine_grid_readback_requires_matching_case_coordinates() {
        check_selective_grid_readback(
            "fixtures/cell-current/reference-profile-r2-full51-clock-selective-fine-grid.json",
        );
    }
    #[test]
    fn clock_selective_midpoint_grid_readback_requires_matching_case_coordinates() {
        check_selective_grid_readback(
            "fixtures/cell-current/reference-profile-r2-full51-clock-selective-midpoint-grid.json",
        );
    }
    #[test]
    fn clock_selective_midpoint_calibration_readback_requires_exact_case_policy() {
        check_selective_grid_readback(
            "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clock-selective-midpoint-provisional.json",
        );
    }

    fn check_selective_grid_readback(fixture: &str) {
        use crate::cell_current::{CaseId, CaseKind, Cell, EventId};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile =
            crate::cell_current::parse_profile(&fs::read(root.join(fixture)).unwrap(), &inputs)
                .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for (slew, load) in [(2, 6), (3, 1), (3, 3), (5, 1), (1, 1)] {
                let case =
                    CaseId::try_new(EventId::try_new(34).unwrap(), kind, slew, load).unwrap();
                for level in 0..3 {
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_case(
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap()
                        .unwrap();
                    let mut text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        );
                    let expected_bypass =
                        crate::cell_current::process::calibration_device_bypass_for_case(
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap();
                    if expected_bypass == Some(false) {
                        text = text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        );
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    parsed
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case),
                        )
                        .unwrap();
                    assert!(parse_option_diagnostic(
                        text.replace("MaxOrder = 2", "MaxOrder = 1").as_bytes(),
                        b""
                    )
                    .unwrap()
                    .verify_bound_options_for_context(
                        &inputs,
                        &profile,
                        level,
                        Some(Cell::Clkbuf16),
                        Some(kind),
                        Some(&case)
                    )
                    .is_err());
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind)
                        )
                        .is_err());
                    let wrong_bypass_text = if expected_bypass.is_some() {
                        text.replace("bypass = 0\n", "")
                    } else {
                        text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        )
                    };
                    assert!(parse_option_diagnostic(wrong_bypass_text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case)
                        )
                        .is_err());
                    let wrong = if truncation == 0.375 { 0.5 } else { 0.375 };
                    let wrong_text = text.replace(
                        &format!("trtol = {truncation}"),
                        &format!("trtol = {wrong}"),
                    );
                    assert!(parse_option_diagnostic(wrong_text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(Cell::Clkbuf16),
                            Some(kind),
                            Some(&case)
                        )
                        .is_err());
                    if kind == CaseKind::Calibration {
                        let other = CaseId::try_new(
                            EventId::try_new(34).unwrap(),
                            kind,
                            if truncation == 0.375 { 1 } else { 2 },
                            if truncation == 0.375 { 1 } else { 6 },
                        )
                        .unwrap();
                        assert!(parsed
                            .verify_bound_options_for_context(
                                &inputs,
                                &profile,
                                level,
                                Some(Cell::Clkbuf16),
                                Some(kind),
                                Some(&other)
                            )
                            .is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn clock_bypass_iteration_grid_requires_exact_switching_cap_and_readback() {
        use crate::cell_current::{CaseKind, Cell};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        for (profile_path, caps) in [
            ("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-iteration-grid.json", [100_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-200k-grid.json", [200_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-500k-grid.json", [500_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-750k-grid.json", [750_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-level-iteration-grid.json", [1_000_000, 100_000, 1_000_000]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-level-200k-grid.json", [1_000_000, 200_000, 1_000_000]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-switching-trapezoidal-grid.json", [1_000_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-three-eighth-no-bypass-grid.json", [1_000_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-half-no-bypass-grid.json", [1_000_000; 3]),
            ("fixtures/cell-current/reference-profile-r2-full51-clock-middle-trapezoidal-grid.json", [1_000_000; 3]),
        ] {
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join(profile_path))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                for cell in [
                    Cell::Inv1,
                    Cell::Nand2_1,
                    Cell::Mux2_2,
                    Cell::Clkbuf16,
                    Cell::Edfxtp1,
                ] {
                    let expected_bypass = cell == Cell::Clkbuf16 && kind == CaseKind::Calibration;
                    let expected_trap = expected_bypass && (profile_path.ends_with("clock-switching-trapezoidal-grid.json") || (profile_path.ends_with("clock-middle-trapezoidal-grid.json") && level == 1));
                    let iterations = if expected_bypass { caps[level] } else { 1_000_000 };
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_invocation(
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                        .unwrap()
                        .unwrap();
                    let text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            "reltol      (current) = 7.5e-07",
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            &format!("itl4 (transient iterations) = {iterations}\n"),
                        );
                    let text = if expected_bypass {
                        text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n",
                        )
                    } else {
                        text
                    };
                    let text = if expected_trap {
                        text.replace("Integration Method = GEAR", "Integration Method = TRAPEZOIDAL")
                    } else { text };
                    let check = |value: &str| {
                        parse_option_diagnostic(value.as_bytes(), b"").and_then(|parsed| {
                            parsed.verify_bound_options_for_cell(
                                &inputs,
                                &profile,
                                level,
                                Some(cell),
                                Some(kind),
                            )
                        })
                    };
                    assert!(check(&text).is_ok());
                    let (method, wrong_method) = if expected_trap {
                        ("Integration Method = TRAPEZOIDAL", "Integration Method = GEAR")
                    } else { ("Integration Method = GEAR", "Integration Method = TRAPEZOIDAL") };
                    assert!(check(&text.replace(method, wrong_method)).is_err());
                    if expected_trap || profile_path.ends_with("clock-three-eighth-no-bypass-grid.json") || profile_path.ends_with("clock-half-no-bypass-grid.json") || (expected_bypass && profile_path.ends_with("clock-middle-trapezoidal-grid.json")) { assert!(check(&text.replace("MaxOrder = 2", "MaxOrder = 1")).is_err()); }

                    if expected_bypass {
                        for malformed in [
                            "",
                            "bypass = 1\n",
                            "bypass = 2\n",
                            "bypass = false\n",
                            "bypass = 0\nbypass = 0\n",
                            "bypass = 0.0\n",
                        ] {
                            assert!(check(&text.replace("bypass = 0\n", malformed)).is_err());
                        }
                        let legacy = crate::cell_current::parse_profile(
                                &fs::read(root.join("fixtures/cell-current/reference-profile-r2-full51-clock-quarter-grid.json")).unwrap(),
                                &inputs,
                            ).unwrap();

                        let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                        assert!(parsed
                            .verify_bound_options_for_cell(
                                &inputs,
                                &legacy,
                                level,
                                Some(cell),
                                Some(kind)
                            )
                            .is_err());
                    } else {
                        assert!(check(&text.replace(
                            "Default AS: 0.000000\n",
                            "Default AS: 0.000000\nbypass = 0\n"
                        ))
                        .is_err());
                    }

                    for wrong in [1000, 100_000, 200_000, 500_000, 750_000, 1_000_000] {
                        if wrong != iterations {
                            assert!(check(&text.replace(
                                &format!("itl4 (transient iterations) = {iterations}\n"),
                                &format!("itl4 (transient iterations) = {wrong}\n")
                            ))
                            .is_err());
                        }
                    }
                    let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                    assert!(parsed
                        .verify_bound_options(&inputs, &profile, level)
                        .is_err());
                    assert!(parsed
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(CaseKind::HeldOut)
                        )
                        .is_err());
                }
            }
        }
        }
    }

    #[test]
    fn clock_euler_grid_requires_observed_order_and_canonical_context() {
        use crate::cell_current::CaseKind;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile =
            crate::cell_current::parse_profile(
                &fs::read(root.join(
                    "fixtures/cell-current/reference-profile-r2-full51-clock-euler-grid.json",
                ))
                .unwrap(),
                &inputs,
            )
            .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                let cell = crate::cell_current::Cell::Clkbuf16;
                let (charge, voltage, truncation) =
                    crate::cell_current::process::calibration_precision_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind),
                    )
                    .unwrap()
                    .unwrap();
                let text = String::from_utf8(valid_option_diagnostic().to_vec())
                    .unwrap()
                    .replace(
                        "chgtol      (charge)  = 1e-14",
                        &format!("chgtol      (charge)  = {charge}"),
                    )
                    .replace(
                        "vntol       (voltage) = 1e-06",
                        &format!("vntol       (voltage) = {voltage}"),
                    )
                    .replace(
                        "reltol      (current) = 1e-05",
                        "reltol      (current) = 7.5e-07",
                    )
                    .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                    .replace(
                        "itl4 (transient iterations) = 10\n",
                        "itl4 (transient iterations) = 1000000\n",
                    )
                    .replace("MaxOrder = 2", "MaxOrder = 1")
                    .replace(
                        "Integration Method = GEAR",
                        "Integration Method = TRAPEZOIDAL",
                    );
                let check = |value: &str| {
                    parse_option_diagnostic(value.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                };
                assert!(check(&text).is_ok());
                assert!(check(&text.replace("MaxOrder = 1", "MaxOrder = 2")).is_err());
                assert!(check(&text.replace(
                    "Integration Method = TRAPEZOIDAL",
                    "Integration Method = GEAR"
                ))
                .is_err());
                let parsed = parse_option_diagnostic(text.as_bytes(), b"").unwrap();
                assert!(parsed
                    .verify_bound_options(&inputs, &profile, level)
                    .is_err());
                assert!(parsed
                    .verify_bound_options_for_cell(
                        &inputs,
                        &profile,
                        level,
                        Some(cell),
                        Some(CaseKind::HeldOut)
                    )
                    .is_err());
            }
        }
    }

    #[test]
    fn clock_euler_grid_effective_settings_require_cell_context_and_canonical_method() {
        use super::DirectSourceRuntimeSettingsEvidence;
        use crate::cell_current::{CaseKind, Cell};
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let profile =
            crate::cell_current::parse_profile(
                &fs::read(root.join(
                    "fixtures/cell-current/reference-profile-r2-full51-clock-euler-grid.json",
                ))
                .unwrap(),
                &inputs,
            )
            .unwrap();
        let recipe = inputs.native_input_recipe().unwrap();
        let cases = crate::cell_current::events::cases(&inputs, CaseKind::Calibration).unwrap();
        for cell in Cell::ALL {
            let case = cases
                .iter()
                .find(|case| {
                    inputs
                        .events()
                        .iter()
                        .find(|event| event.id() == case.id().event())
                        .unwrap()
                        .cell()
                        == cell
                })
                .unwrap();
            for level in 0..3 {
                let method = if cell == Cell::Clkbuf16 {
                    IntegrationMethod::Trapezoidal
                } else {
                    IntegrationMethod::Gear
                };
                let direct = |method| {
                    DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
                        25.0,
                        recipe.model_selection_process(),
                        recipe.model_selection_id().to_owned(),
                        inputs.ngspice().compatibility_settings().to_vec(),
                        method,
                        profile.level(level).unwrap().relative_tolerance(),
                        profile.level(level).unwrap().absolute_tolerance_a(),
                        hash('a'),
                        hash('b'),
                    )
                    .unwrap()
                };
                let unbound = direct(method);
                assert!(EffectiveSettingsEvidence::from_verified_r2_direct_source(
                    &inputs,
                    &profile,
                    level as u8,
                    unbound.clone()
                )
                .is_err());
                let bound = unbound
                    .clone()
                    .with_verified_invocation_context(Some(cell), Some(CaseKind::Calibration));
                // Private context is not a new or rewritten portable evidence field.
                assert_eq!(
                    serde_json::to_value(&unbound).unwrap(),
                    serde_json::to_value(&bound).unwrap()
                );
                let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
                    &inputs,
                    &profile,
                    level as u8,
                    bound,
                )
                .unwrap();
                let invocation =
                    crate::cell_current::deck::render_checked_deck(&inputs, &profile, case, level)
                        .unwrap()
                        .into_invocation();
                assert!(RunContext::from_canonical_invocation(
                    invocation.clone(),
                    &inputs,
                    &profile,
                    effective
                )
                .is_ok());
                let wrong = if method == IntegrationMethod::Gear {
                    IntegrationMethod::Trapezoidal
                } else {
                    IntegrationMethod::Gear
                };
                assert!(EffectiveSettingsEvidence::from_verified_r2_direct_source(
                    &inputs,
                    &profile,
                    level as u8,
                    direct(wrong)
                        .with_verified_invocation_context(Some(cell), Some(CaseKind::Calibration))
                )
                .is_err());
                assert!(EffectiveSettingsEvidence::from_verified_r2_direct_source(
                    &inputs,
                    &profile,
                    level as u8,
                    direct(method)
                        .with_verified_invocation_context(Some(cell), Some(CaseKind::HeldOut))
                )
                .is_err());
                let other_cell = if cell == Cell::Clkbuf16 {
                    Cell::Nand2_1
                } else {
                    Cell::Clkbuf16
                };
                let other = EffectiveSettingsEvidence::from_verified_r2_direct_source(
                    &inputs,
                    &profile,
                    level as u8,
                    direct(wrong).with_verified_invocation_context(
                        Some(other_cell),
                        Some(CaseKind::Calibration),
                    ),
                )
                .unwrap();
                assert!(RunContext::from_canonical_invocation(
                    invocation, &inputs, &profile, other
                )
                .is_err());
            }
        }
    }

    fn valid_option_diagnostic() -> &'static [u8] {
        b"\
POWERSCOPE_OPTION_DIAGNOSTIC_BEGIN\n\
******************************\n\
* Current simulation options *\n\
******************************\n\
\n\
Temperatures:\n\
temp = 298.150000\n\
tnom = 303.150000\n\
\n\
Integration method summary:\n\
Integration Method = GEAR\n\
MaxOrder = 2\n\
xmu = 0.5\n\
indverbosity = 0\n\
epsmin = 1e-09\n\
\n\
Matrix solver:\n\
KLU\n\
\n\
Tolerances (absolute):\n\
abstol      (current) = 1e-12\n\
chgtol      (charge)  = 1e-14\n\
vntol       (voltage) = 1e-06\n\
pivtol      (pivot)   = 1e-13\n\
\n\
Tolerances (relative):\n\
reltol      (current) = 1e-05\n\
pivrel      (pivot)   = 0.001\n\
\n\
Iteration limits:\n\
itl1 (DC iterations) = 100\n\
itl2 (DC transfer curve iterations) = 50\n\
itl4 (transient iterations) = 10\n\
gminsteps = 0\n\
srcsteps = 0\n\
\n\
Truncation error correction, charge based, is selected:\n\
trtol = 7.000000\n\
\n\
Conductances:\n\
gmin     (devices)  = 1e-12\n\
diaggmin (stepping) = 1e-12\n\
gshunt = 0\n\
cshunt = 0\n\
delmin = 1e-15\n\
\n\
Default parameters for MOS devices\n\
Default M: 1.000000\n\
Default L: 0.000000\n\
Default W: 0.000000\n\
Default AD: 0.000000\n\
Default AS: 0.000000\n\
POWERSCOPE_OPTION_DIAGNOSTIC_END\n"
    }

    fn valid_native_diagnostic() -> Vec<u8> {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/ngspice-47-r2-native-diagnostic.txt"
        ))
        .to_vec()
    }

    #[test]
    fn nand_baseline_relative_readback_and_canonical_evidence_are_cell_bound() {
        use crate::cell_current::types::DirectSourceRuntimeSettingsEvidence;
        use crate::cell_current::{parse_inputs, parse_profile, CaseKind, Cell};
        let inputs = parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = parse_profile(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"), &inputs).unwrap();
        let recipe = inputs.native_input_recipe().unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let cases = crate::cell_current::events::cases(&inputs, kind).unwrap();
            for cell in [Cell::Nand2_1, Cell::Inv1] {
                let event = if cell == Cell::Nand2_1 { 2 } else { 0 };
                let case = cases
                    .iter()
                    .find(|c| {
                        c.id().event().get() == event
                            && c.id().slew_index() == 2
                            && c.id().load_index() == 4
                    })
                    .unwrap();
                for level in 0..3 {
                    let relative = if cell == Cell::Nand2_1 { 1e-6 } else { 7.5e-7 };
                    let direct = |value| {
                        DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
                            25.0,
                            recipe.model_selection_process(),
                            recipe.model_selection_id().to_owned(),
                            inputs.ngspice().compatibility_settings().to_vec(),
                            IntegrationMethod::Gear,
                            value,
                            profile.level(level).unwrap().absolute_tolerance_a(),
                            hash('a'),
                            hash('b'),
                        )
                        .unwrap()
                        .with_verified_invocation_context(Some(cell), Some(kind))
                    };
                    let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs,
                        &profile,
                        level as u8,
                        direct(relative),
                    )
                    .unwrap();
                    let invocation = crate::cell_current::deck::render_checked_deck(
                        &inputs, &profile, case, level,
                    )
                    .unwrap()
                    .into_invocation();
                    assert!(RunContext::from_canonical_invocation(
                        invocation, &inputs, &profile, effective
                    )
                    .is_ok());
                    let wrong = if cell == Cell::Nand2_1 { 7.5e-7 } else { 1e-6 };
                    assert!(EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs,
                        &profile,
                        level as u8,
                        direct(wrong)
                    )
                    .is_err());
                    let (charge, voltage, truncation) =
                        crate::cell_current::process::calibration_precision_for_case(
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                            Some(case.id()),
                        )
                        .unwrap()
                        .unwrap();
                    let text = String::from_utf8(valid_option_diagnostic().to_vec())
                        .unwrap()
                        .replace(
                            "chgtol      (charge)  = 1e-14",
                            &format!("chgtol      (charge)  = {charge}"),
                        )
                        .replace(
                            "vntol       (voltage) = 1e-06",
                            &format!("vntol       (voltage) = {voltage}"),
                        )
                        .replace(
                            "reltol      (current) = 1e-05",
                            &format!("reltol      (current) = {relative}"),
                        )
                        .replace("trtol = 7.000000", &format!("trtol = {truncation}"))
                        .replace(
                            "itl4 (transient iterations) = 10\n",
                            "itl4 (transient iterations) = 1000000\n",
                        );
                    parse_option_diagnostic(text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                            Some(case.id()),
                        )
                        .unwrap();
                    let wrong_text = text.replace(
                        &format!("reltol      (current) = {relative}"),
                        &format!("reltol      (current) = {wrong}"),
                    );
                    assert!(parse_option_diagnostic(wrong_text.as_bytes(), b"")
                        .unwrap()
                        .verify_bound_options_for_context(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                            Some(case.id())
                        )
                        .is_err());
                }
            }
        }
    }
}
