//! Immutable, descriptor-anchored storage for cell-current run evidence.
//!
//! The validated report family remains in this module so its private portable
//! serialization boundary stays next to immutable attempt publication.

use serde::Serialize;
use sha2::{Digest, Sha256 as DigestSha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use super::{
    events::validate_invocation_inventory,
    process::AttemptBudget,
    types::{
        CalibrationGrid, CaseId, CaseKind, Error, InvocationInventory, InvocationKey,
        InvocationPhase, Result,
    },
};

#[cfg(test)]
use super::events::invocation_inventory;

/// Maximum size of one ordinary immutable per-invocation artifact.
pub(crate) const MAX_CASE_ARTIFACT_BYTES: usize = 1024 * 1024;

/// Bounded storage for the complete canonical portable report.  It is separate
/// from the per-invocation backstop because calibration binds 6,804 artifacts.
pub(crate) const MAX_SUMMARY_BYTES: usize = 8 * 1024 * 1024;
/// Attempt 37's 6,804-call calibration summary used 5.4 MB, about 790 bytes per
/// call; 37,044 calls extrapolate to about 29 MB. Only the 7 x 7 calibration
/// summary receives this larger bound. Every other summary keeps 8 MiB.
pub(crate) const FINE_GRID_CALIBRATION_SUMMARY_BYTES: usize = 48 * 1024 * 1024;
/// The uneven grid's 102,762 calls extrapolate to about 81 MB.
pub(crate) const UNEVEN_GRID_CALIBRATION_SUMMARY_BYTES: usize = 128 * 1024 * 1024;
/// That run used 87.7 MB, 853 bytes per call; the refined grid's 286,848 calls
/// at that rate are about 245 MB.
pub(crate) const UNEVEN_REFINED_CALIBRATION_SUMMARY_BYTES: usize = 320 * 1024 * 1024;

pub(crate) fn calibration_summary_byte_cap(grid: CalibrationGrid) -> usize {
    match grid {
        CalibrationGrid::Legacy3x3 => MAX_SUMMARY_BYTES,
        CalibrationGrid::UniformSixths7x7 => FINE_GRID_CALIBRATION_SUMMARY_BYTES,
        CalibrationGrid::UnevenFactorTwo => UNEVEN_GRID_CALIBRATION_SUMMARY_BYTES,
        CalibrationGrid::UnevenRefined => UNEVEN_REFINED_CALIBRATION_SUMMARY_BYTES,
    }
}

const ATTEMPT_MARKER_NAME: &str = ".powerscope-attempt-v1";

/// The first durable schema for the complete cell-current report contract.
pub(crate) const REPORT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub(crate) struct EvidenceHash(String);

impl EvidenceHash {
    pub(crate) fn try_new(value: String, field: &str) -> Result<Self> {
        validate_hash(&value, field)?;
        Ok(Self(value))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct MeasuredSourceRevision(String);

impl MeasuredSourceRevision {
    pub(crate) fn try_new(value: String) -> Result<Self> {
        if value.len() != 40
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(evidence_error(
                "measured source revision must be 40 lowercase hexadecimal bytes",
            ));
        }
        Ok(Self(value))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A typed portable value that is deliberately unavailable, rather than zero
/// or a non-finite placeholder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "availability", content = "value", rename_all = "snake_case")]
pub(crate) enum Availability<T> {
    Unavailable,
    Value(T),
}

impl<T> Availability<T> {
    pub(crate) fn unavailable() -> Self {
        Self::Unavailable
    }

    pub(crate) fn value(value: T) -> Self {
        Self::Value(value)
    }

    pub(crate) fn is_available(&self) -> bool {
        matches!(self, Self::Value(_))
    }

    pub(crate) fn as_ref(&self) -> Availability<&T> {
        match self {
            Self::Unavailable => Availability::Unavailable,
            Self::Value(value) => Availability::Value(value),
        }
    }
}

/// The top-level deck identity is derived from every actual invocation deck.
/// It is never a caller-selected preflight or template hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub(crate) enum DeckIdentity {
    InvocationDeckInventory { sha256: EvidenceHash },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReportPhase {
    Readiness,
    Calibration,
    Acceptance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReportOutcome {
    Ready,
    Blocked,
    Pass,
    Fail,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CaseOutcome {
    Pass,
    Fail,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FailureCode {
    None,
    NotRun,
    ReferenceInvalid,
    RuntimeProofMissing,
    ProcessFailed,
    IdentityChanged,
    ResourceExhausted,
    TraceInvalid,
    MetricsUnavailable,
    ModelLimitExceeded,
    ArtifactMismatch,
}

/// Exact, source-audited prerequisites for the Task 5 readiness checkpoint.
/// The enum has no string payload, so raw paths and diagnostic prose cannot
/// enter portable evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReadinessBlockerCode {
    StaleManifest,
    SourceRecipeUnapproved,
    TtModelSectionUnproven,
    ScaleConventionUnproven,
    LibertyLicenseUnproven,
    EffectiveOperatingTemperatureUnproven,
    EffectiveProcessModelSectionUnproven,
    EffectiveIntegrationMethodUnproven,
    EffectiveMaximumTimestepUnproven,
    EffectiveRelativeToleranceUnproven,
    EffectiveAbsoluteToleranceUnproven,
    EffectiveCompatibilityUnproven,
    ResourceExhausted,
    ReferenceRunnerFailed,
    TraceIdentityMismatch,
}

impl ReadinessBlockerCode {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::StaleManifest => "stale_manifest",
            Self::SourceRecipeUnapproved => "source_recipe_unapproved",
            Self::TtModelSectionUnproven => "tt_model_section_unproven",
            Self::ScaleConventionUnproven => "scale_convention_unproven",
            Self::LibertyLicenseUnproven => "liberty_license_unproven",
            Self::EffectiveOperatingTemperatureUnproven => {
                "effective_operating_temperature_unproven"
            }
            Self::EffectiveProcessModelSectionUnproven => {
                "effective_process_model_section_unproven"
            }
            Self::EffectiveIntegrationMethodUnproven => "effective_integration_method_unproven",
            Self::EffectiveMaximumTimestepUnproven => "effective_maximum_timestep_unproven",
            Self::EffectiveRelativeToleranceUnproven => "effective_relative_tolerance_unproven",
            Self::EffectiveAbsoluteToleranceUnproven => "effective_absolute_tolerance_unproven",
            Self::EffectiveCompatibilityUnproven => "effective_compatibility_unproven",
            Self::ResourceExhausted => "resource_exhausted",
            Self::ReferenceRunnerFailed => "reference_runner_failed",
            Self::TraceIdentityMismatch => "trace_identity_mismatch",
        }
    }
}

/// The source-audit record reviewed for this Task 5 checkpoint.  It is a
/// fixed evidence identity, not a user-controlled report value.
pub(crate) const TASK5_SOURCE_AUDIT_SHA256: &str =
    "9332faae6c7d7a818ab4819bead348bc2aa1f1995d9bf65c7b61f0ddb0f71b4e";
/// The complete candidate inventory, including excluded discovery-only files,
/// is separately bound so a partial closure cannot receive this audit.
pub(crate) const TASK5_SOURCE_INVENTORY_SHA256: &str =
    "76e8bd0a6869c76720641c94fad3cac9c621d4799640c91eb3cda2caf7f9f40c";
pub(crate) const TASK5_NATIVE_RECIPE_APPROVED: bool = false;

/// Typed, readiness-only proof of why zero native calls are BLOCKED.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct ReadinessEvidence {
    source_audit_sha256: EvidenceHash,
    source_inventory_sha256: EvidenceHash,
    native_recipe_approved: bool,
    blockers: Vec<ReadinessBlockerCode>,
}

impl ReadinessEvidence {
    pub(crate) fn try_new(
        source_audit_sha256: EvidenceHash,
        blockers: Vec<ReadinessBlockerCode>,
    ) -> Result<Self> {
        if source_audit_sha256.as_str() != TASK5_SOURCE_AUDIT_SHA256 {
            return Err(evidence_error(
                "readiness evidence must bind the exact reviewed Task 5 source-audit hash",
            ));
        }
        if blockers.is_empty() {
            return Err(evidence_error(
                "readiness evidence requires at least one exact blocked prerequisite",
            ));
        }
        if blockers.len() > 15 || blockers.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(evidence_error(
                "readiness blocker codes must be unique and use canonical order",
            ));
        }
        Ok(Self {
            source_audit_sha256,
            source_inventory_sha256: EvidenceHash::try_new(
                TASK5_SOURCE_INVENTORY_SHA256.to_owned(),
                "Task 5 prepared source inventory sha256",
            )?,
            native_recipe_approved: TASK5_NATIVE_RECIPE_APPROVED,
            blockers,
        })
    }

    pub(crate) fn source_audit_sha256(&self) -> &EvidenceHash {
        &self.source_audit_sha256
    }

    pub(crate) fn source_inventory_sha256(&self) -> &EvidenceHash {
        &self.source_inventory_sha256
    }

    pub(crate) fn native_recipe_approved(&self) -> bool {
        self.native_recipe_approved
    }

    pub(crate) fn blockers(&self) -> &[ReadinessBlockerCode] {
        &self.blockers
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TimingClassification {
    /// A reference has no meaningful activity timing under the frozen rule.
    Quiescent,
    /// A reference has a valid activity-time measurement.
    Active,
    /// An active reference did not meet the frozen timing eligibility rule.
    Unresolved,
    /// The phase does not yet make a timing claim.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum InclusiveCheck {
    Unavailable,
    Checked { limit: f64, passes: bool },
}

impl InclusiveCheck {
    pub(crate) fn unavailable() -> Self {
        Self::Unavailable
    }

    pub(crate) fn try_new(value: f64, limit: f64, field: &str) -> Result<Self> {
        validate_finite_nonnegative(value, &format!("{field} value"))?;
        validate_positive_finite(limit, &format!("{field} limit"))?;
        Ok(Self::Checked {
            limit,
            passes: value <= limit,
        })
    }

    fn validate_for(&self, value: &Availability<f64>, field: &str) -> Result<()> {
        match (value, self) {
            (Availability::Unavailable, Self::Unavailable) => Ok(()),
            (Availability::Value(value), Self::Checked { limit, passes }) => {
                validate_finite_nonnegative(*value, &format!("{field} value"))?;
                validate_positive_finite(*limit, &format!("{field} limit"))?;
                if *passes != (*value <= *limit) {
                    return Err(evidence_error(format!(
                        "{field} inclusive check does not match its value and limit"
                    )));
                }
                Ok(())
            }
            (Availability::Unavailable, Self::Checked { .. }) => Err(evidence_error(format!(
                "{field} has a check without an available value"
            ))),
            (Availability::Value(_), Self::Unavailable) => Err(evidence_error(format!(
                "{field} has an available value without an inclusive check"
            ))),
        }
    }

    fn is_passing(&self) -> bool {
        matches!(self, Self::Checked { passes: true, .. })
    }

    fn is_checked(&self) -> bool {
        matches!(self, Self::Checked { .. })
    }
}

/// Raw, typed inputs to the validated per-case metric wrapper.
#[derive(Debug, Clone)]
pub(crate) struct CaseMetricValues {
    pub(crate) total_signed_energy_error_j: Availability<f64>,
    pub(crate) total_signed_energy_error_normalized: Availability<f64>,
    pub(crate) initial_endpoint_error_a: Availability<f64>,
    pub(crate) final_endpoint_error_a: Availability<f64>,
    pub(crate) signed_excess_energy_error_j: Availability<f64>,
    pub(crate) signed_excess_energy_error_normalized: Availability<f64>,
    pub(crate) integrated_absolute_current_error_c: Availability<f64>,
    pub(crate) integrated_absolute_current_error_normalized: Availability<f64>,
    pub(crate) maximum_absolute_current_error_a: Availability<f64>,
    pub(crate) maximum_absolute_current_error_normalized: Availability<f64>,
    pub(crate) t10_error_s: Availability<f64>,
    pub(crate) t50_error_s: Availability<f64>,
    pub(crate) t90_error_s: Availability<f64>,
    pub(crate) peak_current_error_a: Availability<f64>,
    pub(crate) peak_time_error_s: Availability<f64>,
}

impl CaseMetricValues {
    pub(crate) fn unavailable() -> Self {
        Self {
            total_signed_energy_error_j: Availability::unavailable(),
            total_signed_energy_error_normalized: Availability::unavailable(),
            initial_endpoint_error_a: Availability::unavailable(),
            final_endpoint_error_a: Availability::unavailable(),
            signed_excess_energy_error_j: Availability::unavailable(),
            signed_excess_energy_error_normalized: Availability::unavailable(),
            integrated_absolute_current_error_c: Availability::unavailable(),
            integrated_absolute_current_error_normalized: Availability::unavailable(),
            maximum_absolute_current_error_a: Availability::unavailable(),
            maximum_absolute_current_error_normalized: Availability::unavailable(),
            t10_error_s: Availability::unavailable(),
            t50_error_s: Availability::unavailable(),
            t90_error_s: Availability::unavailable(),
            peak_current_error_a: Availability::unavailable(),
            peak_time_error_s: Availability::unavailable(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseMetrics {
    total_signed_energy_error_j: Availability<f64>,
    total_signed_energy_error_normalized: Availability<f64>,
    initial_endpoint_error_a: Availability<f64>,
    final_endpoint_error_a: Availability<f64>,
    signed_excess_energy_error_j: Availability<f64>,
    signed_excess_energy_error_normalized: Availability<f64>,
    integrated_absolute_current_error_c: Availability<f64>,
    integrated_absolute_current_error_normalized: Availability<f64>,
    maximum_absolute_current_error_a: Availability<f64>,
    maximum_absolute_current_error_normalized: Availability<f64>,
    t10_error_s: Availability<f64>,
    t50_error_s: Availability<f64>,
    t90_error_s: Availability<f64>,
    peak_current_error_a: Availability<f64>,
    peak_time_error_s: Availability<f64>,
}

impl CaseMetrics {
    pub(crate) fn try_new(values: CaseMetricValues) -> Result<Self> {
        let metrics = Self {
            total_signed_energy_error_j: values.total_signed_energy_error_j,
            total_signed_energy_error_normalized: values.total_signed_energy_error_normalized,
            initial_endpoint_error_a: values.initial_endpoint_error_a,
            final_endpoint_error_a: values.final_endpoint_error_a,
            signed_excess_energy_error_j: values.signed_excess_energy_error_j,
            signed_excess_energy_error_normalized: values.signed_excess_energy_error_normalized,
            integrated_absolute_current_error_c: values.integrated_absolute_current_error_c,
            integrated_absolute_current_error_normalized: values
                .integrated_absolute_current_error_normalized,
            maximum_absolute_current_error_a: values.maximum_absolute_current_error_a,
            maximum_absolute_current_error_normalized: values
                .maximum_absolute_current_error_normalized,
            t10_error_s: values.t10_error_s,
            t50_error_s: values.t50_error_s,
            t90_error_s: values.t90_error_s,
            peak_current_error_a: values.peak_current_error_a,
            peak_time_error_s: values.peak_time_error_s,
        };
        metrics.validate_values()?;
        Ok(metrics)
    }

    pub(crate) fn unavailable() -> Self {
        Self::try_new(CaseMetricValues::unavailable())
            .expect("the explicit unavailable metric values are valid")
    }

    fn validate_values(&self) -> Result<()> {
        for (field, value) in self.values() {
            validate_available_finite_nonnegative(value, field)?;
        }
        Ok(())
    }

    fn values(&self) -> [(&'static str, &Availability<f64>); 15] {
        [
            (
                "total_signed_energy_error_j",
                &self.total_signed_energy_error_j,
            ),
            (
                "total_signed_energy_error_normalized",
                &self.total_signed_energy_error_normalized,
            ),
            ("initial_endpoint_error_a", &self.initial_endpoint_error_a),
            ("final_endpoint_error_a", &self.final_endpoint_error_a),
            (
                "signed_excess_energy_error_j",
                &self.signed_excess_energy_error_j,
            ),
            (
                "signed_excess_energy_error_normalized",
                &self.signed_excess_energy_error_normalized,
            ),
            (
                "integrated_absolute_current_error_c",
                &self.integrated_absolute_current_error_c,
            ),
            (
                "integrated_absolute_current_error_normalized",
                &self.integrated_absolute_current_error_normalized,
            ),
            (
                "maximum_absolute_current_error_a",
                &self.maximum_absolute_current_error_a,
            ),
            (
                "maximum_absolute_current_error_normalized",
                &self.maximum_absolute_current_error_normalized,
            ),
            ("t10_error_s", &self.t10_error_s),
            ("t50_error_s", &self.t50_error_s),
            ("t90_error_s", &self.t90_error_s),
            ("peak_current_error_a", &self.peak_current_error_a),
            ("peak_time_error_s", &self.peak_time_error_s),
        ]
    }

    fn non_timing_values(&self) -> [(&'static str, &Availability<f64>); 10] {
        [
            (
                "total_signed_energy_error_j",
                &self.total_signed_energy_error_j,
            ),
            (
                "total_signed_energy_error_normalized",
                &self.total_signed_energy_error_normalized,
            ),
            ("initial_endpoint_error_a", &self.initial_endpoint_error_a),
            ("final_endpoint_error_a", &self.final_endpoint_error_a),
            (
                "signed_excess_energy_error_j",
                &self.signed_excess_energy_error_j,
            ),
            (
                "signed_excess_energy_error_normalized",
                &self.signed_excess_energy_error_normalized,
            ),
            (
                "integrated_absolute_current_error_c",
                &self.integrated_absolute_current_error_c,
            ),
            (
                "integrated_absolute_current_error_normalized",
                &self.integrated_absolute_current_error_normalized,
            ),
            (
                "maximum_absolute_current_error_a",
                &self.maximum_absolute_current_error_a,
            ),
            (
                "maximum_absolute_current_error_normalized",
                &self.maximum_absolute_current_error_normalized,
            ),
        ]
    }

    fn timing_values(&self) -> [(&'static str, &Availability<f64>); 3] {
        [
            ("t10_error_s", &self.t10_error_s),
            ("t50_error_s", &self.t50_error_s),
            ("t90_error_s", &self.t90_error_s),
        ]
    }
}

/// Typed inclusive checks corresponding one-to-one with the claim metrics.
#[derive(Debug, Clone)]
pub(crate) struct CaseMetricCheckValues {
    pub(crate) total_signed_energy_error_j: InclusiveCheck,
    pub(crate) total_signed_energy_error_normalized: InclusiveCheck,
    pub(crate) initial_endpoint_error_a: InclusiveCheck,
    pub(crate) final_endpoint_error_a: InclusiveCheck,
    pub(crate) signed_excess_energy_error_j: InclusiveCheck,
    pub(crate) signed_excess_energy_error_normalized: InclusiveCheck,
    pub(crate) integrated_absolute_current_error_c: InclusiveCheck,
    pub(crate) integrated_absolute_current_error_normalized: InclusiveCheck,
    pub(crate) maximum_absolute_current_error_a: InclusiveCheck,
    pub(crate) maximum_absolute_current_error_normalized: InclusiveCheck,
    pub(crate) t10_error_s: InclusiveCheck,
    pub(crate) t50_error_s: InclusiveCheck,
    pub(crate) t90_error_s: InclusiveCheck,
}

impl CaseMetricCheckValues {
    pub(crate) fn unavailable() -> Self {
        Self {
            total_signed_energy_error_j: InclusiveCheck::unavailable(),
            total_signed_energy_error_normalized: InclusiveCheck::unavailable(),
            initial_endpoint_error_a: InclusiveCheck::unavailable(),
            final_endpoint_error_a: InclusiveCheck::unavailable(),
            signed_excess_energy_error_j: InclusiveCheck::unavailable(),
            signed_excess_energy_error_normalized: InclusiveCheck::unavailable(),
            integrated_absolute_current_error_c: InclusiveCheck::unavailable(),
            integrated_absolute_current_error_normalized: InclusiveCheck::unavailable(),
            maximum_absolute_current_error_a: InclusiveCheck::unavailable(),
            maximum_absolute_current_error_normalized: InclusiveCheck::unavailable(),
            t10_error_s: InclusiveCheck::unavailable(),
            t50_error_s: InclusiveCheck::unavailable(),
            t90_error_s: InclusiveCheck::unavailable(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseMetricChecks {
    total_signed_energy_error_j: InclusiveCheck,
    total_signed_energy_error_normalized: InclusiveCheck,
    initial_endpoint_error_a: InclusiveCheck,
    final_endpoint_error_a: InclusiveCheck,
    signed_excess_energy_error_j: InclusiveCheck,
    signed_excess_energy_error_normalized: InclusiveCheck,
    integrated_absolute_current_error_c: InclusiveCheck,
    integrated_absolute_current_error_normalized: InclusiveCheck,
    maximum_absolute_current_error_a: InclusiveCheck,
    maximum_absolute_current_error_normalized: InclusiveCheck,
    t10_error_s: InclusiveCheck,
    t50_error_s: InclusiveCheck,
    t90_error_s: InclusiveCheck,
}

impl CaseMetricChecks {
    pub(crate) fn try_new(values: CaseMetricCheckValues) -> Result<Self> {
        Ok(Self {
            total_signed_energy_error_j: values.total_signed_energy_error_j,
            total_signed_energy_error_normalized: values.total_signed_energy_error_normalized,
            initial_endpoint_error_a: values.initial_endpoint_error_a,
            final_endpoint_error_a: values.final_endpoint_error_a,
            signed_excess_energy_error_j: values.signed_excess_energy_error_j,
            signed_excess_energy_error_normalized: values.signed_excess_energy_error_normalized,
            integrated_absolute_current_error_c: values.integrated_absolute_current_error_c,
            integrated_absolute_current_error_normalized: values
                .integrated_absolute_current_error_normalized,
            maximum_absolute_current_error_a: values.maximum_absolute_current_error_a,
            maximum_absolute_current_error_normalized: values
                .maximum_absolute_current_error_normalized,
            t10_error_s: values.t10_error_s,
            t50_error_s: values.t50_error_s,
            t90_error_s: values.t90_error_s,
        })
    }

    pub(crate) fn unavailable() -> Self {
        Self::try_new(CaseMetricCheckValues::unavailable())
            .expect("the explicit unavailable metric checks are valid")
    }

    fn validate_against(&self, metrics: &CaseMetrics) -> Result<()> {
        for (field, value, check) in self.pairs(metrics) {
            check.validate_for(value, field)?;
        }
        Ok(())
    }

    fn pairs<'a>(
        &'a self,
        metrics: &'a CaseMetrics,
    ) -> [(&'static str, &'a Availability<f64>, &'a InclusiveCheck); 13] {
        [
            (
                "total_signed_energy_error_j",
                &metrics.total_signed_energy_error_j,
                &self.total_signed_energy_error_j,
            ),
            (
                "total_signed_energy_error_normalized",
                &metrics.total_signed_energy_error_normalized,
                &self.total_signed_energy_error_normalized,
            ),
            (
                "initial_endpoint_error_a",
                &metrics.initial_endpoint_error_a,
                &self.initial_endpoint_error_a,
            ),
            (
                "final_endpoint_error_a",
                &metrics.final_endpoint_error_a,
                &self.final_endpoint_error_a,
            ),
            (
                "signed_excess_energy_error_j",
                &metrics.signed_excess_energy_error_j,
                &self.signed_excess_energy_error_j,
            ),
            (
                "signed_excess_energy_error_normalized",
                &metrics.signed_excess_energy_error_normalized,
                &self.signed_excess_energy_error_normalized,
            ),
            (
                "integrated_absolute_current_error_c",
                &metrics.integrated_absolute_current_error_c,
                &self.integrated_absolute_current_error_c,
            ),
            (
                "integrated_absolute_current_error_normalized",
                &metrics.integrated_absolute_current_error_normalized,
                &self.integrated_absolute_current_error_normalized,
            ),
            (
                "maximum_absolute_current_error_a",
                &metrics.maximum_absolute_current_error_a,
                &self.maximum_absolute_current_error_a,
            ),
            (
                "maximum_absolute_current_error_normalized",
                &metrics.maximum_absolute_current_error_normalized,
                &self.maximum_absolute_current_error_normalized,
            ),
            ("t10_error_s", &metrics.t10_error_s, &self.t10_error_s),
            ("t50_error_s", &metrics.t50_error_s, &self.t50_error_s),
            ("t90_error_s", &metrics.t90_error_s, &self.t90_error_s),
        ]
    }

    fn non_timing_pairs<'a>(
        &'a self,
        metrics: &'a CaseMetrics,
    ) -> [(&'static str, &'a Availability<f64>, &'a InclusiveCheck); 10] {
        let pairs = self.pairs(metrics);
        [
            pairs[0], pairs[1], pairs[2], pairs[3], pairs[4], pairs[5], pairs[6], pairs[7],
            pairs[8], pairs[9],
        ]
    }

    fn timing_pairs<'a>(
        &'a self,
        metrics: &'a CaseMetrics,
    ) -> [(&'static str, &'a Availability<f64>, &'a InclusiveCheck); 3] {
        let pairs = self.pairs(metrics);
        [pairs[10], pairs[11], pairs[12]]
    }
}

/// Raw typed input for the full R2 claim-limit record.
#[derive(Debug, Clone)]
pub(crate) struct R2ClaimLimitValues {
    pub(crate) total_signed_energy_error_j: Availability<f64>,
    pub(crate) total_signed_energy_error_normalized: Availability<f64>,
    pub(crate) initial_endpoint_error_a: Availability<f64>,
    pub(crate) final_endpoint_error_a: Availability<f64>,
    pub(crate) signed_excess_energy_error_j: Availability<f64>,
    pub(crate) signed_excess_energy_error_normalized: Availability<f64>,
    pub(crate) integrated_absolute_current_error_c: Availability<f64>,
    pub(crate) integrated_absolute_current_error_normalized: Availability<f64>,
    pub(crate) maximum_absolute_current_error_a: Availability<f64>,
    pub(crate) maximum_absolute_current_error_normalized: Availability<f64>,
    pub(crate) t10_error_s: Availability<f64>,
    pub(crate) t50_error_s: Availability<f64>,
    pub(crate) t90_error_s: Availability<f64>,
    pub(crate) charge_floor_c: Availability<f64>,
    pub(crate) current_floor_a: Availability<f64>,
    pub(crate) timing_noise_floor_c: Availability<f64>,
    pub(crate) baseline_factor: Availability<f64>,
}

impl R2ClaimLimitValues {
    pub(crate) fn unavailable() -> Self {
        Self {
            total_signed_energy_error_j: Availability::unavailable(),
            total_signed_energy_error_normalized: Availability::unavailable(),
            initial_endpoint_error_a: Availability::unavailable(),
            final_endpoint_error_a: Availability::unavailable(),
            signed_excess_energy_error_j: Availability::unavailable(),
            signed_excess_energy_error_normalized: Availability::unavailable(),
            integrated_absolute_current_error_c: Availability::unavailable(),
            integrated_absolute_current_error_normalized: Availability::unavailable(),
            maximum_absolute_current_error_a: Availability::unavailable(),
            maximum_absolute_current_error_normalized: Availability::unavailable(),
            t10_error_s: Availability::unavailable(),
            t50_error_s: Availability::unavailable(),
            t90_error_s: Availability::unavailable(),
            charge_floor_c: Availability::unavailable(),
            current_floor_a: Availability::unavailable(),
            timing_noise_floor_c: Availability::unavailable(),
            baseline_factor: Availability::unavailable(),
        }
    }
}

/// Complete R2 claim-limit record.  Values are unavailable until the later
/// numerical contract freezes them; this report never invents a bound.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct R2ClaimLimits {
    total_signed_energy_error_j: Availability<f64>,
    total_signed_energy_error_normalized: Availability<f64>,
    initial_endpoint_error_a: Availability<f64>,
    final_endpoint_error_a: Availability<f64>,
    signed_excess_energy_error_j: Availability<f64>,
    signed_excess_energy_error_normalized: Availability<f64>,
    integrated_absolute_current_error_c: Availability<f64>,
    integrated_absolute_current_error_normalized: Availability<f64>,
    maximum_absolute_current_error_a: Availability<f64>,
    maximum_absolute_current_error_normalized: Availability<f64>,
    t10_error_s: Availability<f64>,
    t50_error_s: Availability<f64>,
    t90_error_s: Availability<f64>,
    charge_floor_c: Availability<f64>,
    current_floor_a: Availability<f64>,
    timing_noise_floor_c: Availability<f64>,
    baseline_factor: Availability<f64>,
    timing_unresolved_is_invalid: bool,
    quiescent_timing_is_unavailable: bool,
}

impl R2ClaimLimits {
    pub(crate) fn try_new(values: R2ClaimLimitValues) -> Result<Self> {
        let limits = Self {
            total_signed_energy_error_j: values.total_signed_energy_error_j,
            total_signed_energy_error_normalized: values.total_signed_energy_error_normalized,
            initial_endpoint_error_a: values.initial_endpoint_error_a,
            final_endpoint_error_a: values.final_endpoint_error_a,
            signed_excess_energy_error_j: values.signed_excess_energy_error_j,
            signed_excess_energy_error_normalized: values.signed_excess_energy_error_normalized,
            integrated_absolute_current_error_c: values.integrated_absolute_current_error_c,
            integrated_absolute_current_error_normalized: values
                .integrated_absolute_current_error_normalized,
            maximum_absolute_current_error_a: values.maximum_absolute_current_error_a,
            maximum_absolute_current_error_normalized: values
                .maximum_absolute_current_error_normalized,
            t10_error_s: values.t10_error_s,
            t50_error_s: values.t50_error_s,
            t90_error_s: values.t90_error_s,
            charge_floor_c: values.charge_floor_c,
            current_floor_a: values.current_floor_a,
            timing_noise_floor_c: values.timing_noise_floor_c,
            baseline_factor: values.baseline_factor,
            timing_unresolved_is_invalid: true,
            quiescent_timing_is_unavailable: true,
        };
        limits.validate_values()?;
        Ok(limits)
    }

    pub(crate) fn unavailable() -> Self {
        Self::try_new(R2ClaimLimitValues::unavailable())
            .expect("the explicit unavailable R2 claim limits are valid")
    }

    fn values(&self) -> [(&'static str, &Availability<f64>); 17] {
        [
            (
                "total_signed_energy_error_j",
                &self.total_signed_energy_error_j,
            ),
            (
                "total_signed_energy_error_normalized",
                &self.total_signed_energy_error_normalized,
            ),
            ("initial_endpoint_error_a", &self.initial_endpoint_error_a),
            ("final_endpoint_error_a", &self.final_endpoint_error_a),
            (
                "signed_excess_energy_error_j",
                &self.signed_excess_energy_error_j,
            ),
            (
                "signed_excess_energy_error_normalized",
                &self.signed_excess_energy_error_normalized,
            ),
            (
                "integrated_absolute_current_error_c",
                &self.integrated_absolute_current_error_c,
            ),
            (
                "integrated_absolute_current_error_normalized",
                &self.integrated_absolute_current_error_normalized,
            ),
            (
                "maximum_absolute_current_error_a",
                &self.maximum_absolute_current_error_a,
            ),
            (
                "maximum_absolute_current_error_normalized",
                &self.maximum_absolute_current_error_normalized,
            ),
            ("t10_error_s", &self.t10_error_s),
            ("t50_error_s", &self.t50_error_s),
            ("t90_error_s", &self.t90_error_s),
            ("charge_floor_c", &self.charge_floor_c),
            ("current_floor_a", &self.current_floor_a),
            ("timing_noise_floor_c", &self.timing_noise_floor_c),
            ("baseline_factor", &self.baseline_factor),
        ]
    }

    fn validate_values(&self) -> Result<()> {
        for (field, value) in self.values() {
            match value {
                Availability::Unavailable => {}
                Availability::Value(value) => {
                    validate_positive_finite(*value, &format!("R2 claim limit {field}"))?;
                }
            }
        }
        if let Availability::Value(value) = self.baseline_factor {
            if value < 10.0 {
                return Err(evidence_error(
                    "R2 claim baseline_factor must be at least 10 when available",
                ));
            }
        }
        Ok(())
    }

    fn validate_for_phase(&self, phase: ReportPhase) -> Result<()> {
        self.validate_values()?;
        let all_available = self.values().iter().all(|(_, value)| value.is_available());
        let any_available = self.values().iter().any(|(_, value)| value.is_available());
        match phase {
            ReportPhase::Acceptance if !all_available => Err(evidence_error(
                "acceptance report requires every frozen R2 claim limit",
            )),
            ReportPhase::Readiness | ReportPhase::Calibration if any_available => Err(
                evidence_error(
                    "readiness and calibration must keep unfrozen R2 claim limits explicitly unavailable",
                ),
            ),
            _ => Ok(()),
        }
    }
}

/// Raw typed inputs for the report's complete identity binding.
#[derive(Debug, Clone)]
pub(crate) struct ReportIdentityValues {
    pub(crate) input_manifest_sha256: EvidenceHash,
    pub(crate) profile_sha256: EvidenceHash,
    pub(crate) source_snapshot_sha256: EvidenceHash,
    pub(crate) tool_sha256: EvidenceHash,
    pub(crate) model_sha256: Availability<EvidenceHash>,
    pub(crate) acceptance_contract_sha256: Availability<EvidenceHash>,
    pub(crate) approval_sha256: Availability<EvidenceHash>,
    pub(crate) measured_source_revision: MeasuredSourceRevision,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ReportIdentities {
    input_manifest_sha256: EvidenceHash,
    profile_sha256: EvidenceHash,
    source_snapshot_sha256: EvidenceHash,
    #[serde(rename = "deck_sha256")]
    deck_identity: Availability<DeckIdentity>,
    tool_sha256: EvidenceHash,
    model_sha256: Availability<EvidenceHash>,
    acceptance_contract_sha256: Availability<EvidenceHash>,
    approval_sha256: Availability<EvidenceHash>,
    measured_source_revision: MeasuredSourceRevision,
}

impl ReportIdentities {
    pub(crate) fn try_new(values: ReportIdentityValues) -> Result<Self> {
        Ok(Self {
            input_manifest_sha256: values.input_manifest_sha256,
            profile_sha256: values.profile_sha256,
            source_snapshot_sha256: values.source_snapshot_sha256,
            deck_identity: Availability::unavailable(),
            tool_sha256: values.tool_sha256,
            model_sha256: values.model_sha256,
            acceptance_contract_sha256: values.acceptance_contract_sha256,
            approval_sha256: values.approval_sha256,
            measured_source_revision: values.measured_source_revision,
        })
    }

    fn set_deck_identity(&mut self, deck_identity: Availability<DeckIdentity>) {
        self.deck_identity = deck_identity;
    }

    fn validate_for_phase(&self, phase: ReportPhase) -> Result<()> {
        let model_available = self.model_sha256.is_available();
        let acceptance_values = [
            self.acceptance_contract_sha256.is_available(),
            self.approval_sha256.is_available(),
        ];
        let acceptance_values_present = acceptance_values.iter().all(|present| *present);
        let any_acceptance_value = acceptance_values.iter().any(|present| *present);
        match phase {
            ReportPhase::Readiness if model_available || any_acceptance_value => Err(evidence_error(
                "readiness must not claim model, contract, or approval identities",
            )),
            ReportPhase::Calibration if !model_available || any_acceptance_value => {
                Err(evidence_error(
                    "calibration requires its model identity and must not claim contract or approval identities",
                ))
            }
            ReportPhase::Acceptance if !model_available || !acceptance_values_present => {
                Err(evidence_error(
                    "acceptance report requires model, contract, and approval identities",
                ))
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub(crate) struct ArtifactPath(String);

impl ArtifactPath {
    pub(crate) fn try_new(value: String) -> Result<Self> {
        validate_portable_artifact_path(&value, false)?;
        Ok(Self(value))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn as_path(&self) -> &Path {
        Path::new(&self.0)
    }
}

fn invocation_phase(phase: ReportPhase) -> InvocationPhase {
    match phase {
        ReportPhase::Readiness => InvocationPhase::Readiness,
        ReportPhase::Calibration => InvocationPhase::Calibration,
        ReportPhase::Acceptance => InvocationPhase::Acceptance,
    }
}

fn canonical_inventory_for_report(
    phase: ReportPhase,
    inventory: &InvocationInventory,
) -> Result<InvocationInventory> {
    let invocation_phase = invocation_phase(phase);
    if inventory.phase() != invocation_phase {
        return Err(evidence_error(
            "report phase does not match its Task 2 invocation inventory",
        ));
    }
    validate_invocation_inventory(invocation_phase, inventory.keys()).map_err(|error| {
        evidence_error(format!(
            "report invocation inventory is not canonical: {error}"
        ))
    })
}

fn primary_case_kind(phase: ReportPhase) -> CaseKind {
    match phase {
        ReportPhase::Readiness | ReportPhase::Calibration => CaseKind::Calibration,
        ReportPhase::Acceptance => CaseKind::HeldOut,
    }
}

fn expected_primary_case_count(phase: ReportPhase, inventory: &InvocationInventory) -> usize {
    match phase {
        ReportPhase::Readiness => 84,
        ReportPhase::Calibration => inventory
            .calibration_grid()
            .unwrap_or(CalibrationGrid::Legacy3x3)
            .calibration_conditions(),
        ReportPhase::Acceptance => 336,
    }
}

fn invocation_case_id(key: &InvocationKey) -> Result<CaseId> {
    CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index()).map_err(|error| {
        evidence_error(format!("canonical invocation case ID is invalid: {error}"))
    })
}

fn canonical_primary_case_ids(
    phase: ReportPhase,
    inventory: &InvocationInventory,
) -> Result<Vec<CaseId>> {
    let primary_kind = primary_case_kind(phase);
    let mut case_ids = Vec::with_capacity(expected_primary_case_count(phase, inventory));
    for key in inventory.keys() {
        if key.kind() == primary_kind && key.level() == 0 {
            case_ids.push(invocation_case_id(key)?);
        }
    }
    if case_ids.len() != expected_primary_case_count(phase, inventory)
        || case_ids.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(evidence_error(
            "canonical invocation inventory does not contain the exact ordered primary case inventory",
        ));
    }
    Ok(case_ids)
}

fn case_kind_segment(kind: CaseKind) -> &'static str {
    match kind {
        CaseKind::Calibration => "calibration",
        CaseKind::HeldOut => "held_out",
        CaseKind::CalibrationInitialControl => "calibration_initial_control",
        CaseKind::CalibrationFinalControl => "calibration_final_control",
        CaseKind::HeldOutInitialControl => "held_out_initial_control",
        CaseKind::HeldOutFinalControl => "held_out_final_control",
        CaseKind::Pilot => "pilot",
        CaseKind::PilotInitialControl => "pilot_initial_control",
        CaseKind::PilotFinalControl => "pilot_final_control",
    }
}

fn phase_segment(phase: ReportPhase) -> &'static str {
    match phase {
        ReportPhase::Readiness => "readiness",
        ReportPhase::Calibration => "calibration",
        ReportPhase::Acceptance => "acceptance",
    }
}

fn canonical_invocation_artifact_path(
    phase: ReportPhase,
    key: &InvocationKey,
) -> Result<ArtifactPath> {
    ArtifactPath::try_new(format!(
        "invocations/{}/event-{:02}-{}-slew-{}-load-{}/level-{}.json",
        phase_segment(phase),
        key.event().get(),
        case_kind_segment(key.kind()),
        key.slew_index(),
        key.load_index(),
        key.level(),
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum InvocationArtifactState {
    Launched,
    Unrun,
}

/// Inputs bound to one canonical invocation artifact.  The caller supplies
/// only an artifact hash and the exact deck hash that actually reached a
/// launch; `RunReport` derives its top-level inventory identity from these
/// ordered records.
#[derive(Debug, Clone)]
pub(crate) struct InvocationArtifactEvidence {
    artifact_sha256: Availability<EvidenceHash>,
    deck_sha256: Availability<EvidenceHash>,
    state: InvocationArtifactState,
}

impl InvocationArtifactEvidence {
    pub(crate) fn launched(artifact_sha256: EvidenceHash, deck_sha256: EvidenceHash) -> Self {
        Self {
            artifact_sha256: Availability::value(artifact_sha256),
            deck_sha256: Availability::value(deck_sha256),
            state: InvocationArtifactState::Launched,
        }
    }

    pub(crate) fn unrun() -> Self {
        Self {
            artifact_sha256: Availability::unavailable(),
            deck_sha256: Availability::unavailable(),
            state: InvocationArtifactState::Unrun,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ExpectedInvocationArtifact {
    case_id: CaseId,
    level: u8,
    artifact_path: ArtifactPath,
    artifact_sha256: Availability<EvidenceHash>,
    deck_sha256: Availability<EvidenceHash>,
    state: InvocationArtifactState,
}

impl ExpectedInvocationArtifact {
    fn from_canonical(
        phase: ReportPhase,
        key: &InvocationKey,
        evidence: InvocationArtifactEvidence,
    ) -> Result<Self> {
        let case_id = invocation_case_id(key)?;
        let artifact_path = canonical_invocation_artifact_path(phase, key)?;
        if artifact_path.as_str() == "summary.json" {
            return Err(evidence_error(
                "an invocation artifact must not use the reserved summary path",
            ));
        }
        Ok(Self {
            case_id,
            level: key.level(),
            artifact_path,
            artifact_sha256: evidence.artifact_sha256,
            deck_sha256: evidence.deck_sha256,
            state: evidence.state,
        })
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn level(&self) -> u8 {
        self.level
    }

    pub(crate) fn artifact_path(&self) -> &ArtifactPath {
        &self.artifact_path
    }

    fn launched_artifact_sha256(&self) -> Result<&EvidenceHash> {
        match (&self.state, &self.artifact_sha256) {
            (InvocationArtifactState::Launched, Availability::Value(hash)) => Ok(hash),
            _ => Err(evidence_error(
                "an unrun invocation artifact has no published artifact hash",
            )),
        }
    }

    fn validate_shape(&self) -> Result<()> {
        match (self.state, &self.artifact_sha256, &self.deck_sha256) {
            (InvocationArtifactState::Launched, Availability::Value(_), Availability::Value(_))
            | (
                InvocationArtifactState::Unrun,
                Availability::Unavailable,
                Availability::Unavailable,
            ) => Ok(()),
            (InvocationArtifactState::Launched, Availability::Unavailable, _) => Err(
                evidence_error("a launched invocation artifact requires its exact artifact hash"),
            ),
            (InvocationArtifactState::Launched, _, Availability::Unavailable) => Err(
                evidence_error("a launched invocation artifact requires its exact deck hash"),
            ),
            (InvocationArtifactState::Unrun, Availability::Value(_), _) => Err(evidence_error(
                "an unrun invocation artifact must keep its artifact hash explicitly unavailable",
            )),
            (InvocationArtifactState::Unrun, _, Availability::Value(_)) => Err(evidence_error(
                "an unrun invocation artifact must keep its deck hash explicitly unavailable",
            )),
        }
    }
}

#[derive(Serialize)]
struct InvocationDeckBinding<'a> {
    case_id: &'a CaseId,
    level: u8,
    state: InvocationArtifactState,
    deck_sha256: Availability<&'a EvidenceHash>,
}

fn derive_deck_identity(
    artifacts: &[ExpectedInvocationArtifact],
) -> Result<Availability<DeckIdentity>> {
    for artifact in artifacts {
        artifact.validate_shape()?;
    }
    if artifacts
        .iter()
        .all(|artifact| artifact.state == InvocationArtifactState::Unrun)
    {
        return Ok(Availability::unavailable());
    }
    let bindings = artifacts
        .iter()
        .map(|artifact| InvocationDeckBinding {
            case_id: &artifact.case_id,
            level: artifact.level,
            state: artifact.state,
            deck_sha256: artifact.deck_sha256.as_ref(),
        })
        .collect::<Vec<_>>();
    let bytes = serde_json::to_vec(&bindings).map_err(|error| {
        evidence_error(format!(
            "invocation deck identity serialization failed: {error}"
        ))
    })?;
    Ok(Availability::value(DeckIdentity::InvocationDeckInventory {
        sha256: evidence_sha256(&bytes),
    }))
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseResult {
    case_id: CaseId,
    valid_reference: bool,
    outcome: CaseOutcome,
    failure_code: FailureCode,
    metrics: CaseMetrics,
    checks: CaseMetricChecks,
    timing: TimingClassification,
    raw_sha256: Availability<EvidenceHash>,
    prediction_sha256: Availability<EvidenceHash>,
}

impl CaseResult {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        case_id: CaseId,
        valid_reference: bool,
        outcome: CaseOutcome,
        failure_code: FailureCode,
        metrics: CaseMetrics,
        checks: CaseMetricChecks,
        timing: TimingClassification,
        raw_sha256: Availability<EvidenceHash>,
        prediction_sha256: Availability<EvidenceHash>,
    ) -> Result<Self> {
        let result = Self {
            case_id,
            valid_reference,
            outcome,
            failure_code,
            metrics,
            checks,
            timing,
            raw_sha256,
            prediction_sha256,
        };
        result.validate_shape()?;
        Ok(result)
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn outcome(&self) -> CaseOutcome {
        self.outcome
    }

    pub(crate) fn failure_code(&self) -> FailureCode {
        self.failure_code
    }

    pub(crate) fn with_prediction_hash(mut self, hash: EvidenceHash) -> Self {
        self.prediction_sha256 = Availability::value(hash);
        self
    }

    fn validate_shape(&self) -> Result<()> {
        self.metrics.validate_values()?;
        self.checks.validate_against(&self.metrics)?;
        match self.failure_code {
            FailureCode::None if self.valid_reference && self.outcome == CaseOutcome::Pass => {}
            FailureCode::ModelLimitExceeded
                if self.valid_reference && self.outcome == CaseOutcome::Fail => {}
            FailureCode::ReferenceInvalid
                if !self.valid_reference
                    && self.outcome == CaseOutcome::Invalid
                    && self.timing == TimingClassification::Unavailable => {}
            FailureCode::MetricsUnavailable
                if self.valid_reference && self.outcome == CaseOutcome::Invalid => {}
            FailureCode::NotRun
            | FailureCode::RuntimeProofMissing
            | FailureCode::ProcessFailed
            | FailureCode::IdentityChanged
            | FailureCode::ResourceExhausted
            | FailureCode::TraceInvalid
            | FailureCode::ArtifactMismatch
                if !self.valid_reference
                    && self.outcome == CaseOutcome::Invalid
                    && self.timing == TimingClassification::Unavailable => {}
            FailureCode::None => {
                return Err(evidence_error(
                    "failure code none is valid only for a valid-reference pass",
                ));
            }
            FailureCode::ModelLimitExceeded => {
                return Err(evidence_error(
                    "model_limit_exceeded is valid only for a valid-reference fail",
                ));
            }
            FailureCode::ReferenceInvalid => {
                return Err(evidence_error(
                    "reference_invalid is valid only for an invalid-reference invalid case with unavailable timing",
                ));
            }
            FailureCode::MetricsUnavailable => {
                return Err(evidence_error(
                    "metrics_unavailable is valid only for a valid-reference invalid case",
                ));
            }
            _ => {
                return Err(evidence_error(
                    "operational failure codes are valid only for invalid-reference invalid cases with unavailable timing",
                ));
            }
        }
        if self.timing == TimingClassification::Unresolved
            && !(self.failure_code == FailureCode::MetricsUnavailable
                && self.valid_reference
                && self.outcome == CaseOutcome::Invalid)
        {
            return Err(evidence_error(
                "unresolved timing requires a valid-reference invalid case with metrics_unavailable",
            ));
        }
        if !self.valid_reference && self.timing != TimingClassification::Unavailable {
            return Err(evidence_error(
                "a case without a valid reference must keep timing explicitly unavailable",
            ));
        }
        Ok(())
    }

    fn validate_for_phase(&self, phase: ReportPhase) -> Result<()> {
        self.validate_shape()?;
        if self.valid_reference && !self.raw_sha256.is_available() {
            return Err(evidence_error(
                "a valid-reference case requires an available raw evidence hash",
            ));
        }
        match phase {
            ReportPhase::Readiness | ReportPhase::Calibration => {
                if self.prediction_sha256.is_available() {
                    return Err(evidence_error(
                        "readiness and calibration cases must not claim a prediction hash",
                    ));
                }
            }
            ReportPhase::Acceptance => {
                if self.valid_reference
                    && self.outcome != CaseOutcome::Invalid
                    && (!self.raw_sha256.is_available() || !self.prediction_sha256.is_available())
                {
                    return Err(evidence_error(
                        "a valid acceptance comparison requires raw and prediction hashes",
                    ));
                }
                if matches!(self.outcome, CaseOutcome::Pass | CaseOutcome::Fail) {
                    self.require_complete_acceptance_checks()?;
                    if self.outcome == CaseOutcome::Pass && !self.all_required_checks_pass() {
                        return Err(evidence_error(
                            "an acceptance pass requires every applicable inclusive check to pass",
                        ));
                    }
                    if self.outcome == CaseOutcome::Fail && self.all_required_checks_pass() {
                        return Err(evidence_error(
                            "an acceptance failure requires an applicable failed inclusive check",
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    fn require_complete_acceptance_checks(&self) -> Result<()> {
        for (field, value, check) in self.checks.non_timing_pairs(&self.metrics) {
            if !value.is_available() || !check.is_checked() {
                return Err(evidence_error(format!(
                    "acceptance case requires {field} and its inclusive check"
                )));
            }
        }
        match self.timing {
            TimingClassification::Active => {
                for (field, value, check) in self.checks.timing_pairs(&self.metrics) {
                    if !value.is_available() || !check.is_checked() {
                        return Err(evidence_error(format!(
                            "active acceptance case requires {field} and its inclusive check"
                        )));
                    }
                }
            }
            TimingClassification::Quiescent => {
                for (field, value, check) in self.checks.timing_pairs(&self.metrics) {
                    if value.is_available() || check.is_checked() {
                        return Err(evidence_error(format!(
                            "quiescent acceptance case must keep {field} explicitly unavailable"
                        )));
                    }
                }
            }
            TimingClassification::Unresolved | TimingClassification::Unavailable => {
                return Err(evidence_error(
                    "a completed acceptance comparison requires active or quiescent timing",
                ));
            }
        }
        Ok(())
    }

    fn all_required_checks_pass(&self) -> bool {
        self.checks
            .non_timing_pairs(&self.metrics)
            .iter()
            .all(|(_, _, check)| check.is_passing())
            && match self.timing {
                TimingClassification::Active => self
                    .checks
                    .timing_pairs(&self.metrics)
                    .iter()
                    .all(|(_, _, check)| check.is_passing()),
                TimingClassification::Quiescent => true,
                TimingClassification::Unresolved | TimingClassification::Unavailable => false,
            }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct DiagnosticGroup {
    failure_code: FailureCode,
    case_ids: Vec<CaseId>,
}

impl DiagnosticGroup {
    pub(crate) fn try_new(failure_code: FailureCode, case_ids: Vec<CaseId>) -> Result<Self> {
        if failure_code == FailureCode::None {
            return Err(evidence_error("diagnostic groups must use a failure code"));
        }
        if case_ids.is_empty() {
            return Err(evidence_error("diagnostic groups must not be empty"));
        }
        if case_ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(evidence_error(
                "diagnostic group case IDs must be unique and strictly ordered",
            ));
        }
        Ok(Self {
            failure_code,
            case_ids,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct RunReport {
    format_version: u32,
    phase: ReportPhase,
    outcome: ReportOutcome,
    launched_invocation_count: u64,
    identities: ReportIdentities,
    #[serde(skip)]
    inventory: InvocationInventory,
    expected_cases: Vec<CaseId>,
    expected_invocation_artifacts: Vec<ExpectedInvocationArtifact>,
    cases: Vec<CaseResult>,
    diagnostics: Vec<DiagnosticGroup>,
    readiness: Availability<ReadinessEvidence>,
    claim_limits: R2ClaimLimits,
    #[serde(skip)]
    raw_diagnostics: Vec<RawDiagnostic>,
    #[serde(skip)]
    force_serialization_failure: bool,
}

#[derive(Debug, Clone)]
struct RawDiagnostic {
    message: String,
}

/// Exact, bounded portable bytes that Task 5 must reserve before publication.
/// The prefix remains invalid JSON until the durable trailer append.
#[derive(Debug)]
pub(crate) struct PreparedSummary {
    prefix: Vec<u8>,
    trailer: Vec<u8>,
    complete: Vec<u8>,
}

impl PreparedSummary {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.complete
    }

    pub(crate) fn len(&self) -> usize {
        self.complete.len()
    }

    pub(crate) fn reserve(&self, budget: &mut AttemptBudget) -> Result<()> {
        let bytes = u64::try_from(self.len())
            .map_err(|_| evidence_error("prepared summary length overflows the attempt budget"))?;
        budget.reserve_summary(bytes)
    }
}

impl RunReport {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        format_version: u32,
        phase: ReportPhase,
        outcome: ReportOutcome,
        launched_invocation_count: u64,
        identities: ReportIdentities,
        readiness: Availability<ReadinessEvidence>,
        inventory: &InvocationInventory,
        artifact_evidence: Vec<InvocationArtifactEvidence>,
        cases: Vec<CaseResult>,
        diagnostics: Vec<DiagnosticGroup>,
        claim_limits: R2ClaimLimits,
        raw_diagnostics: Vec<String>,
    ) -> Result<Self> {
        let inventory = canonical_inventory_for_report(phase, inventory)?;
        // Only each finer grid's exact manifest may bind its inventory.
        let manifest = identities.input_manifest_sha256.as_str();
        let manifest_grid = if manifest
            == crate::cell_current::process::CALIBRATION_FINE_GRID_R2_INPUT_SHA256
        {
            CalibrationGrid::UniformSixths7x7
        } else if manifest == crate::cell_current::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256
        {
            CalibrationGrid::UnevenFactorTwo
        } else if manifest
            == crate::cell_current::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256
        {
            CalibrationGrid::UnevenRefined
        } else {
            CalibrationGrid::Legacy3x3
        };
        if phase == ReportPhase::Calibration && inventory.calibration_grid() != Some(manifest_grid)
        {
            return Err(evidence_error(
                "calibration report inventory grid does not match its input manifest",
            ));
        }
        let expected_cases = canonical_primary_case_ids(phase, &inventory)?;
        if artifact_evidence.len() != inventory.keys().len() {
            return Err(evidence_error(
                "report requires one artifact hash for every canonical invocation, in canonical order",
            ));
        }
        let expected_invocation_artifacts = inventory
            .keys()
            .iter()
            .zip(artifact_evidence)
            .map(|(key, evidence)| ExpectedInvocationArtifact::from_canonical(phase, key, evidence))
            .collect::<Result<Vec<_>>>()?;
        let mut identities = identities;
        identities.set_deck_identity(derive_deck_identity(&expected_invocation_artifacts)?);
        let report = Self {
            format_version,
            phase,
            outcome,
            launched_invocation_count,
            identities,
            inventory,
            expected_cases,
            expected_invocation_artifacts,
            cases,
            diagnostics,
            readiness,
            claim_limits,
            raw_diagnostics: raw_diagnostics
                .into_iter()
                .map(|message| RawDiagnostic { message })
                .collect(),
            force_serialization_failure: false,
        };
        report.validate()?;
        Ok(report)
    }

    pub(crate) fn format_version(&self) -> u32 {
        self.format_version
    }

    pub(crate) fn phase(&self) -> ReportPhase {
        self.phase
    }

    pub(crate) fn outcome(&self) -> ReportOutcome {
        self.outcome
    }

    pub(crate) fn launched_invocation_count(&self) -> u64 {
        self.launched_invocation_count
    }

    pub(crate) fn cases(&self) -> &[CaseResult] {
        &self.cases
    }

    pub(crate) fn expected_cases(&self) -> &[CaseId] {
        &self.expected_cases
    }

    pub(crate) fn expected_invocation_artifacts(&self) -> &[ExpectedInvocationArtifact] {
        &self.expected_invocation_artifacts
    }

    pub(crate) fn claim_limits(&self) -> &R2ClaimLimits {
        &self.claim_limits
    }

    /// Prepare exact portable summary bytes before any attempt storage is
    /// reserved or publication begins.
    pub(crate) fn prepare_summary(&self) -> Result<PreparedSummary> {
        self.validate()?;
        if self.force_serialization_failure {
            return Err(evidence_error("portable report serialization failed"));
        }
        encode_prepared_summary(self)
    }

    fn validate(&self) -> Result<()> {
        if self.format_version != REPORT_FORMAT_VERSION {
            return Err(evidence_error(format!(
                "portable report format_version must be {REPORT_FORMAT_VERSION}"
            )));
        }
        self.identities.validate_for_phase(self.phase)?;
        self.claim_limits.validate_for_phase(self.phase)?;
        self.validate_expected_cases()?;
        self.validate_cases()?;
        self.validate_diagnostics()?;
        self.validate_deck_identity()?;
        self.validate_readiness_evidence()?;
        let derived = self.derive_outcome();
        if self.outcome != derived {
            return Err(evidence_error(format!(
                "portable report outcome does not match its case results: expected {derived:?}"
            )));
        }

        // The original diagnostic text remains local only.  Retaining it here
        // prevents a future refactor from silently dropping the audit record.
        let _private_diagnostic_bytes = self
            .raw_diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.len())
            .sum::<usize>();
        Ok(())
    }

    fn validate_expected_cases(&self) -> Result<()> {
        let inventory = canonical_inventory_for_report(self.phase, &self.inventory)?;
        let expected_ids = canonical_primary_case_ids(self.phase, &inventory)?;
        if self.expected_cases.len() != expected_ids.len() {
            return Err(evidence_error(
                "portable report must contain the complete canonical case inventory",
            ));
        }
        if self.expected_cases != expected_ids {
            return Err(evidence_error(
                "report expected case IDs must use the canonical Task 2 primary case inventory",
            ));
        }
        if self.expected_invocation_artifacts.len() != inventory.keys().len() {
            return Err(evidence_error(
                "portable report must contain every canonical invocation artifact",
            ));
        }
        let mut paths = BTreeSet::new();
        for (expected, key) in self
            .expected_invocation_artifacts
            .iter()
            .zip(inventory.keys())
        {
            let expected_id = invocation_case_id(key)?;
            if expected.case_id != expected_id || expected.level != key.level() {
                return Err(evidence_error(
                    "report invocation artifact IDs must use the canonical Task 2 inventory",
                ));
            }
            let canonical_path = canonical_invocation_artifact_path(self.phase, key)?;
            if expected.artifact_path != canonical_path {
                return Err(evidence_error(
                    "report invocation artifact paths must use the canonical portable spelling",
                ));
            }
            if !paths.insert(expected.artifact_path.clone()) {
                return Err(evidence_error(
                    "expected invocation artifact paths must be unique",
                ));
            }
            validate_portable_artifact_path(expected.artifact_path.as_str(), false)?;
            expected.validate_shape()?;
        }
        Ok(())
    }

    fn validate_cases(&self) -> Result<()> {
        if self.cases.len() != self.expected_cases.len() {
            return Err(evidence_error(
                "portable report case rows must exactly match the expected inventory",
            ));
        }
        for (expected, case) in self.expected_cases.iter().zip(&self.cases) {
            if case.case_id != *expected {
                return Err(evidence_error(
                    "portable report case rows must exactly match the expected inventory",
                ));
            }
            case.validate_for_phase(self.phase)?;
        }
        Ok(())
    }

    fn validate_diagnostics(&self) -> Result<()> {
        let mut expected = BTreeMap::<FailureCode, BTreeSet<CaseId>>::new();
        for case in &self.cases {
            if case.failure_code != FailureCode::None {
                expected
                    .entry(case.failure_code)
                    .or_default()
                    .insert(case.case_id.clone());
            }
        }
        let mut actual = BTreeMap::<FailureCode, BTreeSet<CaseId>>::new();
        let mut previous_code = None;
        for group in &self.diagnostics {
            if let Some(previous) = previous_code {
                if group.failure_code <= previous {
                    return Err(evidence_error(
                        "diagnostic groups must use unique, strictly ordered failure codes",
                    ));
                }
            }
            previous_code = Some(group.failure_code);
            let ids = actual.entry(group.failure_code).or_default();
            for case_id in &group.case_ids {
                if !ids.insert(case_id.clone()) {
                    return Err(evidence_error(
                        "diagnostic groups must not repeat a case ID",
                    ));
                }
            }
        }
        if actual != expected {
            return Err(evidence_error(
                "grouped diagnostic codes do not exactly match case failure codes",
            ));
        }
        Ok(())
    }

    fn validate_deck_identity(&self) -> Result<()> {
        let launched = self
            .expected_invocation_artifacts
            .iter()
            .filter(|artifact| artifact.state == InvocationArtifactState::Launched)
            .count();
        let launched = u64::try_from(launched)
            .map_err(|_| evidence_error("launched invocation count overflows u64"))?;
        if self.launched_invocation_count != launched {
            return Err(evidence_error(
                "report launched invocation count does not match its invocation artifacts",
            ));
        }
        let derived = derive_deck_identity(&self.expected_invocation_artifacts)?;
        if self.identities.deck_identity != derived {
            return Err(evidence_error(
                "report deck identity is not derived from its invocation deck artifacts",
            ));
        }
        if self.launched_invocation_count == 0 {
            if self.phase != ReportPhase::Readiness || self.outcome != ReportOutcome::Blocked {
                return Err(evidence_error(
                    "an unavailable deck identity is valid only for a zero-call blocked readiness report",
                ));
            }
            if self.cases.iter().any(|case| {
                case.valid_reference
                    || case.outcome != CaseOutcome::Invalid
                    || !matches!(
                        case.failure_code,
                        FailureCode::NotRun | FailureCode::RuntimeProofMissing
                    )
            }) {
                return Err(evidence_error(
                    "a zero-call blocked readiness report requires every case to be explicitly unrun",
                ));
            }
            return Ok(());
        }
        if !self.identities.deck_identity.is_available() {
            return Err(evidence_error(
                "a report with launched invocations requires a derived invocation deck identity",
            ));
        }
        if self.outcome == ReportOutcome::Ready
            && self.launched_invocation_count
                != u64::try_from(self.inventory.keys().len()).map_err(|_| {
                    evidence_error("canonical invocation inventory length overflows u64")
                })?
        {
            return Err(evidence_error(
                "a READY report requires every canonical invocation to have launched",
            ));
        }
        Ok(())
    }

    fn validate_readiness_evidence(&self) -> Result<()> {
        match (
            self.phase,
            self.outcome,
            self.launched_invocation_count,
            &self.readiness,
        ) {
            (ReportPhase::Readiness, ReportOutcome::Blocked, 0, Availability::Value(readiness)) => {
                if self
                    .cases
                    .iter()
                    .any(|case| case.failure_code != FailureCode::RuntimeProofMissing)
                {
                    return Err(evidence_error(
                        "zero-call readiness blockers require runtime_proof_missing for every unrun case",
                    ));
                }
                if self.diagnostics.len() != 1
                    || self.diagnostics[0].failure_code != FailureCode::RuntimeProofMissing
                {
                    return Err(evidence_error(
                        "zero-call readiness blockers require one runtime_proof_missing diagnostic group",
                    ));
                }
                // `try_new` validates the exact hash and canonical enum order;
                // retain this reference so no later field rewrite is ignored.
                let _ = readiness.source_audit_sha256();
                Ok(())
            }
            (ReportPhase::Readiness, ReportOutcome::Blocked, 0, Availability::Unavailable) => {
                Err(evidence_error(
                    "zero-call blocked readiness requires exact typed readiness evidence",
                ))
            }
            (ReportPhase::Readiness, ReportOutcome::Blocked, _, Availability::Unavailable) => {
                Ok(())
            }
            (ReportPhase::Readiness, ReportOutcome::Blocked, _, Availability::Value(_)) => {
                Err(evidence_error(
                    "typed source-audit readiness evidence is valid only before any native launch",
                ))
            }
            (ReportPhase::Readiness, ReportOutcome::Ready, _, Availability::Unavailable) => Ok(()),
            (ReportPhase::Readiness, ReportOutcome::Ready, _, Availability::Value(_)) => {
                Err(evidence_error(
                    "READY readiness reports must keep blocked prerequisites unavailable",
                ))
            }
            (
                ReportPhase::Calibration | ReportPhase::Acceptance,
                _,
                _,
                Availability::Unavailable,
            ) => Ok(()),
            (ReportPhase::Calibration | ReportPhase::Acceptance, _, _, Availability::Value(_)) => {
                Err(evidence_error(
                    "typed readiness evidence is unavailable outside the readiness phase",
                ))
            }
            (ReportPhase::Readiness, _, _, _) => Err(evidence_error(
                "readiness reports must use READY or BLOCKED outcomes",
            )),
        }
    }

    fn derive_outcome(&self) -> ReportOutcome {
        match self.phase {
            ReportPhase::Readiness => {
                if self
                    .cases
                    .iter()
                    .all(|case| case.valid_reference && case.outcome == CaseOutcome::Pass)
                {
                    ReportOutcome::Ready
                } else {
                    ReportOutcome::Blocked
                }
            }
            ReportPhase::Calibration | ReportPhase::Acceptance => {
                if self
                    .cases
                    .iter()
                    .any(|case| !case.valid_reference || case.outcome == CaseOutcome::Invalid)
                {
                    ReportOutcome::Invalid
                } else if self
                    .cases
                    .iter()
                    .any(|case| case.outcome == CaseOutcome::Fail)
                {
                    ReportOutcome::Fail
                } else {
                    ReportOutcome::Pass
                }
            }
        }
    }

    fn artifact_bindings(&self) -> BTreeMap<String, EvidenceHash> {
        self.expected_invocation_artifacts
            .iter()
            .filter_map(
                |expected| match (&expected.state, &expected.artifact_sha256) {
                    (InvocationArtifactState::Launched, Availability::Value(hash)) => {
                        Some((expected.artifact_path.as_str().to_owned(), hash.clone()))
                    }
                    _ => None,
                },
            )
            .collect()
    }

    #[cfg(test)]
    fn valid_for_test() -> Self {
        let inventory = invocation_inventory(InvocationPhase::Readiness)
            .expect("synthetic canonical readiness inventory is available");
        let case_ids = canonical_primary_case_ids(ReportPhase::Readiness, &inventory)
            .expect("synthetic canonical readiness case IDs are available");
        let artifact_evidence = vec![InvocationArtifactEvidence::unrun(); inventory.keys().len()];
        let cases = case_ids
            .iter()
            .cloned()
            .map(|case_id| {
                CaseResult::try_new(
                    case_id,
                    false,
                    CaseOutcome::Invalid,
                    FailureCode::RuntimeProofMissing,
                    CaseMetrics::unavailable(),
                    CaseMetricChecks::unavailable(),
                    TimingClassification::Unavailable,
                    Availability::unavailable(),
                    Availability::unavailable(),
                )
                .expect("synthetic invalid test case is valid")
            })
            .collect::<Vec<_>>();
        let readiness = Availability::value(
            ReadinessEvidence::try_new(
                EvidenceHash::try_new(
                    TASK5_SOURCE_AUDIT_SHA256.to_owned(),
                    "Task 5 source audit sha256",
                )
                .expect("pinned Task 5 source audit hash is valid"),
                vec![ReadinessBlockerCode::SourceRecipeUnapproved],
            )
            .expect("synthetic exact readiness audit evidence is valid"),
        );
        Self::try_new(
            REPORT_FORMAT_VERSION,
            ReportPhase::Readiness,
            ReportOutcome::Blocked,
            0,
            test_identities(),
            readiness,
            &inventory,
            artifact_evidence,
            cases,
            vec![
                DiagnosticGroup::try_new(FailureCode::RuntimeProofMissing, case_ids)
                    .expect("synthetic diagnostic group is valid"),
            ],
            R2ClaimLimits::unavailable(),
            vec!["private diagnostic must not be portable".to_owned()],
        )
        .expect("synthetic report is valid")
    }

    #[cfg(test)]
    fn serialization_failure_for_test() -> Self {
        let mut report = Self::valid_for_test();
        report.force_serialization_failure = true;
        report
    }
}

fn encode_prepared_summary(report: &RunReport) -> Result<PreparedSummary> {
    let body = serde_json::to_vec(report).map_err(|error| {
        evidence_error(format!("portable report serialization failed: {error}"))
    })?;
    let Some(body_without_closure) = body.strip_suffix(b"}") else {
        return Err(evidence_error(
            "portable report serialization did not produce a JSON object",
        ));
    };
    let inventory = serde_json::to_vec(&(
        &report.expected_cases,
        &report.expected_invocation_artifacts,
    ))
    .map_err(|error| {
        evidence_error(format!(
            "portable report inventory serialization failed: {error}"
        ))
    })?;
    let report_hash = evidence_sha256(&body);
    let inventory_hash = evidence_sha256(&inventory);
    let mut prefix = body_without_closure.to_vec();
    prefix.extend_from_slice(b",\"commit\":{\"report_sha256\":\"");
    prefix.extend_from_slice(report_hash.as_str().as_bytes());
    prefix.extend_from_slice(b"\",\"inventory_sha256\":\"");
    prefix.extend_from_slice(inventory_hash.as_str().as_bytes());
    prefix.extend_from_slice(b"\"");
    let trailer = b"}}".to_vec();
    let mut complete = prefix.clone();
    complete.extend_from_slice(&trailer);
    ensure_summary_within_cap(complete.len())?;
    Ok(PreparedSummary {
        prefix,
        trailer,
        complete,
    })
}

fn ensure_summary_within_cap(length: usize) -> Result<()> {
    if length > MAX_SUMMARY_BYTES {
        return Err(evidence_error(format!(
            "summary exceeds the {} byte bound",
            MAX_SUMMARY_BYTES
        )));
    }
    Ok(())
}

fn evidence_sha256(bytes: &[u8]) -> EvidenceHash {
    EvidenceHash::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "published evidence artifact sha256",
    )
    .expect("sha256 digest always has the validated portable form")
}

fn validate_finite_nonnegative(value: f64, field: &str) -> Result<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(evidence_error(format!(
            "{field} must be finite and nonnegative"
        )));
    }
    Ok(())
}

fn validate_positive_finite(value: f64, field: &str) -> Result<()> {
    if !value.is_finite() || value <= 0.0 {
        return Err(evidence_error(format!(
            "{field} must be finite and positive"
        )));
    }
    Ok(())
}

fn validate_available_finite_nonnegative(value: &Availability<f64>, field: &str) -> Result<()> {
    if let Availability::Value(value) = value {
        validate_finite_nonnegative(*value, field)?;
    }
    Ok(())
}

fn validate_hash(value: &str, field: &str) -> Result<()> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(evidence_error(format!(
            "{field} must be 64 lowercase hexadecimal bytes"
        )));
    }
    Ok(())
}

fn validate_portable_artifact_path(value: &str, allow_reserved_summary: bool) -> Result<()> {
    if value.is_empty() || value.len() > 240 || value.contains('\\') {
        return Err(evidence_error(
            "artifact path must be a nonempty portable relative path",
        ));
    }
    if value == ATTEMPT_MARKER_NAME {
        return Err(evidence_error(
            "the attempt marker path is reserved for descriptor-anchored recovery",
        ));
    }
    if value == "summary.json" && !allow_reserved_summary {
        return Err(evidence_error(
            "summary.json is reserved for publish_summary",
        ));
    }
    if value
        .split('/')
        .any(|component| component.is_empty() || component == "." || component == "..")
    {
        return Err(evidence_error(
            "artifact path must not contain empty, dot, or parent components",
        ));
    }
    if value.split('/').any(|component| {
        component.len() > 128
            || component.starts_with(".powerscope-tmp-")
            || !component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    }) {
        return Err(evidence_error("artifact path contains an unsafe component"));
    }
    Ok(())
}

#[cfg(test)]
fn hash_bytes(bytes: &[u8]) -> EvidenceHash {
    use sha2::{Digest, Sha256};
    EvidenceHash::try_new(
        format!("{:x}", Sha256::digest(bytes)),
        "synthetic evidence artifact hash",
    )
    .expect("sha256 digest is valid")
}

#[cfg(test)]
fn test_case_id(index: u16) -> CaseId {
    use super::types::{CaseKind, EventId};
    CaseId::try_new(
        EventId::try_new(index).expect("synthetic event id is valid"),
        CaseKind::Calibration,
        0,
        0,
    )
    .expect("synthetic case ID is valid")
}

#[cfg(test)]
fn test_identities() -> ReportIdentities {
    let hash = |character: char| {
        EvidenceHash::try_new(
            character.to_string().repeat(64),
            "synthetic report identity",
        )
        .expect("synthetic report hash is valid")
    };
    ReportIdentities::try_new(ReportIdentityValues {
        input_manifest_sha256: hash('a'),
        profile_sha256: hash('b'),
        source_snapshot_sha256: hash('c'),
        tool_sha256: hash('e'),
        model_sha256: Availability::unavailable(),
        acceptance_contract_sha256: Availability::unavailable(),
        approval_sha256: Availability::unavailable(),
        measured_source_revision: MeasuredSourceRevision::try_new("f".repeat(40))
            .expect("synthetic source revision is valid"),
    })
    .expect("synthetic report identities are valid")
}

#[cfg(unix)]
mod unix {
    use super::super::types::{Error, NonLabelAdmissionRefusalV1, Result};
    use super::{
        evidence_error, evidence_sha256, validate_artifact_path, validate_label, EvidenceHash,
        InvocationArtifactState, PreparedSummary, RunReport, ATTEMPT_MARKER_NAME,
        MAX_CASE_ARTIFACT_BYTES, MAX_SUMMARY_BYTES,
    };
    use std::{
        collections::BTreeMap,
        ffi::{CStr, CString, OsStr},
        fs::File,
        io::{self, Read, Seek, SeekFrom, Write},
        os::unix::{
            ffi::OsStrExt,
            io::{AsRawFd, FromRawFd},
        },
        path::{Component, Path, PathBuf},
        sync::{Mutex, MutexGuard},
    };

    const DIRECTORY_FLAGS: i32 =
        libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC | libc::O_NOFOLLOW;
    const FILE_FLAGS: i32 =
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_CLOEXEC | libc::O_NOFOLLOW;
    const REFUSAL_READ_FLAGS: i32 =
        libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK;
    const RECOVERY_FILE_FLAGS: i32 = libc::O_RDWR | libc::O_CLOEXEC | libc::O_NOFOLLOW;
    const MAX_ATTEMPT_MARKER_BYTES: usize = 256;
    const MAX_NON_LABEL_REFUSAL_BYTES: usize = 4 * 1024;

    #[derive(Debug)]
    struct Directory(File);

    /// Read-only descriptor anchor for retained acceptance inputs. Every path
    /// component is opened without following links; this cannot reserve a run.
    pub(crate) struct ReadAnchor(Directory);

    impl ReadAnchor {
        pub(crate) fn open(root: &Path) -> Result<Self> {
            Directory::open_path(root).map(Self)
        }

        pub(crate) fn directory_identity(&self) -> Result<(u64, u64)> {
            use std::os::unix::fs::MetadataExt;
            let metadata = self
                .0
                 .0
                .metadata()
                .map_err(|e| io_error("stat read anchor", e))?;
            Ok((metadata.dev(), metadata.ino()))
        }

        pub(crate) fn read(&self, path: &Path, cap: usize) -> Result<Vec<u8>> {
            self.read_checked(path, cap, false)
        }

        /// macOS shares root-owned system launchers through hard links. This
        /// exception has one fixed path and never applies to retained inputs.
        pub(crate) fn read_system_git(cap: usize) -> Result<Vec<u8>> {
            Self::open(Path::new("/usr/bin"))?.read_checked(Path::new("git"), cap, true)
        }

        fn read_checked(&self, path: &Path, cap: usize, system_git: bool) -> Result<Vec<u8>> {
            use std::os::unix::fs::MetadataExt;
            let mut components = validate_artifact_path(path, true)?;
            let name = components
                .pop()
                .ok_or_else(|| evidence_error("missing read file"))?;
            let mut parent = self.0.duplicate()?;
            for component in components {
                parent = Directory::open_at(&parent, &component)?;
            }
            let fd = unsafe { libc::openat(parent.fd(), name.as_ptr(), REFUSAL_READ_FLAGS) };
            if fd < 0 {
                return Err(io_error(
                    "open retained acceptance input",
                    io::Error::last_os_error(),
                ));
            }
            // SAFETY: openat returned this owned descriptor, opened read-only.
            let mut file = unsafe { File::from_raw_fd(fd) };
            let before = file
                .metadata()
                .map_err(|e| io_error("stat retained input", e))?;
            let safe_links_and_owner = if system_git {
                before.nlink() >= 1 && before.uid() == 0 && before.mode() & 0o022 == 0
            } else {
                before.nlink() == 1
            };
            if !before.is_file() || !safe_links_and_owner || before.len() > cap as u64 {
                return Err(evidence_error(if system_git {
                    "fixed Git tool violates its bounded file, root ownership or link policy"
                } else {
                    "retained input must be a bounded single-link regular file"
                }));
            }
            let bytes = read_open_regular_file(&mut file, cap)?;
            let after = file
                .metadata()
                .map_err(|e| io_error("restat retained input", e))?;
            let signature = |m: &std::fs::Metadata| {
                (
                    m.dev(),
                    m.ino(),
                    m.len(),
                    m.mtime(),
                    m.mtime_nsec(),
                    m.ctime(),
                    m.ctime_nsec(),
                    m.nlink(),
                    m.mode(),
                    m.uid(),
                    m.gid(),
                )
            };
            if signature(&before) != signature(&after) {
                return Err(evidence_error("retained input changed during read"));
            }
            Ok(bytes)
        }
    }

    #[derive(Debug)]
    pub(crate) struct RepositoryEvidenceAnchor {
        directory: Directory,
    }

    #[derive(Debug)]
    struct OpenedRegularFile {
        file: File,
        bytes: Vec<u8>,
    }

    impl Directory {
        fn open_path(path: &Path) -> Result<Self> {
            if path.as_os_str().is_empty() {
                return Err(evidence_error("attempt root must not be empty"));
            }
            let mut current = if path.is_absolute() {
                Self::open_base(b"/")?
            } else {
                Self::open_base(b".")?
            };
            for component in path.components() {
                match component {
                    Component::RootDir => {}
                    Component::Normal(name) => {
                        let name = c_component(name, "attempt root component")?;
                        current = Self::open_at(&current, &name)?;
                    }
                    Component::Prefix(_) => {
                        return Err(evidence_error(
                            "attempt root must use a native absolute or relative path",
                        ));
                    }
                    Component::CurDir | Component::ParentDir => {
                        return Err(evidence_error(
                            "attempt root must not contain dot or parent components",
                        ));
                    }
                }
            }
            Ok(current)
        }

        /// Opens a descriptor-anchored root, creating only missing normal
        /// directory components. Existing components still use `O_NOFOLLOW`.
        fn open_or_create_path(path: &Path) -> Result<Self> {
            if path.as_os_str().is_empty() {
                return Err(evidence_error("attempt root must not be empty"));
            }
            let mut current = if path.is_absolute() {
                Self::open_base(b"/")?
            } else {
                Self::open_base(b".")?
            };
            for component in path.components() {
                match component {
                    Component::RootDir => {}
                    Component::Normal(name) => {
                        let name = c_component(name, "attempt root component")?;
                        current = Self::open_or_create_at(&current, &name)?;
                    }
                    Component::Prefix(_) => {
                        return Err(evidence_error(
                            "attempt root must use a native absolute or relative path",
                        ));
                    }
                    Component::CurDir | Component::ParentDir => {
                        return Err(evidence_error(
                            "attempt root must not contain dot or parent components",
                        ));
                    }
                }
            }
            Ok(current)
        }

        fn open_base(name: &[u8]) -> Result<Self> {
            let name = CString::new(name).map_err(|_| evidence_error("invalid base directory"))?;
            let fd = unsafe { libc::open(name.as_ptr(), DIRECTORY_FLAGS) };
            if fd < 0 {
                return Err(io_error("open attempt root", io::Error::last_os_error()));
            }
            // SAFETY: open returned an owned file descriptor.
            let file = unsafe { File::from_raw_fd(fd) };
            Self::from_file(file, "attempt root")
        }

        fn open_at(parent: &Self, name: &CStr) -> Result<Self> {
            let fd = unsafe { libc::openat(parent.fd(), name.as_ptr(), DIRECTORY_FLAGS) };
            if fd < 0 {
                return Err(io_error(
                    "open anchored directory",
                    io::Error::last_os_error(),
                ));
            }
            // SAFETY: openat returned an owned file descriptor.
            let file = unsafe { File::from_raw_fd(fd) };
            Self::from_file(file, "anchored directory")
        }

        fn open_or_create_at(parent: &Self, name: &CStr) -> Result<Self> {
            let fd = unsafe { libc::openat(parent.fd(), name.as_ptr(), DIRECTORY_FLAGS) };
            if fd >= 0 {
                // SAFETY: openat returned an owned file descriptor.
                let file = unsafe { File::from_raw_fd(fd) };
                return Self::from_file(file, "anchored directory");
            }
            let open_error = io::Error::last_os_error();
            if open_error.raw_os_error() != Some(libc::ENOENT) {
                return Err(io_error("open anchored directory", open_error));
            }

            let created = unsafe { libc::mkdirat(parent.fd(), name.as_ptr(), 0o700) };
            if created < 0 {
                let create_error = io::Error::last_os_error();
                if create_error.raw_os_error() != Some(libc::EEXIST) {
                    return Err(io_error(
                        "create anchored attempt root directory",
                        create_error,
                    ));
                }
            } else {
                sync_directory(parent)?;
            }
            Self::open_at(parent, name)
        }

        fn from_file(file: File, label: &str) -> Result<Self> {
            let stat = fstat(file.as_raw_fd()).map_err(|error| io_error(label, error))?;
            if !is_directory(&stat) {
                return Err(evidence_error(format!("{label} is not a directory")));
            }
            Ok(Self(file))
        }

        fn duplicate(&self) -> Result<Self> {
            let file = self
                .0
                .try_clone()
                .map_err(|error| io_error("duplicate directory descriptor", error))?;
            Self::from_file(file, "duplicated directory")
        }

        fn fd(&self) -> libc::c_int {
            self.0.as_raw_fd()
        }
    }

    impl RepositoryEvidenceAnchor {
        pub(crate) fn try_new() -> Result<Self> {
            let display_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let directory = Directory::open_path(&display_root)?;
            Ok(Self { directory })
        }

        #[cfg(test)]
        pub(crate) fn for_test(root: &Path) -> Result<Self> {
            let directory = Directory::open_path(root)?;
            Ok(Self { directory })
        }

        fn refusal_directory(&self) -> Result<Directory> {
            let mut current = self.directory.duplicate()?;
            for component in ["scratch", "cell-current", "admission-refusals"] {
                let name = CString::new(component)
                    .map_err(|_| evidence_error("fixed refusal directory name is invalid"))?;
                current = Directory::open_or_create_at(&current, &name)?;
            }
            Ok(current)
        }
    }

    pub(crate) fn publish_non_label_admission_refusal(
        repository: &RepositoryEvidenceAnchor,
        refusal: &NonLabelAdmissionRefusalV1,
    ) -> Result<PathBuf> {
        publish_non_label_admission_refusal_at_anchor(repository, refusal)
    }

    #[cfg(test)]
    pub(crate) fn publish_non_label_admission_refusal_for_test(
        repository: &RepositoryEvidenceAnchor,
        refusal: &NonLabelAdmissionRefusalV1,
    ) -> Result<PathBuf> {
        publish_non_label_admission_refusal_at_anchor(repository, refusal)
    }

    /// Publishes the one canonical pre-label refusal under a descriptor-opened
    /// root. An existing name is accepted only when it is a no-follow regular
    /// file containing the same canonical bytes.
    fn publish_non_label_admission_refusal_at_anchor(
        repository: &RepositoryEvidenceAnchor,
        refusal: &NonLabelAdmissionRefusalV1,
    ) -> Result<PathBuf> {
        let bytes = refusal.canonical_bytes();
        if bytes.len() > MAX_NON_LABEL_REFUSAL_BYTES {
            return Err(evidence_error(
                "non-label admission refusal exceeds the 4 KiB storage cap",
            ));
        }
        let filename = format!("{}.json", refusal.sha256().as_str());
        let name = CString::new(filename.as_bytes())
            .map_err(|_| evidence_error("content-addressed refusal name is invalid"))?;
        let directory = repository.refusal_directory()?;
        let relative_root = Path::new("scratch/cell-current/admission-refusals");
        let fd = unsafe { libc::openat(directory.fd(), name.as_ptr(), FILE_FLAGS, 0o600) };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::EEXIST) {
                return Err(io_error("create content-addressed refusal", error));
            }
            let existing = read_refusal_file_at(&directory, &name)?
                .ok_or_else(|| evidence_error("content-addressed refusal collision disappeared"))?;
            if existing.bytes != bytes
                || evidence_sha256(&existing.bytes).as_str() != refusal.sha256().as_str()
            {
                return Err(evidence_error(
                    "content-addressed refusal collision is not byte-identical",
                ));
            }
            existing
                .file
                .sync_all()
                .map_err(|error| io_error("sync existing content-addressed refusal", error))?;
            sync_directory(&directory)?;
            let reopened = read_refusal_file_at(&directory, &name)?.ok_or_else(|| {
                evidence_error("content-addressed refusal disappeared after collision sync")
            })?;
            if reopened.bytes != bytes
                || evidence_sha256(&reopened.bytes).as_str() != refusal.sha256().as_str()
            {
                return Err(evidence_error(
                    "content-addressed refusal changed after collision sync",
                ));
            }
            return Ok(relative_root.join(filename));
        }

        // SAFETY: openat returned a new owned descriptor.
        let file = unsafe { File::from_raw_fd(fd) };
        let stat = fstat(file.as_raw_fd())
            .map_err(|error| io_error("stat content-addressed refusal", error))?;
        if !is_regular_file(&stat) {
            return Err(evidence_error(
                "content-addressed refusal destination is not a regular file",
            ));
        }
        write_file(&file, bytes)?;
        sync_directory(&directory)?;
        let reopened = read_refusal_file_at(&directory, &name)?
            .ok_or_else(|| evidence_error("content-addressed refusal disappeared after sync"))?;
        if reopened.bytes != bytes
            || evidence_sha256(&reopened.bytes).as_str() != refusal.sha256().as_str()
        {
            return Err(evidence_error(
                "content-addressed refusal changed after durable write",
            ));
        }
        Ok(relative_root.join(filename))
    }

    #[derive(Debug)]
    struct AttemptState {
        next_temp_id: u64,
        artifacts: BTreeMap<String, EvidenceHash>,
        publication: PublicationState,
        #[cfg(test)]
        publication_fault: Option<PublicationFault>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PublicationState {
        Writable,
        Committed,
        Poisoned,
        Indeterminate,
    }

    /// Recovery classification after an interrupted or indeterminate summary
    /// publication. Only exact expected committed bytes are authoritative.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum SummaryRecovery {
        Committed,
        Incomplete,
        Indeterminate,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SummaryWrite {
        Committed,
        Indeterminate,
    }

    #[cfg(test)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PublicationFault {
        CaseLink,
        CaseDirectorySync,
        CaseCorruptAfterLink,
        SummaryLink,
        SummaryDirectorySync,
        SummaryTrailerWrite,
        SummaryFinalFileSync,
        RecoverySummaryFileSync,
    }

    #[derive(Debug)]
    pub(crate) struct Attempt {
        root: Directory,
        directory: Directory,
        label: String,
        state: Mutex<AttemptState>,
    }

    pub(crate) fn new_attempt(root: &Path, label: &str) -> Result<Attempt> {
        validate_label(label)?;
        let root = Directory::open_path(root)?;
        new_attempt_at_root(root, label)
    }

    /// Creates the fixed Task 5 attempt root through descriptor-anchored
    /// normal components before allocating a one-time child label.
    pub(crate) fn new_attempt_creating_root(root: &Path, label: &str) -> Result<Attempt> {
        validate_label(label)?;
        let root = Directory::open_or_create_path(root)?;
        new_attempt_at_root(root, label)
    }

    /// Check the exact label through the same no-follow parent descriptors
    /// used for allocation.  R2 uses this before it reserves its separate
    /// private native-output prefix, then `new_attempt_creating_root` still
    /// performs the authoritative exclusive `mkdirat` allocation.
    pub(crate) fn require_attempt_label_absent_creating_root(
        root: &Path,
        label: &str,
    ) -> Result<()> {
        validate_label(label)?;
        let root = Directory::open_or_create_path(root)?;
        let label_name = CString::new(label.as_bytes())
            .map_err(|_| evidence_error("attempt label contains a NUL byte"))?;
        let fd = unsafe {
            libc::openat(
                root.fd(),
                label_name.as_ptr(),
                libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW,
            )
        };
        if fd >= 0 {
            // SAFETY: openat returned an owned file descriptor used only to
            // close the observed existing entry before rejecting reuse.
            drop(unsafe { File::from_raw_fd(fd) });
            return Err(evidence_error(
                "R2 readiness attempt label is already present and cannot be reused",
            ));
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ENOENT) {
            Ok(())
        } else {
            Err(io_error("inspect R2 readiness attempt label", error))
        }
    }

    fn new_attempt_at_root(root: Directory, label: &str) -> Result<Attempt> {
        let label_name = CString::new(label.as_bytes())
            .map_err(|_| evidence_error("attempt label contains a NUL byte"))?;
        let created = unsafe { libc::mkdirat(root.fd(), label_name.as_ptr(), 0o700) };
        if created < 0 {
            return Err(io_error(
                "create unique attempt directory",
                io::Error::last_os_error(),
            ));
        }
        let directory = Directory::open_at(&root, &label_name)?;
        write_attempt_marker(&directory, label)?;
        sync_directory(&root)?;
        Ok(Attempt {
            root,
            directory,
            label: label.to_owned(),
            state: Mutex::new(AttemptState {
                next_temp_id: 0,
                artifacts: BTreeMap::new(),
                publication: PublicationState::Writable,
                #[cfg(test)]
                publication_fault: None,
            }),
        })
    }

    /// Reopen an existing attempt only for descriptor-anchored recovery.  It
    /// starts indeterminate, so no new artifact or summary can be written.
    pub(crate) fn open_existing_attempt(root: &Path, label: &str) -> Result<Attempt> {
        validate_label(label)?;
        let root = Directory::open_path(root)?;
        let label_name = CString::new(label.as_bytes())
            .map_err(|_| evidence_error("attempt label contains a NUL byte"))?;
        let directory = Directory::open_at(&root, &label_name)?;
        verify_attempt_marker(&directory, label)?;
        Ok(Attempt {
            root,
            directory,
            label: label.to_owned(),
            state: Mutex::new(AttemptState {
                next_temp_id: 0,
                artifacts: BTreeMap::new(),
                publication: PublicationState::Indeterminate,
                #[cfg(test)]
                publication_fault: None,
            }),
        })
    }

    /// Read the fixed completed comparison through retained no-follow handles.
    /// Reopening its genuine attempt marker never creates a baseline record.
    pub(crate) fn read_full51_truncation_baseline(repository: &Path) -> Result<[Vec<u8>; 3]> {
        let label = "full51-relative-three-quarter-20261014-r2-1";
        let attempt = open_existing_attempt(
            &repository
                .join(".worktrees/native-full51-relative-three-quarter-build/scratch/cell-current"),
            label,
        )?;
        let operator = Directory::open_path(&repository.join(
            "target/full51-relative-three-quarter-preparation-20261014/full51-relative-three-quarter-20261014-r2-1",
        ))?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "full51-precision-result.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name =
                CString::new(leaf).map_err(|_| evidence_error("invalid fixed comparison name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("full51 truncation comparison is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid comparison record count"))
    }

    /// Open the genuine five-pass attempt and its original operator replay.
    pub(crate) fn read_cell_truncation_prerequisite(repository: &Path) -> Result<[Vec<u8>; 3]> {
        let label = "full51-cell-truncation-half-20261014-r2-1";
        let attempt = open_existing_attempt(
            &repository
                .join(".worktrees/native-full51-cell-truncation-half-build/scratch/cell-current"),
            label,
        )?;
        let operator = Directory::open_path(&repository.join(
            "target/full51-cell-truncation-half-preparation-20261014/full51-cell-truncation-half-20261014-r2-1",
        ))?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "full51-precision-result.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid fixed five-pass evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("cell-scoped five-pass evidence is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid five-pass evidence record count"))
    }

    /// Open the genuine completed six-condition comparison and original replay.
    pub(crate) fn read_clock_truncation_calibration_prerequisite(
        repository: &Path,
    ) -> Result<[Vec<u8>; 3]> {
        let label = "full51-clock-truncation-three-quarter-20261015-r2-1";
        let attempt = open_existing_attempt(
            &repository.join(
                ".worktrees/native-clock-truncation-three-quarter-build/scratch/cell-current",
            ),
            label,
        )?;
        let operator = Directory::open_path(
            &repository
                .join("target/cell-truncation-clock-three-quarter-preparation-20261015")
                .join(label),
        )?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "full51-precision-result.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid fixed six-pass evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("clock six-pass prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid six-pass prerequisite record count"))
    }

    /// Read only the seven fixed closed records; no path or approval override.
    pub(crate) fn read_clock_selective_midpoint_calibration_prerequisite(
        repository: &Path,
    ) -> Result<[Vec<u8>; 7]> {
        let attempt = open_existing_attempt(
            &repository.join(".worktrees/native-clock-selective-midpoint-grid-diagnostic-build/scratch/cell-current"),
            "full51-clock-selective-midpoint-grid-20261015-r2-1",
        )?;
        let mut records = Vec::new();
        for (index, (path, _, _)) in
            super::super::full51_precision::CLOCK_SELECTIVE_MIDPOINT_PREREQUISITE_RECORDS
                .iter()
                .enumerate()
        {
            let path = Path::new(path);
            let parent;
            let directory = if index == 0 {
                &attempt.directory
            } else {
                parent = Directory::open_path(
                    &repository.join(
                        path.parent()
                            .ok_or_else(|| evidence_error("invalid midpoint evidence parent"))?,
                    ),
                )?;
                &parent
            };
            let leaf = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| evidence_error("invalid midpoint evidence name"))?;
            let name =
                CString::new(leaf).map_err(|_| evidence_error("invalid midpoint evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("midpoint 101-pass prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid midpoint prerequisite count"))
    }

    pub(crate) fn read_clock_balance_calibration_prerequisite(
        repository: &Path,
    ) -> Result<[Vec<u8>; 3]> {
        let label = "full51-clock-truncation-five-eighth-20261015-r2-1";
        let attempt = open_existing_attempt(
            &repository
                .join(".worktrees/native-clock-five-eighth-diagnostic-build/scratch/cell-current"),
            label,
        )?;
        let operator = Directory::open_path(
            &repository
                .join("target/cell-truncation-clock-five-eighth-preparation-20261015")
                .join(label),
        )?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "full51-precision-result.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid fixed seven-pass evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("clock seven-pass prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid seven-pass prerequisite record count"))
    }

    /// Read the actual stopped qualification, including its initiating timeout.
    pub(crate) fn read_clock_truncation_prerequisite(repository: &Path) -> Result<[Vec<u8>; 4]> {
        let label = "cell-truncation-qualification-20261014-r2-1";
        let base = repository
            .join(".worktrees/native-cell-truncation-calibration-build/scratch/cell-current");
        let attempt = open_existing_attempt(&base, label)?;
        let failure = Directory::open_path(
            &base
                .join(label)
                .join("invocations/calibration/event-34-calibration-slew-3-load-3"),
        )?;
        let operator = Directory::open_path(
            &repository
                .join("target/cell-truncation-qualification-preparation-20261014")
                .join(label),
        )?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "qualification-result.json"),
            (&failure, "level-2.process-failure.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid fixed timeout evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("clock timeout prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid timeout prerequisite record count"))
    }

    /// Read the actual stopped qualification, including its initiating timeout.
    pub(crate) fn read_clock_balance_prerequisite(repository: &Path) -> Result<[Vec<u8>; 4]> {
        let label = "clock-truncation-qualification-20261015-r2-1";
        let base = repository
            .join(".worktrees/native-clock-truncation-calibration-build/scratch/cell-current");
        let attempt = open_existing_attempt(&base, label)?;
        let failure = Directory::open_path(
            &base
                .join(label)
                .join("invocations/calibration/event-34-calibration-slew-2-load-1"),
        )?;
        let operator = Directory::open_path(
            &repository
                .join("target/clock-truncation-qualification-preparation-20261015")
                .join(label),
        )?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "qualification-result.json"),
            (&failure, "level-1.process-failure.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid fixed timeout evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("clock timeout prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid timeout prerequisite record count"))
    }

    /// Read both original failures and their strict replay through retained directory handles.
    pub(crate) fn read_clock_quarter_grid_prerequisite(repository: &Path) -> Result<[Vec<u8>; 5]> {
        let label = "clock-balance-qualification-20261015-r2-1";
        let base = repository
            .join(".worktrees/native-clock-balance-calibration-build/scratch/cell-current");
        let attempt = open_existing_attempt(&base, label)?;
        let numerical = Directory::open_path(&base.join(label).join("diagnostic-cases"))?;
        let failure = Directory::open_path(
            &base
                .join(label)
                .join("invocations/calibration/event-35-calibration-slew-0-load-2"),
        )?;
        let operator = Directory::open_path(
            &repository
                .join("target/clock-balance-qualification-preparation-20261015")
                .join(label),
        )?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "qualification-result.json"),
            (&numerical, "34-1-1.json"),
            (&failure, "level-2.process-failure.json"),
            (&operator, "strict-replay.jsonl"),
            (&operator, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid fixed clock-grid evidence name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("clock-grid prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid clock-grid prerequisite record count"))
    }

    /// Retain no-follow handles for the original timeout and separate closed replay.
    pub(crate) fn read_clock_charge_grid_prerequisite(repository: &Path) -> Result<[Vec<u8>; 4]> {
        let label = "full51-clock-quarter-grid-20261015-r2-1";
        let base = repository
            .join(".worktrees/native-clock-quarter-grid-diagnostic-build/scratch/cell-current");
        let attempt = open_existing_attempt(&base, label)?;
        let failure = Directory::open_path(
            &base
                .join(label)
                .join("invocations/calibration/event-34-calibration-slew-1-load-6"),
        )?;
        let replay = Directory::open_path(&repository.join("target/full51-clock-quarter-grid-archive-preparation-20261015/blocked-result/post-closure-replay"))?;
        let mut records = Vec::new();
        for (directory, leaf) in [
            (&attempt.directory, "full51-precision-result.json"),
            (&failure, "level-1.process-failure.json"),
            (&replay, "strict-replay.jsonl"),
            (&replay, "strict-replay-verification.json"),
        ] {
            let name = CString::new(leaf)
                .map_err(|_| evidence_error("invalid clock charge prerequisite name"))?;
            records.push(
                read_regular_file_at(directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("clock charge prerequisite is incomplete"))?
                    .bytes,
            );
        }
        records
            .try_into()
            .map_err(|_| evidence_error("invalid clock charge prerequisite count"))
    }

    fn attempt_marker_bytes(label: &str) -> Result<Vec<u8>> {
        validate_label(label)?;
        let mut bytes = b"powerscope-cell-current-attempt-v1\nlabel=".to_vec();
        bytes.extend_from_slice(label.as_bytes());
        bytes.push(b'\n');
        if bytes.len() > MAX_ATTEMPT_MARKER_BYTES {
            return Err(evidence_error("attempt marker exceeds its bounded size"));
        }
        Ok(bytes)
    }

    fn attempt_marker_name() -> Result<CString> {
        CString::new(ATTEMPT_MARKER_NAME)
            .map_err(|_| evidence_error("attempt marker name is invalid"))
    }

    fn write_attempt_marker(directory: &Directory, label: &str) -> Result<()> {
        let name = attempt_marker_name()?;
        let fd = unsafe { libc::openat(directory.fd(), name.as_ptr(), FILE_FLAGS, 0o600) };
        if fd < 0 {
            return Err(io_error(
                "create exclusive attempt recovery marker",
                io::Error::last_os_error(),
            ));
        }
        // SAFETY: openat returned an owned file descriptor.
        let file = unsafe { File::from_raw_fd(fd) };
        let stat = fstat(file.as_raw_fd())
            .map_err(|error| io_error("stat attempt recovery marker", error))?;
        if !is_regular_file(&stat) {
            return Err(evidence_error(
                "attempt recovery marker is not an owned regular file",
            ));
        }
        write_file(&file, &attempt_marker_bytes(label)?)?;
        sync_directory(directory)
    }

    fn verify_attempt_marker(directory: &Directory, label: &str) -> Result<()> {
        let name = attempt_marker_name()?;
        let Some(marker) = read_regular_file_at(directory, &name, MAX_ATTEMPT_MARKER_BYTES)? else {
            return Err(evidence_error(
                "existing attempt lacks its descriptor-anchored recovery marker",
            ));
        };
        if marker.bytes != attempt_marker_bytes(label)? {
            return Err(evidence_error(
                "existing attempt recovery marker does not bind its exact label",
            ));
        }
        Ok(())
    }

    impl Attempt {
        pub(crate) fn label(&self) -> &str {
            &self.label
        }

        /// Read only the three fixed, closed baseline records through retained handles.
        pub(crate) fn read_full51_baseline_evidence(&self) -> Result<[Vec<u8>; 3]> {
            let mut records = Vec::new();
            for leaf in [
                "full51-precision-result.json",
                "full51-baseline-strict-replay.jsonl",
                "full51-baseline-verified.json",
            ] {
                let name = CString::new(leaf)
                    .map_err(|_| evidence_error("invalid fixed baseline name"))?;
                let record = read_regular_file_at(&self.directory, &name, MAX_SUMMARY_BYTES)?
                    .ok_or_else(|| evidence_error("full51 baseline evidence is not complete"))?;
                records.push(record.bytes);
            }
            records
                .try_into()
                .map_err(|_| evidence_error("invalid fixed baseline record count"))
        }

        /// Re-read a recorded prediction through retained directory handles.
        /// Neither a matching path nor the cached write-time hash is sufficient.
        pub(crate) fn verify_acceptance_artifact(
            &self,
            path: &str,
            expected: &super::super::types::Sha256,
        ) -> Result<()> {
            let state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            if state.artifacts.get(path).map(EvidenceHash::as_str) != Some(expected.as_str()) {
                return Err(evidence_error("acceptance artifact binding changed"));
            }
            let components = validate_artifact_path(Path::new(path), false)?;
            let (parent, name) = self.open_existing_artifact_parent(&components)?;
            let actual = read_regular_file_at(&parent, &name, MAX_CASE_ARTIFACT_BYTES)?
                .ok_or_else(|| evidence_error("acceptance artifact disappeared"))?;
            if evidence_sha256(&actual.bytes).as_str() != expected.as_str() {
                return Err(evidence_error("acceptance artifact bytes changed"));
            }
            Ok(())
        }

        pub(crate) fn verify_acceptance_artifacts(
            &self,
            bindings: &BTreeMap<String, super::super::types::Sha256>,
        ) -> Result<()> {
            {
                let state = lock_state(&self.state)?;
                ensure_writable(&state)?;
                if state.artifacts.len() != bindings.len() {
                    return Err(evidence_error("acceptance artifact inventory changed"));
                }
            }
            for (path, expected) in bindings {
                self.verify_acceptance_artifact(path, expected)?;
            }
            Ok(())
        }

        /// Software-only terminal package. The caller reserves all output
        /// before dispatch. Failed publication closes this owned handle.
        pub(crate) fn publish_software_acceptance(
            &self,
            bindings: &BTreeMap<String, super::super::types::Sha256>,
            bytes: &[u8],
        ) -> Result<()> {
            let result = (|| {
                self.verify_acceptance_artifacts(bindings)?;
                self.publish_native_readiness_summary(bytes)
            })();
            if result.is_err() {
                let mut state = lock_state(&self.state)?;
                if state.publication == PublicationState::Writable {
                    state.publication = PublicationState::Poisoned;
                }
            }
            result
        }

        pub(crate) fn write_new(&self, relative: &Path, bytes: &[u8]) -> Result<()> {
            let components = validate_artifact_path(relative, false)?;
            let artifact_key = artifact_key(relative)?;
            if bytes.len() > MAX_CASE_ARTIFACT_BYTES {
                return Err(evidence_error(format!(
                    "artifact exceeds the {} byte bound",
                    MAX_CASE_ARTIFACT_BYTES
                )));
            }
            let mut state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            if state.artifacts.contains_key(&artifact_key) {
                return Err(evidence_error(
                    "evidence artifact has already been recorded by this attempt",
                ));
            }
            self.write_case_artifact_locked(&components, bytes, &mut state)?;
            state.artifacts.insert(artifact_key, evidence_sha256(bytes));
            Ok(())
        }

        /// The uneven-grid model assembly's one terminal summary, bound to the
        /// summary ceiling; it closes the attempt.
        pub(crate) fn publish_model_assembly_summary(&self, bytes: &[u8]) -> Result<()> {
            if bytes.len() > MAX_SUMMARY_BYTES {
                return Err(evidence_error("model assembly summary exceeds its bound"));
            }
            let components = validate_artifact_path(Path::new("summary.json"), true)?;
            let mut state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            if state.artifacts.contains_key("summary.json") {
                return Err(evidence_error("model assembly summary is already recorded"));
            }
            self.write_case_artifact_locked(&components, bytes, &mut state)?;
            state.publication = PublicationState::Committed;
            Ok(())
        }

        /// The 686-case qualification prepays the summary ceiling, rather than
        /// the smaller per-case ceiling. Keep that exception tied to its one
        /// terminal filename and close the attempt after publication.
        pub(crate) fn publish_preparation_qualification_summary(&self, bytes: &[u8]) -> Result<()> {
            if bytes.len() > MAX_SUMMARY_BYTES {
                return Err(evidence_error(
                    "preparation qualification summary exceeds its bound",
                ));
            }
            let components = validate_artifact_path(Path::new("qualification-result.json"), false)?;
            let mut state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            if state.artifacts.contains_key("qualification-result.json") {
                return Err(evidence_error("qualification summary is already recorded"));
            }
            self.write_case_artifact_locked(&components, bytes, &mut state)?;
            state.publication = PublicationState::Committed;
            Ok(())
        }

        pub(crate) fn publish_summary(&self, report: &RunReport) -> Result<()> {
            let summary = report.prepare_summary()?;
            let components = validate_artifact_path(Path::new("summary.json"), true)?;
            let mut state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            if state.artifacts != report.artifact_bindings() {
                return Err(evidence_error(
                    "summary requires an exact case-artifact path and hash inventory",
                ));
            }
            match self.write_summary_locked(&components, &summary, &mut state)? {
                SummaryWrite::Committed => {
                    state.publication = PublicationState::Committed;
                    Ok(())
                }
                SummaryWrite::Indeterminate => {
                    state.publication = PublicationState::Indeterminate;
                    Err(evidence_error(
                        "summary publication is indeterminate after its final file sync; use recover_summary",
                    ))
                }
            }
        }

        /// Publish a separately validated R2 native-readiness summary after
        /// all of its immutable invocation artifacts were reserved and
        /// written.  R1 keeps its committed-trailer format above unchanged;
        /// this narrow helper is for the new R2-only record family and still
        /// uses the same descriptor-anchored create-new and directory-sync
        /// boundary before the attempt becomes terminal.
        pub(crate) fn publish_native_readiness_summary(&self, bytes: &[u8]) -> Result<()> {
            if bytes.len() > MAX_SUMMARY_BYTES {
                return Err(evidence_error(format!(
                    "native readiness summary exceeds the {} byte bound",
                    MAX_SUMMARY_BYTES
                )));
            }
            let components = validate_artifact_path(Path::new("summary.json"), true)?;
            let mut state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            if state.artifacts.contains_key("summary.json") {
                return Err(evidence_error(
                    "native readiness summary name is already reserved by this attempt",
                ));
            }
            self.write_case_artifact_locked(&components, bytes, &mut state)?;
            state.publication = PublicationState::Committed;
            Ok(())
        }

        /// Publish the coordinator's sealed calibration package. Re-read all
        /// artifacts through retained descriptors before the terminal summary;
        /// a write failure leaves diagnostics in place and closes this handle.
        pub(crate) fn publish_calibration(
            &self,
            prepared: &super::super::calibration::PreparedCalibration,
            budget: &mut super::AttemptBudget,
            before_summary: impl FnOnce() -> Result<()>,
        ) -> Result<()> {
            let result = (|| {
                {
                    let state = lock_state(&self.state)?;
                    ensure_writable(&state)?;
                    let retained = prepared
                        .bindings()
                        .iter()
                        .filter(|(path, _)| !prepared.artifacts().contains_key(*path))
                        .collect::<BTreeMap<_, _>>();
                    if state.artifacts.len() != retained.len()
                        || state.artifacts.iter().any(|(path, hash)| {
                            retained.get(path).map(|expected| expected.as_str())
                                != Some(hash.as_str())
                        })
                    {
                        return Err(evidence_error(
                            "calibration retained native artifact inventory changed",
                        ));
                    }
                }
                budget.reserve_calibration_publication(prepared)?;
                for (path, bytes) in prepared.artifacts() {
                    self.write_new(Path::new(path), bytes)?;
                }
                let mut state = lock_state(&self.state)?;
                ensure_writable(&state)?;
                if state.artifacts.len() != prepared.bindings().len() {
                    return Err(evidence_error("calibration artifact inventory changed"));
                }
                for (path, expected) in prepared.bindings() {
                    if state.artifacts.get(path).map(EvidenceHash::as_str)
                        != Some(expected.as_str())
                    {
                        return Err(evidence_error("calibration artifact binding changed"));
                    }
                    let components = validate_artifact_path(Path::new(path), false)?;
                    let (parent, name) = self.open_existing_artifact_parent(&components)?;
                    let actual = read_regular_file_at(&parent, &name, MAX_CASE_ARTIFACT_BYTES)?
                        .ok_or_else(|| evidence_error("calibration artifact disappeared"))?;
                    if evidence_sha256(&actual.bytes).as_str() != expected.as_str() {
                        return Err(evidence_error("calibration artifact bytes changed"));
                    }
                }
                before_summary()?;
                let components = validate_artifact_path(Path::new("summary.json"), true)?;
                self.write_case_artifact_locked(&components, prepared.summary(), &mut state)?;
                state.publication = PublicationState::Committed;
                Ok(())
            })();
            if result.is_err() {
                let mut state = lock_state(&self.state)?;
                if state.publication == PublicationState::Writable {
                    state.publication = PublicationState::Poisoned;
                }
            }
            result
        }

        /// Snapshot only files successfully written by this owned handle.
        /// Publication rechecks their actual bytes before committing a summary.
        pub(crate) fn calibration_artifact_bindings(
            &self,
        ) -> Result<BTreeMap<String, super::super::types::Sha256>> {
            let state = lock_state(&self.state)?;
            ensure_writable(&state)?;
            state
                .artifacts
                .iter()
                .map(|(path, hash)| {
                    Ok((
                        path.clone(),
                        super::super::types::Sha256::try_new(
                            hash.as_str().to_owned(),
                            "native artifact hash",
                        )?,
                    ))
                })
                .collect()
        }

        /// Classify a visible summary after a crashed or indeterminate commit.
        /// Exact bytes become authoritative only after this recovery path has
        /// synced their already-linked regular file and revalidated all bound
        /// case artifacts through anchored descriptors.
        pub(crate) fn recover_summary(&self, report: &RunReport) -> Result<SummaryRecovery> {
            if let Err(error) = verify_attempt_marker(&self.directory, &self.label) {
                self.poison_recovery()?;
                return Err(error);
            }
            let summary = report.prepare_summary()?;
            let name = CString::new("summary.json")
                .map_err(|_| evidence_error("summary name is invalid"))?;
            let Some(mut actual) = read_regular_file_at(&self.directory, &name, MAX_SUMMARY_BYTES)?
            else {
                return Ok(SummaryRecovery::Incomplete);
            };
            if actual.bytes != summary.complete {
                if summary.complete.starts_with(&actual.bytes) {
                    return Ok(SummaryRecovery::Incomplete);
                }
                self.poison_recovery()?;
                return Err(evidence_error(
                    "summary recovery bytes do not match the exact prepared portable report",
                ));
            }

            #[cfg(test)]
            {
                let mut state = lock_state(&self.state)?;
                if state.publication_fault == Some(PublicationFault::RecoverySummaryFileSync) {
                    state.publication_fault = None;
                    state.publication = PublicationState::Indeterminate;
                    return Ok(SummaryRecovery::Indeterminate);
                }
            }
            if actual.file.sync_all().is_err() {
                self.mark_indeterminate()?;
                return Ok(SummaryRecovery::Indeterminate);
            }

            let verification = (|| {
                let bytes = read_open_regular_file(&mut actual.file, MAX_SUMMARY_BYTES)?;
                if bytes != summary.complete {
                    return Err(evidence_error(
                        "summary changed after its recovery durability sync",
                    ));
                }
                self.verify_artifact_bindings(report)
            })();
            if let Err(error) = verification {
                self.poison_recovery()?;
                return Err(error);
            }

            let mut state = lock_state(&self.state)?;
            state.artifacts = report.artifact_bindings();
            state.publication = PublicationState::Committed;
            Ok(SummaryRecovery::Committed)
        }

        fn mark_indeterminate(&self) -> Result<()> {
            lock_state(&self.state)?.publication = PublicationState::Indeterminate;
            Ok(())
        }

        fn poison_recovery(&self) -> Result<()> {
            lock_state(&self.state)?.publication = PublicationState::Poisoned;
            Ok(())
        }

        fn verify_artifact_bindings(&self, report: &RunReport) -> Result<()> {
            for expected in report.expected_invocation_artifacts() {
                expected.validate_shape()?;
                if expected.state == InvocationArtifactState::Unrun {
                    continue;
                }
                let expected_hash = expected.launched_artifact_sha256()?;
                let components = validate_artifact_path(expected.artifact_path().as_path(), false)?;
                let (parent, name) = self.open_existing_artifact_parent(&components)?;
                let Some(actual) = read_regular_file_at(&parent, &name, MAX_CASE_ARTIFACT_BYTES)?
                else {
                    return Err(evidence_error(
                        "summary recovery requires every exact case artifact",
                    ));
                };
                if evidence_sha256(&actual.bytes).as_str() != expected_hash.as_str() {
                    return Err(evidence_error(
                        "summary recovery case artifact hash does not match its canonical binding",
                    ));
                }
            }
            Ok(())
        }

        fn write_case_artifact_locked(
            &self,
            components: &[CString],
            bytes: &[u8],
            state: &mut AttemptState,
        ) -> Result<()> {
            let (parent, final_name) = self.open_artifact_parent(components)?;
            let (temporary_name, temporary_file) = create_temporary_file(&parent, state)?;
            write_file(&temporary_file, bytes)?;
            let temporary_stat = fstat(temporary_file.as_raw_fd())
                .map_err(|error| io_error("stat temporary evidence artifact", error))?;
            if !is_regular_file(&temporary_stat) {
                return Err(evidence_error(
                    "temporary evidence artifact is not an owned regular file",
                ));
            }
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::CaseLink) {
                state.publication_fault = None;
                return Err(evidence_error(
                    "injected case publication failure before final link",
                ));
            }
            link_new(
                &parent,
                &temporary_name,
                &final_name,
                "publish create-new evidence artifact",
            )?;
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::CaseDirectorySync) {
                state.publication_fault = None;
                state.publication = PublicationState::Poisoned;
                return Err(evidence_error(
                    "injected case publication failure while syncing the final directory entry",
                ));
            }
            if let Err(error) = sync_directory(&parent) {
                state.publication = PublicationState::Poisoned;
                return Err(error);
            }
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::CaseCorruptAfterLink) {
                state.publication_fault = None;
                let fd = unsafe {
                    libc::openat(
                        parent.fd(),
                        final_name.as_ptr(),
                        libc::O_WRONLY | libc::O_TRUNC | libc::O_CLOEXEC | libc::O_NOFOLLOW,
                    )
                };
                assert!(fd >= 0, "test corruption opens the linked artifact");
                // SAFETY: openat returned an owned descriptor.
                let mut file = unsafe { File::from_raw_fd(fd) };
                file.write_all(b"corrupted after publication")
                    .expect("test corruption writes");
            }
            // The final case name and its data are both synced before it can
            // enter the attempt's artifact map. The private hard link remains
            // immutable; cleanup after publication could create ambiguity.
            Ok(())
        }

        fn write_summary_locked(
            &self,
            components: &[CString],
            summary: &PreparedSummary,
            state: &mut AttemptState,
        ) -> Result<SummaryWrite> {
            let (parent, final_name) = self.open_artifact_parent(components)?;
            let (temporary_name, temporary_file) = create_temporary_file(&parent, state)?;
            write_file(&temporary_file, &summary.prefix)?;
            let temporary_stat = fstat(temporary_file.as_raw_fd())
                .map_err(|error| io_error("stat prepared summary", error))?;
            if !is_regular_file(&temporary_stat) {
                return Err(evidence_error(
                    "prepared summary is not an owned regular file",
                ));
            }
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::SummaryLink) {
                state.publication_fault = None;
                return Err(evidence_error(
                    "injected summary publication failure before final link",
                ));
            }
            link_new(
                &parent,
                &temporary_name,
                &final_name,
                "publish create-new summary",
            )?;
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::SummaryDirectorySync) {
                state.publication_fault = None;
                state.publication = PublicationState::Poisoned;
                return Err(evidence_error(
                    "injected summary publication failure while syncing the final directory entry",
                ));
            }
            if let Err(error) = sync_directory(&parent) {
                state.publication = PublicationState::Poisoned;
                return Err(error);
            }
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::SummaryTrailerWrite) {
                state.publication_fault = None;
                state.publication = PublicationState::Poisoned;
                return Err(evidence_error(
                    "injected summary publication failure while appending the commit trailer",
                ));
            }
            if let Err(error) = append_file(&temporary_file, &summary.trailer) {
                state.publication = PublicationState::Poisoned;
                return Err(error);
            }
            #[cfg(test)]
            if state.publication_fault == Some(PublicationFault::SummaryFinalFileSync) {
                state.publication_fault = None;
                return Ok(SummaryWrite::Indeterminate);
            }
            if temporary_file.sync_all().is_err() {
                return Ok(SummaryWrite::Indeterminate);
            }
            Ok(SummaryWrite::Committed)
        }

        #[cfg(test)]
        fn inject_publication_fault(&self, fault: PublicationFault) {
            let mut state = self.state.lock().expect("test attempt lock is available");
            state.publication_fault = Some(fault);
        }

        /// Test only: the next written artifact is overwritten after its
        /// durable link, before any caller reads it back.
        #[cfg(test)]
        pub(crate) fn corrupt_next_artifact_after_link(&self) {
            self.inject_publication_fault(PublicationFault::CaseCorruptAfterLink);
        }

        /// Read back one artifact this attempt recorded, through the retained
        /// no-follow anchor, and require its recorded hash.
        pub(crate) fn read_recorded_artifact(&self, relative: &Path) -> Result<Vec<u8>> {
            let components = validate_artifact_path(relative, false)?;
            let key = artifact_key(relative)?;
            let expected = lock_state(&self.state)?
                .artifacts
                .get(&key)
                .cloned()
                .ok_or_else(|| evidence_error("artifact was not recorded by this attempt"))?;
            let (parent, name) = self.open_existing_artifact_parent(&components)?;
            let actual = read_regular_file_at(&parent, &name, MAX_CASE_ARTIFACT_BYTES)?
                .ok_or_else(|| evidence_error("a recorded artifact is missing"))?;
            if evidence_sha256(&actual.bytes) != expected {
                return Err(evidence_error(
                    "a recorded artifact no longer matches its hash",
                ));
            }
            Ok(actual.bytes)
        }

        fn open_artifact_parent(&self, components: &[CString]) -> Result<(Directory, CString)> {
            let (final_name, parents) = components
                .split_last()
                .ok_or_else(|| evidence_error("artifact path must contain a file name"))?;
            let mut current = self.directory.duplicate()?;
            for component in parents {
                let created = unsafe { libc::mkdirat(current.fd(), component.as_ptr(), 0o700) };
                if created < 0 {
                    let error = io::Error::last_os_error();
                    if error.raw_os_error() != Some(libc::EEXIST) {
                        return Err(io_error("create anchored artifact directory", error));
                    }
                } else {
                    sync_directory(&current)?;
                }
                current = Directory::open_at(&current, component)?;
            }
            Ok((current, final_name.clone()))
        }

        fn open_existing_artifact_parent(
            &self,
            components: &[CString],
        ) -> Result<(Directory, CString)> {
            let (final_name, parents) = components
                .split_last()
                .ok_or_else(|| evidence_error("artifact path must contain a file name"))?;
            let mut current = self.directory.duplicate()?;
            for component in parents {
                current = Directory::open_at(&current, component)?;
            }
            Ok((current, final_name.clone()))
        }
    }

    fn lock_state<'a>(state: &'a Mutex<AttemptState>) -> Result<MutexGuard<'a, AttemptState>> {
        state
            .lock()
            .map_err(|_| evidence_error("evidence attempt state lock is poisoned"))
    }

    fn ensure_writable(state: &AttemptState) -> Result<()> {
        match state.publication {
            PublicationState::Writable => Ok(()),
            PublicationState::Committed => Err(evidence_error(
                "cannot write an artifact after summary publication",
            )),
            PublicationState::Poisoned => Err(evidence_error(
                "attempt publication is poisoned after a visible or ownership-sensitive failure",
            )),
            PublicationState::Indeterminate => Err(evidence_error(
                "attempt summary publication is indeterminate; use recover_summary before further handling",
            )),
        }
    }

    fn link_new(
        parent: &Directory,
        temporary: &CStr,
        final_name: &CStr,
        label: &str,
    ) -> Result<()> {
        let linked = unsafe {
            libc::linkat(
                parent.fd(),
                temporary.as_ptr(),
                parent.fd(),
                final_name.as_ptr(),
                0,
            )
        };
        if linked < 0 {
            return Err(io_error(label, io::Error::last_os_error()));
        }
        Ok(())
    }

    fn append_file(file: &File, bytes: &[u8]) -> Result<()> {
        let mut writer = file;
        writer
            .write_all(bytes)
            .map_err(|error| io_error("append summary commit trailer", error))
    }

    const RETIRED_RAW_DIRECTORY: &str = "retired-raws";
    const RETAINED_RAW_NAME: &str = "trace.raw";
    const RAW_REMOVAL_MANIFEST_NAME: &str = "raw-removal-manifest.json";
    const MAX_RAW_REMOVAL_MANIFEST_BYTES: usize = 32 * 1024 * 1024;

    /// Descriptor-anchored retirement of retained native raws (uneven-grid
    /// calibration only). Every component of the reserved native output
    /// prefix is opened without following links; call directories and raws
    /// are reached only relative to that anchor, and each raw is moved into
    /// the exclusively created `retired-raws` directory and checked again
    /// before it is removed.
    #[derive(Debug)]
    pub(crate) struct NativeRawRetirement {
        prefix: Directory,
        retired: Directory,
        #[cfg(test)]
        fail_sync_after_unlink: std::sync::atomic::AtomicBool,
    }

    /// Why `retire` failed: whether the checked raw was already removed.
    #[derive(Debug)]
    pub(crate) enum RetireFailure {
        /// Nothing was removed; the raw is in its run directory or, if it was
        /// a replacement, in `retired-raws`.
        Kept(Error),
        /// The checked raw was removed, but syncing that removal failed.
        Removed(Error),
    }

    /// A retained raw as checked: its size and file identity.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct RetainedRaw {
        byte_len: u64,
        identity: (u64, u64, u64, i64, i64),
    }

    impl RetainedRaw {
        pub(crate) fn byte_len(&self) -> u64 {
            self.byte_len
        }
    }

    // Device, inode, size and modification time; a rename changes only ctime.
    fn retained_identity(stat: &libc::stat) -> (u64, u64, u64, i64, i64) {
        (
            stat.st_dev as u64,
            stat.st_ino as u64,
            stat.st_size as u64,
            stat.st_mtime as i64,
            stat.st_mtime_nsec as i64,
        )
    }

    fn plain_name(name: &str, field: &str) -> Result<CString> {
        if name.is_empty() || name == "." || name == ".." || name.contains('/') {
            return Err(evidence_error(format!("{field} is not a plain file name")));
        }
        CString::new(name).map_err(|_| evidence_error(format!("{field} is invalid")))
    }

    impl NativeRawRetirement {
        pub(crate) fn open(prefix: &Path) -> Result<Self> {
            let prefix = Directory::open_path(prefix)?;
            let name = plain_name(RETIRED_RAW_DIRECTORY, "retired-raw directory")?;
            let created = unsafe { libc::mkdirat(prefix.fd(), name.as_ptr(), 0o700) };
            if created < 0 {
                return Err(io_error(
                    "create the retired-raw directory",
                    io::Error::last_os_error(),
                ));
            }
            sync_directory(&prefix)?;
            let retired = Directory::open_at(&prefix, &name)?;
            Ok(Self {
                prefix,
                retired,
                #[cfg(test)]
                fail_sync_after_unlink: std::sync::atomic::AtomicBool::new(false),
            })
        }

        /// Test only: the next directory sync after a removal fails.
        #[cfg(test)]
        pub(crate) fn fail_next_sync_after_unlink(&self) {
            self.fail_sync_after_unlink
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }

        fn call_directory(&self, run_name: &str) -> Result<Directory> {
            if !run_name.starts_with("call-") {
                return Err(evidence_error("a native run directory name is not call-*"));
            }
            Directory::open_at(&self.prefix, &plain_name(run_name, "native run directory")?)
        }

        /// Hash `run_name/trace.raw` through the anchor and require the
        /// recorded hash, a single link and an unchanged identity while read.
        pub(crate) fn inspect(
            &self,
            run_name: &str,
            expected_sha256: &str,
            cap: u64,
        ) -> Result<RetainedRaw> {
            use sha2::Digest;
            let call = self.call_directory(run_name)?;
            let name = plain_name(RETAINED_RAW_NAME, "retained raw")?;
            let fd = unsafe { libc::openat(call.fd(), name.as_ptr(), REFUSAL_READ_FLAGS) };
            if fd < 0 {
                return Err(io_error("open a retained raw", io::Error::last_os_error()));
            }
            // SAFETY: openat returned an owned descriptor, opened read-only.
            let mut file = unsafe { File::from_raw_fd(fd) };
            let before =
                fstat(file.as_raw_fd()).map_err(|error| io_error("stat a retained raw", error))?;
            if !is_regular_file(&before) || before.st_nlink != 1 || before.st_size as u64 > cap {
                return Err(evidence_error(
                    "a retained raw is not a bounded single-link regular file",
                ));
            }
            let mut digest = sha2::Sha256::new();
            let mut total = 0_u64;
            let mut buffer = vec![0_u8; 1024 * 1024];
            loop {
                let count = file
                    .read(&mut buffer)
                    .map_err(|error| io_error("read a retained raw", error))?;
                if count == 0 {
                    break;
                }
                total += count as u64;
                if total > cap {
                    return Err(evidence_error("a retained raw exceeds its byte cap"));
                }
                digest.update(&buffer[..count]);
            }
            let after = fstat(file.as_raw_fd())
                .map_err(|error| io_error("restat a retained raw", error))?;
            if retained_identity(&before) != retained_identity(&after)
                || total != before.st_size as u64
                || format!("{:x}", digest.finalize()) != expected_sha256
            {
                return Err(evidence_error(
                    "a retained raw does not match its recorded hash and identity",
                ));
            }
            Ok(RetainedRaw {
                byte_len: total,
                identity: retained_identity(&after),
            })
        }

        /// Move the inspected raw into `retired-raws/<retired_name>` without
        /// replacing anything, check that the moved file is the inspected one,
        /// and only then remove it. A replacement is never removed: it stays
        /// in `retired-raws` and the call fails.
        pub(crate) fn retire(
            &self,
            run_name: &str,
            raw: &RetainedRaw,
            retired_name: &str,
        ) -> std::result::Result<(), RetireFailure> {
            self.move_aside_checked(run_name, raw, retired_name)
                .map_err(RetireFailure::Kept)?;
            let to = plain_name(retired_name, "retired raw").map_err(RetireFailure::Kept)?;
            if unsafe { libc::unlinkat(self.retired.fd(), to.as_ptr(), 0) } < 0 {
                return Err(RetireFailure::Kept(io_error(
                    "remove a retired raw",
                    io::Error::last_os_error(),
                )));
            }
            #[cfg(test)]
            if self
                .fail_sync_after_unlink
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Err(RetireFailure::Removed(evidence_error(
                    "injected directory sync failure after a raw removal",
                )));
            }
            sync_directory(&self.retired).map_err(RetireFailure::Removed)
        }

        fn move_aside_checked(
            &self,
            run_name: &str,
            raw: &RetainedRaw,
            retired_name: &str,
        ) -> Result<()> {
            let call = self.call_directory(run_name)?;
            let from = plain_name(RETAINED_RAW_NAME, "retained raw")?;
            let to = plain_name(retired_name, "retired raw")?;
            exclusive_rename(&call, &from, &self.retired, &to)?;
            sync_directory(&call)?;
            sync_directory(&self.retired)?;
            let fd = unsafe { libc::openat(self.retired.fd(), to.as_ptr(), REFUSAL_READ_FLAGS) };
            if fd < 0 {
                return Err(io_error("open a retired raw", io::Error::last_os_error()));
            }
            // SAFETY: openat returned an owned descriptor, opened read-only.
            let file = unsafe { File::from_raw_fd(fd) };
            let moved =
                fstat(file.as_raw_fd()).map_err(|error| io_error("stat a retired raw", error))?;
            drop(file);
            if !is_regular_file(&moved)
                || moved.st_nlink != 1
                || retained_identity(&moved) != raw.identity
            {
                return Err(evidence_error(
                    "a moved raw is not the inspected file; it stays in retired-raws",
                ));
            }
            Ok(())
        }

        /// Create the final removal list beside the raws, sync it and its
        /// directory, and require the retained bytes to read back exactly.
        pub(crate) fn publish_manifest(&self, bytes: &[u8]) -> Result<()> {
            if bytes.len() > MAX_RAW_REMOVAL_MANIFEST_BYTES {
                return Err(evidence_error("raw-removal manifest exceeds its bound"));
            }
            let name = plain_name(RAW_REMOVAL_MANIFEST_NAME, "raw-removal manifest")?;
            let fd = unsafe { libc::openat(self.prefix.fd(), name.as_ptr(), FILE_FLAGS, 0o600) };
            if fd < 0 {
                return Err(io_error(
                    "create the raw-removal manifest",
                    io::Error::last_os_error(),
                ));
            }
            // SAFETY: openat returned an owned, newly created descriptor.
            let file = unsafe { File::from_raw_fd(fd) };
            write_file(&file, bytes)?;
            drop(file);
            sync_directory(&self.prefix)?;
            let actual = read_regular_file_at(&self.prefix, &name, MAX_RAW_REMOVAL_MANIFEST_BYTES)?
                .ok_or_else(|| evidence_error("the raw-removal manifest is missing"))?;
            if actual.bytes != bytes {
                return Err(evidence_error(
                    "the raw-removal manifest does not read back exactly",
                ));
            }
            Ok(())
        }
    }

    #[cfg(target_os = "macos")]
    fn exclusive_rename(
        from_dir: &Directory,
        from: &CStr,
        to_dir: &Directory,
        to: &CStr,
    ) -> Result<()> {
        let moved = unsafe {
            libc::renameatx_np(
                from_dir.fd(),
                from.as_ptr(),
                to_dir.fd(),
                to.as_ptr(),
                libc::RENAME_EXCL,
            )
        };
        if moved < 0 {
            return Err(io_error(
                "move a retained raw aside",
                io::Error::last_os_error(),
            ));
        }
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    fn exclusive_rename(_: &Directory, _: &CStr, _: &Directory, _: &CStr) -> Result<()> {
        Err(evidence_error(
            "raw retirement requires macOS exclusive rename",
        ))
    }

    fn read_regular_file_at(
        parent: &Directory,
        name: &CStr,
        maximum_bytes: usize,
    ) -> Result<Option<OpenedRegularFile>> {
        let fd = unsafe { libc::openat(parent.fd(), name.as_ptr(), RECOVERY_FILE_FLAGS) };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ENOENT) {
                return Ok(None);
            }
            return Err(io_error("open evidence record for recovery", error));
        }
        // SAFETY: openat returned an owned file descriptor.
        let mut file = unsafe { File::from_raw_fd(fd) };
        let bytes = read_open_regular_file(&mut file, maximum_bytes)?;
        Ok(Some(OpenedRegularFile { file, bytes }))
    }

    fn read_refusal_file_at(parent: &Directory, name: &CStr) -> Result<Option<OpenedRegularFile>> {
        let fd = unsafe { libc::openat(parent.fd(), name.as_ptr(), REFUSAL_READ_FLAGS) };
        if fd < 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() == Some(libc::ENOENT) {
                return Ok(None);
            }
            return Err(io_error(
                "open content-addressed refusal for validation",
                error,
            ));
        }
        // SAFETY: openat returned an owned descriptor.
        let mut file = unsafe { File::from_raw_fd(fd) };
        let bytes = read_open_regular_file(&mut file, MAX_NON_LABEL_REFUSAL_BYTES)?;
        Ok(Some(OpenedRegularFile { file, bytes }))
    }

    fn read_open_regular_file(file: &mut File, maximum_bytes: usize) -> Result<Vec<u8>> {
        let stat = fstat(file.as_raw_fd())
            .map_err(|error| io_error("stat evidence record for recovery", error))?;
        if !is_regular_file(&stat) {
            return Err(evidence_error(
                "recovery requires a regular non-symlink evidence file",
            ));
        }
        let length = usize::try_from(stat.st_size)
            .map_err(|_| evidence_error("recovery file size overflows usize"))?;
        if length > maximum_bytes {
            return Err(evidence_error(
                "recovery file exceeds its bounded evidence size",
            ));
        }
        file.seek(SeekFrom::Start(0))
            .map_err(|error| io_error("seek evidence record for recovery", error))?;
        let bytes = read_bounded_record(file, length, maximum_bytes)?;
        let after = fstat(file.as_raw_fd())
            .map_err(|error| io_error("restat evidence record for recovery", error))?;
        if after.st_size != stat.st_size {
            return Err(evidence_error(
                "evidence record changed while recovery validation was reading it",
            ));
        }
        Ok(bytes)
    }

    fn read_bounded_record(
        reader: &mut impl Read,
        expected_length: usize,
        maximum_bytes: usize,
    ) -> Result<Vec<u8>> {
        let limit = u64::try_from(maximum_bytes)
            .ok()
            .and_then(|bytes| bytes.checked_add(1))
            .ok_or_else(|| evidence_error("evidence read limit overflows"))?;
        let mut bytes = Vec::with_capacity(expected_length.min(maximum_bytes));
        // Metadata is a snapshot; cap the actual read even if the file grows
        // after fstat. The extra byte distinguishes exact-size EOF from overflow.
        reader
            .take(limit)
            .read_to_end(&mut bytes)
            .map_err(|error| io_error("read evidence record for recovery", error))?;
        if bytes.len() > maximum_bytes || bytes.len() != expected_length {
            return Err(evidence_error(
                "evidence record changed while recovery validation was reading it",
            ));
        }
        Ok(bytes)
    }

    #[test]
    fn growing_evidence_read_stops_at_the_byte_cap() {
        let mut grown = std::io::Cursor::new(vec![0u8; 64]);
        assert!(read_bounded_record(&mut grown, 4, 8).is_err());
        assert_eq!(grown.position(), 9);
        let mut unchanged = std::io::Cursor::new(vec![1u8; 8]);
        assert_eq!(
            read_bounded_record(&mut unchanged, 8, 8).unwrap(),
            vec![1u8; 8]
        );
        let mut truncated = std::io::Cursor::new(vec![0u8; 3]);
        assert!(read_bounded_record(&mut truncated, 4, 8).is_err());
    }

    fn c_component(component: &OsStr, field: &str) -> Result<CString> {
        let bytes = component.as_bytes();
        if bytes.is_empty() || bytes.len() > 128 || bytes.contains(&0) {
            return Err(evidence_error(format!("{field} is not a safe component")));
        }
        CString::new(bytes).map_err(|_| evidence_error(format!("{field} is not a safe component")))
    }

    fn artifact_key(path: &Path) -> Result<String> {
        String::from_utf8(path.as_os_str().as_bytes().to_vec())
            .map_err(|_| evidence_error("artifact path contains non-UTF-8 bytes"))
    }

    fn create_temporary_file(
        parent: &Directory,
        state: &mut AttemptState,
    ) -> Result<(CString, File)> {
        loop {
            let id = state
                .next_temp_id
                .checked_add(1)
                .ok_or_else(|| evidence_error("temporary file counter overflow"))?;
            state.next_temp_id = id;
            let name = CString::new(format!(".powerscope-tmp-{id}"))
                .map_err(|_| evidence_error("temporary file name is invalid"))?;
            let fd = unsafe { libc::openat(parent.fd(), name.as_ptr(), FILE_FLAGS, 0o600) };
            if fd < 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::EEXIST) {
                    return Err(io_error("create exclusive temporary evidence file", error));
                }
                return Err(io_error("create exclusive temporary evidence file", error));
            }
            // SAFETY: openat returned an owned file descriptor.
            let file = unsafe { File::from_raw_fd(fd) };
            let stat = fstat(file.as_raw_fd())
                .map_err(|error| io_error("stat temporary evidence file", error))?;
            if !is_regular_file(&stat) {
                return Err(evidence_error(
                    "temporary evidence file is not a regular file",
                ));
            }
            return Ok((name, file));
        }
    }

    fn write_file(file: &File, bytes: &[u8]) -> Result<()> {
        let mut writer = file;
        writer
            .write_all(bytes)
            .map_err(|error| io_error("write evidence artifact", error))?;
        file.sync_all()
            .map_err(|error| io_error("sync evidence artifact", error))?;
        Ok(())
    }

    fn sync_directory(directory: &Directory) -> Result<()> {
        let result = unsafe { libc::fsync(directory.fd()) };
        if result < 0 {
            return Err(io_error(
                "sync evidence directory",
                io::Error::last_os_error(),
            ));
        }
        Ok(())
    }

    fn fstat(fd: libc::c_int) -> io::Result<libc::stat> {
        // SAFETY: zeroed is valid for the C stat output structure.
        let mut stat = unsafe { std::mem::zeroed::<libc::stat>() };
        let result = unsafe { libc::fstat(fd, &mut stat) };
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(stat)
        }
    }

    fn is_directory(stat: &libc::stat) -> bool {
        (stat.st_mode as u32 & libc::S_IFMT as u32) == libc::S_IFDIR as u32
    }

    fn is_regular_file(stat: &libc::stat) -> bool {
        (stat.st_mode as u32 & libc::S_IFMT as u32) == libc::S_IFREG as u32
    }

    fn io_error(operation: &str, error: io::Error) -> Error {
        evidence_error(format!("{operation}: {error}"))
    }

    #[cfg(test)]
    mod tests {
        use super::super::super::{
            events::invocation_inventory,
            process::AttemptBudget,
            types::{
                dto, InvocationInventory, InvocationPhase, NonLabelAdmissionRefusalV1,
                R3ReadinessFailureCode, R3ReadinessFailureStage, Result, RunLimits,
            },
        };
        use super::super::{
            canonical_primary_case_ids, hash_bytes, test_case_id, test_identities, Availability,
            CaseId, CaseMetricCheckValues, CaseMetricChecks, CaseMetricValues, CaseMetrics,
            CaseOutcome, CaseResult, DiagnosticGroup, EvidenceHash, FailureCode, InclusiveCheck,
            InvocationArtifactEvidence, InvocationArtifactState, MeasuredSourceRevision,
            R2ClaimLimitValues, R2ClaimLimits, ReadinessBlockerCode, ReadinessEvidence,
            ReportIdentities, ReportIdentityValues, ReportOutcome, ReportPhase, RunReport,
            TimingClassification, MAX_CASE_ARTIFACT_BYTES, MAX_SUMMARY_BYTES,
            REPORT_FORMAT_VERSION, TASK5_SOURCE_AUDIT_SHA256,
        };
        use super::{
            new_attempt, new_attempt_creating_root, open_existing_attempt,
            publish_non_label_admission_refusal, publish_non_label_admission_refusal_for_test,
            PublicationFault, RepositoryEvidenceAnchor, SummaryRecovery,
        };
        use std::{
            collections::{BTreeMap, BTreeSet},
            ffi::CString,
            fs,
            os::unix::ffi::OsStrExt,
            os::unix::fs::symlink,
            os::unix::fs::PermissionsExt,
            path::{Path, PathBuf},
            sync::atomic::{AtomicU64, Ordering},
            time::{SystemTime, UNIX_EPOCH},
        };

        struct TestRoot {
            path: PathBuf,
        }

        impl TestRoot {
            fn new() -> Self {
                static NEXT: AtomicU64 = AtomicU64::new(0);
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .expect("clock before epoch")
                    .as_nanos();
                let path = std::env::current_dir()
                    .expect("read evidence test cwd")
                    .join(format!(
                        "powerscope-evidence-{}-{}-{}",
                        std::process::id(),
                        stamp,
                        NEXT.fetch_add(1, Ordering::Relaxed)
                    ));
                fs::create_dir(&path).expect("create evidence test root");
                Self { path }
            }
        }

        impl Drop for TestRoot {
            fn drop(&mut self) {
                // Large synthetic phase trees can expose a transient
                // ENOTEMPTY while their final directory entries settle on
                // macOS. Retry the best-effort test cleanup so verification
                // does not leave generated trees in the worktree.
                for _ in 0..3 {
                    if fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                        break;
                    }
                }
            }
        }

        #[test]
        fn read_anchor_is_read_only_bounded_and_rejects_links_and_escape() {
            let root = TestRoot::new();
            fs::create_dir(root.path.join("retained")).unwrap();
            fs::write(root.path.join("retained/summary.json"), b"retained").unwrap();
            let anchor = super::ReadAnchor::open(&root.path).unwrap();
            assert_eq!(
                anchor.read(Path::new("retained/summary.json"), 8).unwrap(),
                b"retained"
            );
            assert!(anchor.read(Path::new("retained/summary.json"), 7).is_err());
            for path in [
                "../retained/summary.json",
                "retained/../retained/summary.json",
                "/etc/passwd",
                "retained",
            ] {
                assert!(anchor.read(Path::new(path), 1024).is_err());
            }
            symlink(root.path.join("retained"), root.path.join("linked")).unwrap();
            symlink(
                root.path.join("retained/summary.json"),
                root.path.join("file-link"),
            )
            .unwrap();
            assert!(super::ReadAnchor::open(&root.path.join("linked")).is_err());
            assert!(anchor.read(Path::new("linked/summary.json"), 8).is_err());
            assert!(anchor.read(Path::new("file-link"), 8).is_err());
            fs::hard_link(
                root.path.join("retained/summary.json"),
                root.path.join("hard-link"),
            )
            .unwrap();
            assert!(anchor.read(Path::new("hard-link"), 8).is_err());
            assert!(anchor.read(Path::new("retained/summary.json"), 8).is_err());
        }

        #[test]
        fn read_anchor_stays_on_the_original_directory_after_root_replacement() {
            let root = TestRoot::new();
            fs::create_dir(root.path.join("retained")).unwrap();
            fs::write(root.path.join("retained/proof.json"), b"original").unwrap();
            let anchor = super::ReadAnchor::open(&root.path.join("retained")).unwrap();
            fs::rename(root.path.join("retained"), root.path.join("moved")).unwrap();
            fs::create_dir(root.path.join("retained")).unwrap();
            fs::write(root.path.join("retained/proof.json"), b"replacement").unwrap();
            assert_eq!(
                anchor.read(Path::new("proof.json"), 64).unwrap(),
                b"original"
            );
        }

        fn invocation_phase(phase: ReportPhase) -> InvocationPhase {
            match phase {
                ReportPhase::Readiness => InvocationPhase::Readiness,
                ReportPhase::Calibration => InvocationPhase::Calibration,
                ReportPhase::Acceptance => InvocationPhase::Acceptance,
            }
        }

        #[test]
        fn r3_non_label_refusal_is_content_addressed_and_collision_safe() {
            let _: fn(&RepositoryEvidenceAnchor, &NonLabelAdmissionRefusalV1) -> Result<PathBuf> =
                publish_non_label_admission_refusal;
            let root = TestRoot::new();
            let anchor = RepositoryEvidenceAnchor::for_test(&root.path)
                .expect("retain the synthetic repository descriptor");
            let refusal = NonLabelAdmissionRefusalV1::try_root_failure(
                R3ReadinessFailureStage::Admission,
                R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
                None,
                None,
                None,
            )
            .expect("synthetic pre-manifest refusal is canonical");

            let path = publish_non_label_admission_refusal_for_test(&anchor, &refusal)
                .expect("first content-addressed refusal is created");
            let expected_path = Path::new("scratch/cell-current/admission-refusals")
                .join(format!("{}.json", refusal.sha256().as_str()));
            assert_eq!(path, expected_path);
            let stored_path = root.path.join(&path);
            assert_eq!(fs::read(&stored_path).unwrap(), refusal.canonical_bytes());
            fs::set_permissions(&stored_path, fs::Permissions::from_mode(0o400))
                .expect("make the existing refusal read-only");
            assert_eq!(
                publish_non_label_admission_refusal_for_test(&anchor, &refusal)
                    .expect("an identical create-new collision is accepted"),
                path
            );

            fs::set_permissions(&stored_path, fs::Permissions::from_mode(0o600))
                .expect("restore test write permission");
            fs::write(&stored_path, b"foreign").expect("replace bytes without changing the name");
            assert!(
                publish_non_label_admission_refusal_for_test(&anchor, &refusal).is_err(),
                "a non-identical create-new collision must fail closed"
            );
        }

        #[test]
        fn r3_non_label_refusal_rejects_symlink_and_wrong_type_collisions() {
            let refusal = NonLabelAdmissionRefusalV1::try_root_failure(
                R3ReadinessFailureStage::Admission,
                R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
                None,
                None,
                None,
            )
            .expect("synthetic pre-manifest refusal is canonical");
            let filename = format!("{}.json", refusal.sha256().as_str());

            let symlink_root = TestRoot::new();
            let symlink_anchor = RepositoryEvidenceAnchor::for_test(&symlink_root.path)
                .expect("retain the symlink-test repository descriptor");
            let symlink_refusal_root = symlink_root
                .path
                .join("scratch/cell-current/admission-refusals");
            fs::create_dir_all(&symlink_refusal_root).expect("create symlink collision root");
            let outside = symlink_root.path.join("outside.json");
            fs::write(&outside, refusal.canonical_bytes()).expect("write symlink target");
            symlink(&outside, symlink_refusal_root.join(&filename))
                .expect("create symlink collision");
            assert!(
                publish_non_label_admission_refusal_for_test(&symlink_anchor, &refusal).is_err(),
                "a symlink collision must fail closed"
            );

            let directory_root = TestRoot::new();
            let directory_anchor = RepositoryEvidenceAnchor::for_test(&directory_root.path)
                .expect("retain the directory-test repository descriptor");
            let directory_refusal_root = directory_root
                .path
                .join("scratch/cell-current/admission-refusals");
            fs::create_dir_all(&directory_refusal_root).expect("create directory collision root");
            fs::create_dir(directory_refusal_root.join(&filename))
                .expect("create wrong-type collision");
            assert!(
                publish_non_label_admission_refusal_for_test(&directory_anchor, &refusal).is_err(),
                "a directory collision must fail closed"
            );

            let fifo_root = TestRoot::new();
            let fifo_anchor = RepositoryEvidenceAnchor::for_test(&fifo_root.path)
                .expect("retain the FIFO-test repository descriptor");
            let fifo_refusal_root = fifo_root
                .path
                .join("scratch/cell-current/admission-refusals");
            fs::create_dir_all(&fifo_refusal_root).expect("create FIFO collision root");
            let fifo_path = fifo_refusal_root.join(&filename);
            let fifo_name = CString::new(fifo_path.as_os_str().as_bytes()).unwrap();
            assert_eq!(unsafe { libc::mkfifo(fifo_name.as_ptr(), 0o600) }, 0);
            assert!(
                publish_non_label_admission_refusal_for_test(&fifo_anchor, &refusal).is_err(),
                "a FIFO collision must fail closed without blocking"
            );
        }

        #[test]
        fn r3_non_label_refusal_stays_under_the_retained_repository_descriptor() {
            let root = TestRoot::new();
            let repository = root.path.join("repository");
            let moved_repository = root.path.join("moved-repository");
            fs::create_dir(&repository).expect("create synthetic repository");
            let anchor = RepositoryEvidenceAnchor::for_test(&repository)
                .expect("retain the original repository descriptor");
            fs::rename(&repository, &moved_repository).expect("move the anchored repository");
            fs::create_dir(&repository).expect("create a path replacement");
            let refusal = NonLabelAdmissionRefusalV1::try_root_failure(
                R3ReadinessFailureStage::Admission,
                R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
                None,
                None,
                None,
            )
            .expect("synthetic refusal is canonical");

            let published = publish_non_label_admission_refusal_for_test(&anchor, &refusal)
                .expect("publish through retained repository descriptor");
            let relative = Path::new("scratch/cell-current/admission-refusals")
                .join(format!("{}.json", refusal.sha256().as_str()));
            assert_eq!(published, relative);
            assert_eq!(
                fs::read(moved_repository.join(&relative)).unwrap(),
                refusal.canonical_bytes()
            );
            assert!(!repository.join(relative).exists());
        }

        fn canonical(phase: ReportPhase) -> (InvocationInventory, Vec<CaseId>) {
            let inventory = invocation_inventory(invocation_phase(phase))
                .expect("the synthetic canonical phase inventory is available");
            let ids = canonical_primary_case_ids(phase, &inventory)
                .expect("the canonical phase inventory has ordered case groups");
            (inventory, ids)
        }

        fn phase_name(phase: ReportPhase) -> &'static str {
            match phase {
                ReportPhase::Readiness => "readiness",
                ReportPhase::Calibration => "calibration",
                ReportPhase::Acceptance => "acceptance",
            }
        }

        fn phase_invocation_count(phase: ReportPhase) -> u64 {
            match phase {
                ReportPhase::Readiness => 756,
                ReportPhase::Calibration => 6_804,
                ReportPhase::Acceptance => 3_024,
            }
        }

        fn summary_budget(phase: ReportPhase, attempt_byte_cap: u64) -> AttemptBudget {
            let limits = RunLimits::new(
                dto::RunLimitsDto {
                    per_child_wall_timeout_s: 1,
                    total_attempt_wall_timeout_s: 2,
                    term_grace_s: 1,
                    post_kill_reap_s: 1,
                    per_stream_byte_cap: 1,
                    raw_byte_cap: 1,
                    maximum_samples: 1,
                    artifact_byte_cap: u64::try_from(MAX_CASE_ARTIFACT_BYTES)
                        .expect("ordinary artifact cap fits u64"),
                    attempt_byte_cap,
                    maximum_child_invocations: phase_invocation_count(phase),
                },
                phase_name(phase),
            )
            .expect("synthetic phase storage limits are valid");
            AttemptBudget::try_new(&limits).expect("synthetic summary budget is valid")
        }

        fn expected_artifacts(
            inventory: &InvocationInventory,
            bytes: &[u8],
        ) -> Vec<InvocationArtifactEvidence> {
            let artifact_sha256 = hash_bytes(bytes);
            let deck_sha256 = hash_bytes(b"actual launched deck");
            vec![
                InvocationArtifactEvidence::launched(artifact_sha256, deck_sha256);
                inventory.keys().len()
            ]
        }

        fn available_hash(character: char) -> Availability<EvidenceHash> {
            Availability::value(
                EvidenceHash::try_new(character.to_string().repeat(64), "synthetic hash")
                    .expect("synthetic hash is valid"),
            )
        }

        fn invalid_case(case_id: CaseId, failure_code: FailureCode) -> CaseResult {
            CaseResult::try_new(
                case_id,
                false,
                CaseOutcome::Invalid,
                failure_code,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unavailable,
                Availability::unavailable(),
                Availability::unavailable(),
            )
            .expect("synthetic invalid case is valid")
        }

        fn passing_case(case_id: CaseId) -> CaseResult {
            CaseResult::try_new(
                case_id,
                true,
                CaseOutcome::Pass,
                FailureCode::None,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unavailable,
                available_hash('6'),
                Availability::unavailable(),
            )
            .expect("synthetic passing readiness or calibration case is valid")
        }

        fn failing_case(case_id: CaseId) -> CaseResult {
            CaseResult::try_new(
                case_id,
                true,
                CaseOutcome::Fail,
                FailureCode::ModelLimitExceeded,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unavailable,
                available_hash('7'),
                Availability::unavailable(),
            )
            .expect("synthetic failing calibration case is valid")
        }

        fn complete_metric_values(value: f64) -> CaseMetrics {
            let available = || Availability::value(value);
            CaseMetrics::try_new(CaseMetricValues {
                total_signed_energy_error_j: available(),
                total_signed_energy_error_normalized: available(),
                initial_endpoint_error_a: available(),
                final_endpoint_error_a: available(),
                signed_excess_energy_error_j: available(),
                signed_excess_energy_error_normalized: available(),
                integrated_absolute_current_error_c: available(),
                integrated_absolute_current_error_normalized: available(),
                maximum_absolute_current_error_a: available(),
                maximum_absolute_current_error_normalized: available(),
                t10_error_s: available(),
                t50_error_s: available(),
                t90_error_s: available(),
                peak_current_error_a: available(),
                peak_time_error_s: available(),
            })
            .expect("complete synthetic metrics are valid")
        }

        fn complete_checks(value: f64, limit: f64) -> CaseMetricChecks {
            let check = || {
                InclusiveCheck::try_new(value, limit, "synthetic metric check")
                    .expect("synthetic inclusive check is valid")
            };
            CaseMetricChecks::try_new(CaseMetricCheckValues {
                total_signed_energy_error_j: check(),
                total_signed_energy_error_normalized: check(),
                initial_endpoint_error_a: check(),
                final_endpoint_error_a: check(),
                signed_excess_energy_error_j: check(),
                signed_excess_energy_error_normalized: check(),
                integrated_absolute_current_error_c: check(),
                integrated_absolute_current_error_normalized: check(),
                maximum_absolute_current_error_a: check(),
                maximum_absolute_current_error_normalized: check(),
                t10_error_s: check(),
                t50_error_s: check(),
                t90_error_s: check(),
            })
            .expect("complete synthetic checks are valid")
        }

        fn complete_limits(value: f64) -> R2ClaimLimits {
            let available = || Availability::value(value);
            R2ClaimLimits::try_new(R2ClaimLimitValues {
                total_signed_energy_error_j: available(),
                total_signed_energy_error_normalized: available(),
                initial_endpoint_error_a: available(),
                final_endpoint_error_a: available(),
                signed_excess_energy_error_j: available(),
                signed_excess_energy_error_normalized: available(),
                integrated_absolute_current_error_c: available(),
                integrated_absolute_current_error_normalized: available(),
                maximum_absolute_current_error_a: available(),
                maximum_absolute_current_error_normalized: available(),
                t10_error_s: available(),
                t50_error_s: available(),
                t90_error_s: available(),
                charge_floor_c: available(),
                current_floor_a: available(),
                timing_noise_floor_c: available(),
                baseline_factor: Availability::value(10.0),
            })
            .expect("complete synthetic claim limits are valid")
        }

        fn calibration_identities() -> ReportIdentities {
            let mut identities = test_identities();
            identities.model_sha256 = available_hash('8');
            identities
        }

        fn acceptance_identities() -> ReportIdentities {
            ReportIdentities::try_new(ReportIdentityValues {
                input_manifest_sha256: EvidenceHash::try_new("a".repeat(64), "input")
                    .expect("valid input hash"),
                profile_sha256: EvidenceHash::try_new("b".repeat(64), "profile")
                    .expect("valid profile hash"),
                source_snapshot_sha256: EvidenceHash::try_new("c".repeat(64), "source")
                    .expect("valid source hash"),
                tool_sha256: EvidenceHash::try_new("e".repeat(64), "tool")
                    .expect("valid tool hash"),
                model_sha256: available_hash('f'),
                acceptance_contract_sha256: available_hash('0'),
                approval_sha256: available_hash('1'),
                measured_source_revision: MeasuredSourceRevision::try_new("2".repeat(40))
                    .expect("valid measured source revision"),
            })
            .expect("complete synthetic identities are valid")
        }

        fn diagnostics_for(cases: &[CaseResult]) -> Vec<DiagnosticGroup> {
            let mut groups = BTreeMap::<FailureCode, BTreeSet<CaseId>>::new();
            for case in cases {
                if case.failure_code() != FailureCode::None {
                    groups
                        .entry(case.failure_code())
                        .or_default()
                        .insert(case.case_id().clone());
                }
            }
            groups
                .into_iter()
                .map(|(failure_code, case_ids)| {
                    DiagnosticGroup::try_new(failure_code, case_ids.into_iter().collect())
                        .expect("synthetic diagnostic group is valid")
                })
                .collect()
        }

        #[allow(clippy::too_many_arguments)]
        fn build_report(
            phase: ReportPhase,
            outcome: ReportOutcome,
            identities: ReportIdentities,
            inventory: &InvocationInventory,
            artifacts: Vec<InvocationArtifactEvidence>,
            cases: Vec<CaseResult>,
            diagnostics: Vec<DiagnosticGroup>,
            limits: R2ClaimLimits,
        ) -> super::super::Result<RunReport> {
            let launched = artifacts
                .iter()
                .filter(|artifact| artifact.state == InvocationArtifactState::Launched)
                .count();
            let launched =
                u64::try_from(launched).expect("synthetic launched invocation count fits u64");
            RunReport::try_new(
                REPORT_FORMAT_VERSION,
                phase,
                outcome,
                launched,
                identities,
                Availability::unavailable(),
                inventory,
                artifacts,
                cases,
                diagnostics,
                limits,
                vec!["private diagnostic must not be portable".to_owned()],
            )
        }

        fn readiness_blocked_report() -> RunReport {
            RunReport::valid_for_test()
        }

        fn readiness_ready_report() -> RunReport {
            let (inventory, ids) = canonical(ReportPhase::Readiness);
            let cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            build_report(
                ReportPhase::Readiness,
                ReportOutcome::Ready,
                test_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                Vec::new(),
                R2ClaimLimits::unavailable(),
            )
            .expect("complete synthetic readiness report is valid")
        }

        #[test]
        fn deck_identity_is_unavailable_only_for_zero_launch_blocked_readiness() {
            let (inventory, ids) = canonical(ReportPhase::Readiness);
            let cases = ids
                .iter()
                .cloned()
                .map(|case_id| invalid_case(case_id, FailureCode::RuntimeProofMissing))
                .collect::<Vec<_>>();
            let diagnostics = diagnostics_for(&cases);
            let unrun = inventory
                .keys()
                .iter()
                .map(|_| InvocationArtifactEvidence::unrun())
                .collect::<Vec<_>>();
            let readiness_evidence = Availability::value(
                ReadinessEvidence::try_new(
                    EvidenceHash::try_new(
                        TASK5_SOURCE_AUDIT_SHA256.to_owned(),
                        "Task 5 source audit sha256",
                    )
                    .expect("pinned Task 5 source audit hash is valid"),
                    vec![
                        ReadinessBlockerCode::SourceRecipeUnapproved,
                        ReadinessBlockerCode::TtModelSectionUnproven,
                        ReadinessBlockerCode::ScaleConventionUnproven,
                        ReadinessBlockerCode::LibertyLicenseUnproven,
                        ReadinessBlockerCode::EffectiveMaximumTimestepUnproven,
                        ReadinessBlockerCode::EffectiveCompatibilityUnproven,
                    ],
                )
                .expect("ordered exact source-audit blockers are valid"),
            );

            let blocked = RunReport::try_new(
                REPORT_FORMAT_VERSION,
                ReportPhase::Readiness,
                ReportOutcome::Blocked,
                0,
                test_identities(),
                readiness_evidence.clone(),
                &inventory,
                unrun.clone(),
                cases.clone(),
                diagnostics.clone(),
                R2ClaimLimits::unavailable(),
                vec!["private diagnostic must not be portable".to_owned()],
            );
            let blocked = blocked.expect(
                "zero-call blocked readiness keeps deck and invocation artifacts unavailable",
            );
            assert!(blocked.artifact_bindings().is_empty());
            let summary: serde_json::Value = serde_json::from_slice(
                blocked
                    .prepare_summary()
                    .expect("blocked summary prepares without unrun artifact files")
                    .bytes(),
            )
            .expect("portable blocked summary is JSON");
            let first = &summary["expected_invocation_artifacts"][0];
            assert_eq!(first["state"], "unrun");
            assert_eq!(first["artifact_sha256"]["availability"], "unavailable");
            assert_eq!(first["deck_sha256"]["availability"], "unavailable");

            let ready_cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            assert!(
                RunReport::try_new(
                    REPORT_FORMAT_VERSION,
                    ReportPhase::Readiness,
                    ReportOutcome::Ready,
                    0,
                    test_identities(),
                    readiness_evidence.clone(),
                    &inventory,
                    unrun.clone(),
                    ready_cases,
                    Vec::new(),
                    R2ClaimLimits::unavailable(),
                    vec!["private diagnostic must not be portable".to_owned()],
                )
                .is_err(),
                "READY must not accept an unavailable deck identity"
            );

            assert!(
                RunReport::try_new(
                    REPORT_FORMAT_VERSION,
                    ReportPhase::Readiness,
                    ReportOutcome::Blocked,
                    1,
                    test_identities(),
                    readiness_evidence,
                    &inventory,
                    unrun,
                    cases,
                    diagnostics,
                    R2ClaimLimits::unavailable(),
                    vec!["private diagnostic must not be portable".to_owned()],
                )
                .is_err(),
                "a claimed launch cannot use unrun deck artifacts or a planned hash"
            );
        }

        #[test]
        fn readiness_evidence_is_exact_ordered_and_readiness_only() {
            let audit = EvidenceHash::try_new(
                TASK5_SOURCE_AUDIT_SHA256.to_owned(),
                "Task 5 source audit sha256",
            )
            .expect("pinned Task 5 source audit hash is valid");
            let evidence = ReadinessEvidence::try_new(
                audit.clone(),
                vec![
                    ReadinessBlockerCode::SourceRecipeUnapproved,
                    ReadinessBlockerCode::TtModelSectionUnproven,
                    ReadinessBlockerCode::ScaleConventionUnproven,
                ],
            )
            .expect("ordered known blocker codes are valid");
            assert_eq!(
                evidence
                    .blockers()
                    .iter()
                    .map(|code| code.as_str())
                    .collect::<Vec<_>>(),
                vec![
                    "source_recipe_unapproved",
                    "tt_model_section_unproven",
                    "scale_convention_unproven",
                ]
            );
            let portable = serde_json::to_string(&evidence)
                .expect("typed readiness evidence serializes without raw diagnostics");
            assert!(!portable.contains('/') && !portable.contains("local path"));

            assert!(ReadinessEvidence::try_new(audit.clone(), Vec::new()).is_err());
            assert!(ReadinessEvidence::try_new(
                audit.clone(),
                vec![
                    ReadinessBlockerCode::SourceRecipeUnapproved,
                    ReadinessBlockerCode::SourceRecipeUnapproved,
                ],
            )
            .is_err());
            assert!(ReadinessEvidence::try_new(
                audit.clone(),
                vec![
                    ReadinessBlockerCode::ScaleConventionUnproven,
                    ReadinessBlockerCode::TtModelSectionUnproven,
                ],
            )
            .is_err());
            assert!(ReadinessEvidence::try_new(
                EvidenceHash::try_new("0".repeat(64), "wrong source audit")
                    .expect("well-formed but unapproved hash"),
                vec![ReadinessBlockerCode::SourceRecipeUnapproved],
            )
            .is_err());

            let mut missing = readiness_blocked_report();
            missing.readiness = Availability::unavailable();
            assert!(missing.validate().is_err());

            let mut ready = readiness_ready_report();
            ready.readiness = Availability::value(evidence.clone());
            assert!(ready.validate().is_err());

            let mut calibration = calibration_pass_report();
            calibration.readiness = Availability::value(evidence);
            assert!(calibration.validate().is_err());
        }

        #[test]
        fn readiness_evidence_binds_the_reviewed_candidate_inventory_and_recipe_state() {
            let audit = EvidenceHash::try_new(
                TASK5_SOURCE_AUDIT_SHA256.to_owned(),
                "Task 5 source audit sha256",
            )
            .expect("pinned Task 5 source audit hash is valid");
            let evidence = ReadinessEvidence::try_new(
                audit,
                vec![ReadinessBlockerCode::TtModelSectionUnproven],
            )
            .expect("a closed readiness blocker is valid evidence");
            let portable = serde_json::to_value(evidence)
                .expect("readiness evidence serializes as portable JSON");

            assert_eq!(
                portable["source_audit_sha256"],
                "9332faae6c7d7a818ab4819bead348bc2aa1f1995d9bf65c7b61f0ddb0f71b4e"
            );
            assert_eq!(
                portable["source_inventory_sha256"],
                "76e8bd0a6869c76720641c94fad3cac9c621d4799640c91eb3cda2caf7f9f40c"
            );
            assert_eq!(portable["native_recipe_approved"], false);
        }

        fn calibration_pass_report() -> RunReport {
            let (inventory, ids) = canonical(ReportPhase::Calibration);
            let cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            build_report(
                ReportPhase::Calibration,
                ReportOutcome::Pass,
                calibration_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                Vec::new(),
                R2ClaimLimits::unavailable(),
            )
            .expect("complete synthetic calibration report is valid")
        }

        fn acceptance_invalid_report() -> RunReport {
            let (inventory, ids) = canonical(ReportPhase::Acceptance);
            let cases = ids
                .iter()
                .cloned()
                .map(|case_id| invalid_case(case_id, FailureCode::NotRun))
                .collect::<Vec<_>>();
            let diagnostics = diagnostics_for(&cases);
            build_report(
                ReportPhase::Acceptance,
                ReportOutcome::Invalid,
                acceptance_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                diagnostics,
                complete_limits(1.0),
            )
            .expect("complete synthetic invalid acceptance report is valid")
        }

        fn acceptance_pass_case(case_id: CaseId) -> CaseResult {
            CaseResult::try_new(
                case_id,
                true,
                CaseOutcome::Pass,
                FailureCode::None,
                complete_metric_values(0.0),
                complete_checks(0.0, 1.0),
                TimingClassification::Active,
                available_hash('3'),
                available_hash('4'),
            )
            .expect("complete synthetic acceptance case is valid")
        }

        fn acceptance_pass_report(limits: R2ClaimLimits) -> RunReport {
            let (inventory, ids) = canonical(ReportPhase::Acceptance);
            let cases = ids
                .iter()
                .cloned()
                .map(acceptance_pass_case)
                .collect::<Vec<_>>();
            build_report(
                ReportPhase::Acceptance,
                ReportOutcome::Pass,
                acceptance_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                Vec::new(),
                limits,
            )
            .expect("complete synthetic acceptance pass report is valid")
        }

        fn widest_metrics(number: f64) -> CaseMetrics {
            let value = || Availability::value(number);
            CaseMetrics::try_new(CaseMetricValues {
                total_signed_energy_error_j: value(),
                total_signed_energy_error_normalized: value(),
                initial_endpoint_error_a: value(),
                final_endpoint_error_a: value(),
                signed_excess_energy_error_j: value(),
                signed_excess_energy_error_normalized: value(),
                integrated_absolute_current_error_c: value(),
                integrated_absolute_current_error_normalized: value(),
                maximum_absolute_current_error_a: value(),
                maximum_absolute_current_error_normalized: value(),
                t10_error_s: value(),
                t50_error_s: value(),
                t90_error_s: value(),
                peak_current_error_a: value(),
                peak_time_error_s: value(),
            })
            .expect("widest finite synthetic metrics are valid")
        }

        fn widest_checks(number: f64) -> CaseMetricChecks {
            let check = || {
                InclusiveCheck::try_new(number, number, "widest synthetic metric check")
                    .expect("widest finite synthetic inclusive check is valid")
            };
            CaseMetricChecks::try_new(CaseMetricCheckValues {
                total_signed_energy_error_j: check(),
                total_signed_energy_error_normalized: check(),
                initial_endpoint_error_a: check(),
                final_endpoint_error_a: check(),
                signed_excess_energy_error_j: check(),
                signed_excess_energy_error_normalized: check(),
                integrated_absolute_current_error_c: check(),
                integrated_absolute_current_error_normalized: check(),
                maximum_absolute_current_error_a: check(),
                maximum_absolute_current_error_normalized: check(),
                t10_error_s: check(),
                t50_error_s: check(),
                t90_error_s: check(),
            })
            .expect("widest finite synthetic checks are valid")
        }

        fn permitted_failure_codes() -> [FailureCode; 10] {
            [
                FailureCode::NotRun,
                FailureCode::ReferenceInvalid,
                FailureCode::RuntimeProofMissing,
                FailureCode::ProcessFailed,
                FailureCode::IdentityChanged,
                FailureCode::ResourceExhausted,
                FailureCode::TraceInvalid,
                FailureCode::MetricsUnavailable,
                FailureCode::ModelLimitExceeded,
                FailureCode::ArtifactMismatch,
            ]
        }

        fn widest_calibration_case(
            case_id: CaseId,
            failure_code: FailureCode,
            number: f64,
        ) -> CaseResult {
            let (valid_reference, outcome, timing) = match failure_code {
                FailureCode::ModelLimitExceeded => {
                    (true, CaseOutcome::Fail, TimingClassification::Unavailable)
                }
                FailureCode::MetricsUnavailable => {
                    (true, CaseOutcome::Invalid, TimingClassification::Unresolved)
                }
                FailureCode::None => unreachable!("the diagnostic maximum excludes success"),
                _ => (
                    false,
                    CaseOutcome::Invalid,
                    TimingClassification::Unavailable,
                ),
            };
            CaseResult::try_new(
                case_id,
                valid_reference,
                outcome,
                failure_code,
                widest_metrics(number),
                widest_checks(number),
                timing,
                available_hash('9'),
                Availability::unavailable(),
            )
            .expect("widest valid synthetic calibration row is valid")
        }

        fn conservative_maximum_calibration_report(
            number: f64,
        ) -> (RunReport, Vec<DiagnosticGroup>) {
            let (inventory, ids) = canonical(ReportPhase::Calibration);
            let all_groups = permitted_failure_codes()
                .into_iter()
                .map(|failure_code| {
                    DiagnosticGroup::try_new(failure_code, ids.clone())
                        .expect("a full synthetic diagnostic group is structurally valid")
                })
                .collect::<Vec<_>>();
            let failure_code = all_groups
                .iter()
                .max_by_key(|group| {
                    serde_json::to_vec(group)
                        .expect("a diagnostic group is portable JSON")
                        .len()
                })
                .expect("at least one permitted failure code exists")
                .failure_code;
            let cases = ids
                .iter()
                .cloned()
                .map(|case_id| widest_calibration_case(case_id, failure_code, number))
                .collect::<Vec<_>>();
            let report = build_report(
                ReportPhase::Calibration,
                ReportOutcome::Invalid,
                calibration_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                vec![DiagnosticGroup::try_new(failure_code, ids)
                    .expect("the selected full diagnostic group is valid")],
                R2ClaimLimits::unavailable(),
            )
            .expect("full widest synthetic calibration report is valid");
            (report, all_groups)
        }

        fn write_report_artifacts(attempt: &super::Attempt, report: &RunReport, bytes: &[u8]) {
            for expected in report
                .expected_invocation_artifacts()
                .iter()
                .filter(|expected| expected.state == InvocationArtifactState::Launched)
            {
                attempt
                    .write_new(expected.artifact_path().as_path(), bytes)
                    .expect("write a complete synthetic case artifact inventory");
            }
        }

        fn case_bytes(root: &TestRoot, label: &str, report: &RunReport) -> Vec<u8> {
            fs::read(
                root.path.join(label).join(
                    report.expected_invocation_artifacts()[0]
                        .artifact_path()
                        .as_path(),
                ),
            )
            .expect("read case artifact")
        }

        #[test]
        fn canonical_phase_inventories_have_the_fixed_case_shapes() {
            let readiness = canonical(ReportPhase::Readiness);
            let calibration = canonical(ReportPhase::Calibration);
            let acceptance = canonical(ReportPhase::Acceptance);
            assert_eq!(readiness.0.keys().len(), 756);
            assert_eq!(calibration.0.keys().len(), 6_804);
            assert_eq!(acceptance.0.keys().len(), 3_024);
            assert_eq!(readiness.1.len(), 84);
            assert_eq!(calibration.1.len(), 756);
            assert_eq!(acceptance.1.len(), 336);
        }

        #[test]
        fn conservative_maximum_calibration_summary_fits_the_bounded_summary_cap() {
            const MAX_FINITE_JSON_F64_BYTES: usize = 24;
            const NUMERIC_FIELDS_PER_CALIBRATION_CASE: usize = 15 + 13;
            let number = f64::MIN_POSITIVE;
            let number_bytes = serde_json::to_vec(&number)
                .expect("finite synthetic number serializes")
                .len();
            assert!(number_bytes <= MAX_FINITE_JSON_F64_BYTES);

            let (report, all_full_diagnostic_groups) =
                conservative_maximum_calibration_report(number);
            assert_eq!(report.expected_cases().len(), 756);
            assert_eq!(report.expected_invocation_artifacts().len(), 6_804);
            assert_eq!(
                report.identities.measured_source_revision.as_str().len(),
                40
            );
            assert_eq!(report.identities.input_manifest_sha256.as_str().len(), 64);
            assert_eq!(report.identities.model_sha256.as_ref().is_available(), true);

            let body = serde_json::to_vec(&report).expect("maximal report serializes");
            let actual_diagnostics = serde_json::to_vec(&report.diagnostics)
                .expect("selected diagnostic group serializes");
            let full_diagnostic_upper = serde_json::to_vec(&all_full_diagnostic_groups)
                .expect("every permitted full diagnostic group serializes");
            let commit_overhead = b",\"commit\":{\"report_sha256\":\"".len()
                + 64
                + b"\",\"inventory_sha256\":\"".len()
                + 64
                + b"\"}}".len();
            let actual_complete = body
                .len()
                .checked_sub(1)
                .and_then(|length| length.checked_add(commit_overhead))
                .expect("complete maximal summary size fits usize");
            let numeric_slack = report
                .cases()
                .len()
                .checked_mul(NUMERIC_FIELDS_PER_CALIBRATION_CASE)
                .and_then(|count| count.checked_mul(MAX_FINITE_JSON_F64_BYTES - number_bytes))
                .expect("finite-number upper-bound slack fits usize");
            let conservative_upper = actual_complete
                .checked_sub(actual_diagnostics.len())
                .and_then(|length| length.checked_add(full_diagnostic_upper.len()))
                .and_then(|length| length.checked_add(numeric_slack))
                .expect("conservative maximum summary size fits usize");
            eprintln!(
                "maximal calibration actual={actual_complete} diagnostic_upper={} numeric_slack={numeric_slack} conservative_upper={conservative_upper}",
                full_diagnostic_upper.len()
            );
            assert!(
                super::super::ensure_summary_within_cap(conservative_upper).is_ok(),
                "the summary cap must cover a conservative maximum valid calibration report"
            );
            let prepared = report
                .prepare_summary()
                .expect("the conservative maximum report is actually publishable");
            assert_eq!(prepared.len(), actual_complete);
            assert!(super::super::ensure_summary_within_cap(MAX_SUMMARY_BYTES).is_ok());
            assert!(super::super::ensure_summary_within_cap(
                MAX_SUMMARY_BYTES
                    .checked_add(1)
                    .expect("fixed summary cap has a one-byte successor")
            )
            .is_err());
        }

        #[test]
        fn qualification_summary_uses_prepaid_summary_cap_and_closes_attempt() {
            let root = TestRoot::new();
            let attempt = new_attempt(&root.path, "qualification-summary").unwrap();
            let bytes = vec![b' '; MAX_CASE_ARTIFACT_BYTES + 1];
            assert!(attempt
                .write_new(Path::new("ordinary.json"), &bytes)
                .is_err());
            attempt
                .publish_preparation_qualification_summary(&bytes)
                .unwrap();
            assert_eq!(
                std::fs::read(
                    root.path
                        .join("qualification-summary/qualification-result.json")
                )
                .unwrap(),
                bytes
            );
            assert!(attempt.write_new(Path::new("late.json"), b"late").is_err());
            assert!(attempt
                .publish_preparation_qualification_summary(b"duplicate")
                .is_err());
        }

        #[test]
        fn qualification_summary_refuses_above_summary_cap_without_a_file() {
            let root = TestRoot::new();
            let attempt = new_attempt(&root.path, "qualification-summary-cap").unwrap();
            assert!(attempt
                .publish_preparation_qualification_summary(&vec![b' '; MAX_SUMMARY_BYTES + 1])
                .is_err());
            assert!(!root
                .path
                .join("qualification-summary-cap/qualification-result.json")
                .exists());
            attempt
                .publish_preparation_qualification_summary(b"bounded")
                .unwrap();
        }

        #[test]
        fn every_canonical_phase_prepares_reserves_and_publishes_its_complete_summary() {
            let root = TestRoot::new();
            for (label, report) in [
                ("readiness", readiness_blocked_report()),
                ("calibration", calibration_pass_report()),
                ("acceptance", acceptance_invalid_report()),
            ] {
                let prepared = report
                    .prepare_summary()
                    .expect("complete canonical report has exact portable summary bytes");
                let prepared_bytes = u64::try_from(prepared.len())
                    .expect("bounded summary length fits the attempt budget counter");
                assert_eq!(prepared.bytes().len(), prepared.len());
                assert!(prepared.len() <= MAX_SUMMARY_BYTES);
                eprintln!("{label} prepared summary bytes={}", prepared.len());
                if report.phase() == ReportPhase::Calibration {
                    assert!(
                        prepared.len() > MAX_CASE_ARTIFACT_BYTES,
                        "the calibration summary proves it is governed by the separate summary cap"
                    );
                }

                let case_bytes =
                    u64::try_from(b"case".len()).expect("small synthetic artifact length fits u64");
                let artifact_count = u64::try_from(report.artifact_bindings().len())
                    .expect("bounded synthetic artifact inventory fits u64");
                let case_total = artifact_count
                    .checked_mul(case_bytes)
                    .expect("canonical synthetic artifact total fits u64");
                let complete_total = case_total
                    .checked_add(prepared_bytes)
                    .expect("canonical synthetic attempt total fits u64");
                let mut exact_budget = summary_budget(report.phase(), complete_total);
                for _ in 0..artifact_count {
                    exact_budget
                        .reserve_artifact(case_bytes)
                        .expect("each actual synthetic case artifact fits the ordinary backstop");
                }
                prepared
                    .reserve(&mut exact_budget)
                    .expect("the separate summary reservation fits the phase aggregate budget");
                assert_eq!(exact_budget.reserved_artifact_bytes(), complete_total);

                let too_small = complete_total
                    .checked_sub(1)
                    .expect("nonempty summary has a smaller aggregate limit");
                let mut exhausted_budget = summary_budget(report.phase(), too_small);
                for _ in 0..artifact_count {
                    exhausted_budget
                        .reserve_artifact(case_bytes)
                        .expect("case artifacts fit before the final summary boundary");
                }
                assert!(prepared.reserve(&mut exhausted_budget).is_err());
                assert!(exhausted_budget.is_poisoned());

                let attempt = new_attempt(&root.path, label).expect("create owned attempt");
                write_report_artifacts(&attempt, &report, b"case");
                attempt
                    .publish_summary(&report)
                    .expect("a complete canonical report must be publishable");
                assert_eq!(
                    fs::read(root.path.join(label).join("summary.json"))
                        .expect("read complete published summary"),
                    prepared.bytes()
                );
            }
        }

        #[test]
        fn new_attempt_creates_unique_directory_and_rejects_reuse() {
            let root = TestRoot::new();
            let first = new_attempt(&root.path, "run-a").expect("create first attempt");
            assert_eq!(first.label(), "run-a");
            assert!(root.path.join("run-a").is_dir());
            assert!(new_attempt(&root.path, "run-a").is_err());
            assert!(new_attempt(&root.path, "run-b").is_ok());
        }

        #[test]
        fn fixed_attempt_root_is_created_component_by_component_without_following_links() {
            let root = TestRoot::new();
            let fixed_root = root.path.join("scratch").join("cell-current");
            let attempt = new_attempt_creating_root(&fixed_root, "readiness")
                .expect("the fixed nested root is created through checked descriptors");
            assert_eq!(attempt.label(), "readiness");
            assert!(fixed_root.join("readiness").is_dir());
            assert!(new_attempt(&fixed_root, "readiness").is_err());

            let outside = TestRoot::new();
            let symlink = root.path.join("linked-root");
            std::os::unix::fs::symlink(&outside.path, &symlink)
                .expect("create a symlink that must not be followed");
            assert!(new_attempt_creating_root(&symlink.join("cell-current"), "other").is_err());
            assert!(!outside.path.join("cell-current").exists());
        }

        #[test]
        fn rejects_malicious_labels_and_relative_paths() {
            let root = TestRoot::new();
            for label in ["", ".", "..", "../escape", "a/b", "a\\b", "bad\0label"] {
                assert!(new_attempt(&root.path, label).is_err(), "label {label:?}");
            }
            let attempt = new_attempt(&root.path, "safe").expect("create attempt");
            for path in [
                Path::new(""),
                Path::new("."),
                Path::new(".."),
                Path::new("../escape.json"),
                Path::new("/tmp/escape.json"),
                Path::new("cases/../escape.json"),
                Path::new("cases//./escape.json"),
            ] {
                assert!(attempt.write_new(path, b"unsafe").is_err(), "path {path:?}");
            }
            assert!(!root.path.parent().unwrap().join("escape.json").exists());
        }

        #[test]
        fn writes_exact_exclusive_bounded_files_and_summary_last() {
            let root = TestRoot::new();
            let report = readiness_ready_report();
            let attempt = new_attempt(&root.path, "run").expect("create attempt");
            assert!(attempt.publish_summary(&report).is_err());
            let first = report.expected_invocation_artifacts()[0]
                .artifact_path()
                .as_path();
            attempt.write_new(first, b"case").expect("write case");
            assert!(attempt.write_new(first, b"replacement").is_err());
            assert_eq!(case_bytes(&root, "run", &report), b"case");
            assert!(attempt
                .write_new(
                    Path::new("too-large.bin"),
                    &[0; super::MAX_CASE_ARTIFACT_BYTES + 1]
                )
                .is_err());
            for expected in report.expected_invocation_artifacts().iter().skip(1) {
                attempt
                    .write_new(expected.artifact_path().as_path(), b"case")
                    .expect("write each remaining synthetic case artifact");
            }
            attempt.publish_summary(&report).expect("publish summary");
            assert!(root.path.join("run/summary.json").is_file());
            assert!(attempt.publish_summary(&report).is_err());
            assert!(attempt
                .write_new(Path::new("after-summary.json"), b"no")
                .is_err());
        }

        #[test]
        fn summary_contains_only_typed_portable_fields_and_no_raw_diagnostic() {
            let root = TestRoot::new();
            let report = readiness_blocked_report();
            let attempt = new_attempt(&root.path, "run").expect("create attempt");
            attempt.publish_summary(&report).expect("publish summary");
            let bytes = fs::read(root.path.join("run/summary.json")).expect("read summary");
            let value: serde_json::Value = serde_json::from_slice(&bytes).expect("parse summary");
            let object = value.as_object().expect("summary object");
            for field in [
                "format_version",
                "phase",
                "outcome",
                "identities",
                "expected_cases",
                "expected_invocation_artifacts",
                "cases",
                "diagnostics",
                "claim_limits",
                "commit",
            ] {
                assert!(object.contains_key(field), "missing portable field {field}");
            }
            assert!(!bytes
                .windows(b"private diagnostic".len())
                .any(|window| window == b"private diagnostic"));
        }

        #[test]
        fn serialization_failure_leaves_attempt_incomplete() {
            let root = TestRoot::new();
            let report = RunReport::serialization_failure_for_test();
            let attempt = new_attempt(&root.path, "run").expect("create attempt");
            assert!(attempt.publish_summary(&report).is_err());
            assert!(!root.path.join("run/summary.json").exists());
        }

        #[test]
        fn occupied_summary_preserves_prior_attempt_and_does_not_overwrite() {
            let root = TestRoot::new();
            let report = readiness_blocked_report();
            let first = new_attempt(&root.path, "first").expect("create first attempt");
            first
                .publish_summary(&report)
                .expect("publish first summary");
            let first_summary = fs::read(root.path.join("first/summary.json")).expect("read first");

            let second = new_attempt(&root.path, "second").expect("create second attempt");
            fs::write(root.path.join("second/summary.json"), b"competing").expect("occupy summary");
            assert!(second.publish_summary(&report).is_err());
            assert_eq!(
                fs::read(root.path.join("second/summary.json")).unwrap(),
                b"competing"
            );
            assert_eq!(
                fs::read(root.path.join("first/summary.json")).unwrap(),
                first_summary
            );
        }

        #[test]
        fn stale_private_temporary_blocks_reuse_without_deletion() {
            let root = TestRoot::new();
            let attempt = new_attempt(&root.path, "run").expect("create attempt");
            fs::create_dir(root.path.join("run/cases")).expect("create case directory");
            let stale = root.path.join("run/cases/.powerscope-tmp-1");
            fs::write(&stale, b"stale").expect("create stale temporary");
            assert!(attempt
                .write_new(Path::new("cases/0.json"), b"case")
                .is_err());
            assert_eq!(fs::read(&stale).unwrap(), b"stale");
            fs::remove_file(&stale).expect("remove test stale file");
            attempt
                .write_new(Path::new("cases/0.json"), b"case")
                .expect("write after explicit stale cleanup");
        }

        #[test]
        fn rejects_symlink_root_ancestors_and_artifact_components() {
            use std::os::unix::fs::symlink;

            let root = TestRoot::new();
            let real_root = root.path.join("real-root");
            fs::create_dir(&real_root).expect("create real root");
            let root_link = root.path.join("root-link");
            symlink(&real_root, &root_link).expect("create root symlink");
            assert!(new_attempt(&root_link, "run").is_err());

            let ancestor_target = root.path.join("ancestor-target");
            fs::create_dir(&ancestor_target).expect("create ancestor target");
            let ancestor_link = root.path.join("ancestor-link");
            symlink(&ancestor_target, &ancestor_link).expect("create ancestor symlink");
            assert!(new_attempt(&ancestor_link.join("child"), "run").is_err());

            let attempt = new_attempt(&root.path, "safe").expect("create safe attempt");
            let outside = root.path.join("outside");
            fs::create_dir(&outside).expect("create outside");
            symlink(&outside, root.path.join("safe/link-dir"))
                .expect("create artifact ancestor symlink");
            assert!(attempt
                .write_new(Path::new("link-dir/escaped.json"), b"escape")
                .is_err());
            assert!(!outside.join("escaped.json").exists());

            symlink(
                &outside.join("leaf-target"),
                root.path.join("safe/leaf.json"),
            )
            .expect("create artifact leaf symlink");
            assert!(attempt
                .write_new(Path::new("leaf.json"), b"escape")
                .is_err());
            assert!(!outside.join("leaf-target").exists());
        }

        #[test]
        fn report_derives_phase_specific_outcomes_with_invalid_precedence() {
            assert_eq!(readiness_ready_report().outcome(), ReportOutcome::Ready);
            assert_eq!(calibration_pass_report().outcome(), ReportOutcome::Pass);

            let (inventory, ids) = canonical(ReportPhase::Calibration);
            let mut cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            cases[0] = failing_case(ids[0].clone());
            let failed = build_report(
                ReportPhase::Calibration,
                ReportOutcome::Fail,
                calibration_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                vec![DiagnosticGroup::try_new(
                    FailureCode::ModelLimitExceeded,
                    vec![ids[0].clone()],
                )
                .expect("valid failure diagnostic group")],
                R2ClaimLimits::unavailable(),
            )
            .expect("valid mismatch derives FAIL");
            assert_eq!(failed.outcome(), ReportOutcome::Fail);

            let mut cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            cases[0] = failing_case(ids[0].clone());
            cases[1] = invalid_case(ids[1].clone(), FailureCode::NotRun);
            let invalid_over_fail = build_report(
                ReportPhase::Calibration,
                ReportOutcome::Fail,
                calibration_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases.clone(),
                diagnostics_for(&cases),
                R2ClaimLimits::unavailable(),
            );
            assert!(
                invalid_over_fail.is_err(),
                "an invalid row has precedence over a valid model mismatch"
            );
        }

        fn phase_report_inputs(
            phase: ReportPhase,
            ids: &[CaseId],
        ) -> (
            ReportOutcome,
            ReportIdentities,
            Vec<CaseResult>,
            R2ClaimLimits,
        ) {
            match phase {
                ReportPhase::Readiness => (
                    ReportOutcome::Ready,
                    test_identities(),
                    ids.iter().cloned().map(passing_case).collect(),
                    R2ClaimLimits::unavailable(),
                ),
                ReportPhase::Calibration => (
                    ReportOutcome::Pass,
                    calibration_identities(),
                    ids.iter().cloned().map(passing_case).collect(),
                    R2ClaimLimits::unavailable(),
                ),
                ReportPhase::Acceptance => (
                    ReportOutcome::Invalid,
                    acceptance_identities(),
                    ids.iter()
                        .cloned()
                        .map(|case_id| invalid_case(case_id, FailureCode::NotRun))
                        .collect(),
                    complete_limits(1.0),
                ),
            }
        }

        fn assert_removed_case_row_is_rejected(phase: ReportPhase) {
            let (inventory, ids) = canonical(phase);
            let (outcome, identities, mut cases, limits) = phase_report_inputs(phase, &ids);
            cases.pop();
            assert!(
                build_report(
                    phase,
                    outcome,
                    identities,
                    &inventory,
                    expected_artifacts(&inventory, b"case"),
                    cases.clone(),
                    diagnostics_for(&cases),
                    limits,
                )
                .is_err(),
                "removing a primary case result from the canonical report must fail"
            );
        }

        fn assert_same_primary_row_removed_from_expected_and_results_is_rejected(
            phase: ReportPhase,
        ) {
            let (inventory, ids) = canonical(phase);
            let (outcome, identities, cases, limits) = phase_report_inputs(phase, &ids);
            let diagnostics = diagnostics_for(&cases);
            let mut report = build_report(
                phase,
                outcome,
                identities,
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                diagnostics,
                limits,
            )
            .expect("complete canonical report is valid before tampering");
            report.expected_cases.pop();
            report.cases.pop();
            report.diagnostics = diagnostics_for(&report.cases);
            assert!(
                report.validate().is_err(),
                "removing the same primary row from expected and result lists must fail against Task 2 inventory"
            );
        }

        fn assert_removed_invocation_artifact_is_rejected(phase: ReportPhase) {
            let (inventory, ids) = canonical(phase);
            let (outcome, identities, cases, limits) = phase_report_inputs(phase, &ids);
            let mut hashes = expected_artifacts(&inventory, b"case");
            hashes.pop();
            assert!(
                build_report(
                    phase,
                    outcome,
                    identities,
                    &inventory,
                    hashes,
                    cases.clone(),
                    diagnostics_for(&cases),
                    limits,
                )
                .is_err(),
                "removing one canonical event/control/level artifact must fail"
            );

            let (outcome, identities, cases, limits) = phase_report_inputs(phase, &ids);
            let diagnostics = diagnostics_for(&cases);
            let mut report = build_report(
                phase,
                outcome,
                identities,
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                diagnostics,
                limits,
            )
            .expect("complete canonical report is valid before tampering");
            report.expected_invocation_artifacts.pop();
            assert!(
                report.validate().is_err(),
                "removing one internally derived invocation artifact must fail"
            );
        }

        #[test]
        fn readiness_rejects_a_caller_selected_single_row_inventory() {
            assert_removed_case_row_is_rejected(ReportPhase::Readiness);
            assert_same_primary_row_removed_from_expected_and_results_is_rejected(
                ReportPhase::Readiness,
            );
            assert_removed_invocation_artifact_is_rejected(ReportPhase::Readiness);
        }

        #[test]
        fn calibration_rejects_a_caller_selected_single_row_inventory() {
            assert_removed_case_row_is_rejected(ReportPhase::Calibration);
            assert_same_primary_row_removed_from_expected_and_results_is_rejected(
                ReportPhase::Calibration,
            );
            assert_removed_invocation_artifact_is_rejected(ReportPhase::Calibration);
        }

        #[test]
        fn acceptance_rejects_a_caller_selected_single_row_inventory() {
            assert_removed_case_row_is_rejected(ReportPhase::Acceptance);
            assert_same_primary_row_removed_from_expected_and_results_is_rejected(
                ReportPhase::Acceptance,
            );
            assert_removed_invocation_artifact_is_rejected(ReportPhase::Acceptance);
        }

        #[test]
        fn case_result_requires_bidirectional_failure_reference_and_timing_states() {
            let metrics = || CaseMetrics::unavailable();
            let checks = || CaseMetricChecks::unavailable();
            let unavailable_hash = || Availability::unavailable();
            let id = || test_case_id(0);

            assert!(CaseResult::try_new(
                id(),
                true,
                CaseOutcome::Invalid,
                FailureCode::ModelLimitExceeded,
                metrics(),
                checks(),
                TimingClassification::Unavailable,
                unavailable_hash(),
                unavailable_hash(),
            )
            .is_err());
            assert!(CaseResult::try_new(
                id(),
                true,
                CaseOutcome::Invalid,
                FailureCode::ReferenceInvalid,
                metrics(),
                checks(),
                TimingClassification::Unavailable,
                unavailable_hash(),
                unavailable_hash(),
            )
            .is_err());
            assert!(CaseResult::try_new(
                id(),
                false,
                CaseOutcome::Invalid,
                FailureCode::ReferenceInvalid,
                metrics(),
                checks(),
                TimingClassification::Active,
                unavailable_hash(),
                unavailable_hash(),
            )
            .is_err());
            assert!(CaseResult::try_new(
                id(),
                false,
                CaseOutcome::Invalid,
                FailureCode::MetricsUnavailable,
                metrics(),
                checks(),
                TimingClassification::Unresolved,
                unavailable_hash(),
                unavailable_hash(),
            )
            .is_err());
            assert!(CaseResult::try_new(
                id(),
                true,
                CaseOutcome::Invalid,
                FailureCode::MetricsUnavailable,
                metrics(),
                checks(),
                TimingClassification::Unresolved,
                available_hash('9'),
                unavailable_hash(),
            )
            .is_ok());
            for code in [
                FailureCode::NotRun,
                FailureCode::RuntimeProofMissing,
                FailureCode::ProcessFailed,
                FailureCode::IdentityChanged,
                FailureCode::ResourceExhausted,
                FailureCode::TraceInvalid,
                FailureCode::ArtifactMismatch,
            ] {
                assert!(
                    CaseResult::try_new(
                        id(),
                        true,
                        CaseOutcome::Fail,
                        code,
                        metrics(),
                        checks(),
                        TimingClassification::Unavailable,
                        unavailable_hash(),
                        unavailable_hash(),
                    )
                    .is_err(),
                    "{code:?} cannot masquerade as FAIL"
                );
                assert!(
                    CaseResult::try_new(
                        id(),
                        false,
                        CaseOutcome::Invalid,
                        code,
                        metrics(),
                        checks(),
                        TimingClassification::Unavailable,
                        unavailable_hash(),
                        unavailable_hash(),
                    )
                    .is_ok(),
                    "{code:?} has its explicit invalid mapping"
                );
            }
        }

        #[test]
        fn calibration_requires_a_model_identity_but_not_acceptance_identities() {
            let (inventory, ids) = canonical(ReportPhase::Calibration);
            let cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            assert!(build_report(
                ReportPhase::Calibration,
                ReportOutcome::Pass,
                test_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases.clone(),
                Vec::new(),
                R2ClaimLimits::unavailable(),
            )
            .is_err());
            assert!(build_report(
                ReportPhase::Calibration,
                ReportOutcome::Pass,
                calibration_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                Vec::new(),
                R2ClaimLimits::unavailable(),
            )
            .is_ok());
        }

        #[test]
        fn report_rejects_false_passes_phase_mismatches_and_unavailable_acceptance_fields() {
            assert!(CaseResult::try_new(
                test_case_id(0),
                false,
                CaseOutcome::Pass,
                FailureCode::None,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unavailable,
                Availability::unavailable(),
                Availability::unavailable(),
            )
            .is_err());
            assert!(CaseResult::try_new(
                test_case_id(0),
                false,
                CaseOutcome::Fail,
                FailureCode::ModelLimitExceeded,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unavailable,
                Availability::unavailable(),
                Availability::unavailable(),
            )
            .is_err());

            let (inventory, ids) = canonical(ReportPhase::Readiness);
            let cases = ids
                .iter()
                .cloned()
                .map(|case_id| invalid_case(case_id, FailureCode::NotRun))
                .collect::<Vec<_>>();
            assert!(
                build_report(
                    ReportPhase::Readiness,
                    ReportOutcome::Invalid,
                    test_identities(),
                    &inventory,
                    expected_artifacts(&inventory, b"case"),
                    cases.clone(),
                    diagnostics_for(&cases),
                    R2ClaimLimits::unavailable(),
                )
                .is_err(),
                "readiness must use READY or BLOCKED"
            );

            assert!(
                std::panic::catch_unwind(|| {
                    acceptance_pass_report(R2ClaimLimits::unavailable())
                })
                .is_err(),
                "unavailable acceptance limits cannot authorize PASS"
            );
        }

        #[test]
        fn report_rejects_partial_unavailable_values_that_could_mask_claims() {
            let mut limits = R2ClaimLimitValues::unavailable();
            limits.current_floor_a = Availability::value(1.0e-6);
            let (inventory, ids) = canonical(ReportPhase::Calibration);
            let cases = ids.iter().cloned().map(passing_case).collect::<Vec<_>>();
            assert!(build_report(
                ReportPhase::Calibration,
                ReportOutcome::Pass,
                calibration_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                Vec::new(),
                R2ClaimLimits::try_new(limits).expect("partial limits are typed"),
            )
            .is_err());

            let (inventory, ids) = canonical(ReportPhase::Acceptance);
            let mut cases = ids
                .iter()
                .cloned()
                .map(acceptance_pass_case)
                .collect::<Vec<_>>();
            cases[0] = CaseResult::try_new(
                ids[0].clone(),
                true,
                CaseOutcome::Pass,
                FailureCode::None,
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unavailable,
                available_hash('9'),
                available_hash('a'),
            )
            .expect("shape-only unavailable case is valid before phase validation");
            assert!(build_report(
                ReportPhase::Acceptance,
                ReportOutcome::Pass,
                acceptance_identities(),
                &inventory,
                expected_artifacts(&inventory, b"case"),
                cases,
                Vec::new(),
                complete_limits(1.0),
            )
            .is_err());
        }

        #[test]
        fn summary_rejects_missing_wrong_extra_and_wrong_hash_case_artifacts() {
            let root = TestRoot::new();
            let report = readiness_ready_report();

            let missing = new_attempt(&root.path, "missing").expect("create attempt");
            assert!(missing.publish_summary(&report).is_err());
            assert!(!root.path.join("missing/summary.json").exists());

            let wrong_path = new_attempt(&root.path, "wrong-path").expect("create attempt");
            wrong_path
                .write_new(Path::new("cases/wrong.json"), b"case")
                .expect("write wrong-path artifact");
            assert!(wrong_path.publish_summary(&report).is_err());
            assert!(!root.path.join("wrong-path/summary.json").exists());

            let wrong_hash = new_attempt(&root.path, "wrong-hash").expect("create attempt");
            wrong_hash
                .write_new(
                    report.expected_invocation_artifacts()[0]
                        .artifact_path()
                        .as_path(),
                    b"wrong",
                )
                .expect("write wrong-byte artifact");
            assert!(wrong_hash.publish_summary(&report).is_err());
            assert!(!root.path.join("wrong-hash/summary.json").exists());

            let extra = new_attempt(&root.path, "extra").expect("create attempt");
            write_report_artifacts(&extra, &report, b"case");
            extra
                .write_new(Path::new("cases/extra.json"), b"unexpected")
                .expect("write extra artifact");
            assert!(extra.publish_summary(&report).is_err());
            assert!(!root.path.join("extra/summary.json").exists());
        }

        #[test]
        fn invalid_typed_report_is_rejected_before_publication() {
            let root = TestRoot::new();
            let mut invalid = readiness_blocked_report();
            let attempt = new_attempt(&root.path, "run").expect("create attempt");
            write_report_artifacts(&attempt, &invalid, b"case");
            invalid.format_version = 2;
            assert!(attempt.publish_summary(&invalid).is_err());
            assert!(!root.path.join("run/summary.json").exists());
        }

        #[test]
        fn invalid_case_values_duplicate_ids_and_diagnostics_are_rejected() {
            let mut nonfinite = readiness_blocked_report();
            nonfinite.cases[0].metrics.maximum_absolute_current_error_a =
                Availability::value(f64::NAN);
            assert!(nonfinite.validate().is_err());

            let mut duplicate = readiness_blocked_report();
            duplicate
                .expected_cases
                .push(duplicate.expected_cases[0].clone());
            duplicate.cases.push(duplicate.cases[0].clone());
            assert!(duplicate.validate().is_err());

            let mut mismatched_diagnostic = readiness_blocked_report();
            mismatched_diagnostic.diagnostics =
                vec![
                    DiagnosticGroup::try_new(FailureCode::TraceInvalid, vec![test_case_id(0)])
                        .expect("synthetic group is valid"),
                ];
            assert!(mismatched_diagnostic.validate().is_err());
        }

        #[test]
        fn publication_recovery_distinguishes_incomplete_and_committed_fault_points() {
            let root = TestRoot::new();
            let case_link = new_attempt(&root.path, "case-link").expect("create case-link attempt");
            let report = readiness_ready_report();
            case_link.inject_publication_fault(PublicationFault::CaseLink);
            assert!(case_link
                .write_new(
                    report.expected_invocation_artifacts()[0]
                        .artifact_path()
                        .as_path(),
                    b"case"
                )
                .is_err());
            assert_eq!(
                case_link.recover_summary(&report).unwrap(),
                SummaryRecovery::Incomplete
            );
            for (label, fault, expected) in [
                (
                    "summary-link",
                    PublicationFault::SummaryLink,
                    SummaryRecovery::Incomplete,
                ),
                (
                    "summary-directory-sync",
                    PublicationFault::SummaryDirectorySync,
                    SummaryRecovery::Incomplete,
                ),
                (
                    "summary-trailer-write",
                    PublicationFault::SummaryTrailerWrite,
                    SummaryRecovery::Incomplete,
                ),
            ] {
                let attempt = new_attempt(&root.path, label).expect("create attempt");
                let report = readiness_ready_report();
                write_report_artifacts(&attempt, &report, b"case");
                attempt.inject_publication_fault(fault);
                assert!(attempt.publish_summary(&report).is_err());
                assert_eq!(attempt.recover_summary(&report).unwrap(), expected);
            }

            let attempt =
                new_attempt(&root.path, "case-directory-sync").expect("create case fault attempt");
            let report = readiness_ready_report();
            attempt.inject_publication_fault(PublicationFault::CaseDirectorySync);
            assert!(attempt
                .write_new(
                    report.expected_invocation_artifacts()[0]
                        .artifact_path()
                        .as_path(),
                    b"case"
                )
                .is_err());
            assert!(attempt.publish_summary(&report).is_err());
            assert_eq!(
                attempt.recover_summary(&report).unwrap(),
                SummaryRecovery::Incomplete
            );
        }

        #[test]
        fn final_sync_failure_cannot_certify_visible_summary_bytes() {
            let root = TestRoot::new();
            let report = readiness_ready_report();
            let attempt = new_attempt(&root.path, "final-sync").expect("create attempt");
            write_report_artifacts(&attempt, &report, b"case");
            attempt.inject_publication_fault(PublicationFault::SummaryFinalFileSync);
            assert!(attempt.publish_summary(&report).is_err());
            let visible = fs::read(root.path.join("final-sync/summary.json"))
                .expect("the complete but unsynced summary is visible to this process");
            assert!(serde_json::from_slice::<serde_json::Value>(&visible).is_ok());
            assert!(!visible
                .windows(b"committed".len())
                .any(|window| window == b"committed"));

            attempt.inject_publication_fault(PublicationFault::RecoverySummaryFileSync);
            assert_eq!(
                attempt.recover_summary(&report).unwrap(),
                SummaryRecovery::Indeterminate,
                "a repeated final sync failure keeps visible bytes indeterminate"
            );
            attempt.inject_publication_fault(PublicationFault::RecoverySummaryFileSync);
            assert_eq!(
                attempt.recover_summary(&report).unwrap(),
                SummaryRecovery::Indeterminate,
                "a second final sync failure cannot certify the same bytes"
            );
            assert_eq!(
                attempt.recover_summary(&report).unwrap(),
                SummaryRecovery::Committed,
                "only a successful durability retry commits the exact bytes"
            );

            assert!(new_attempt(&root.path, "final-sync").is_err());
            let reopened = open_existing_attempt(&root.path, "final-sync")
                .expect("fresh descriptor-anchored reopen of committed attempt");
            assert!(
                reopened
                    .write_new(Path::new("cases/late.json"), b"late")
                    .is_err(),
                "a reopened attempt is read-only until recovery classifies it"
            );
            assert_eq!(
                reopened.recover_summary(&report).unwrap(),
                SummaryRecovery::Committed
            );

            let artifact = root.path.join("final-sync").join(
                report.expected_invocation_artifacts()[0]
                    .artifact_path()
                    .as_path(),
            );
            fs::write(&artifact, b"wrong").expect("tamper only the owned synthetic artifact");
            let mismatched = open_existing_attempt(&root.path, "final-sync")
                .expect("fresh descriptor-anchored reopen of mismatched attempt");
            assert!(mismatched.recover_summary(&report).is_err());

            let torn = new_attempt(&root.path, "torn").expect("create torn attempt");
            write_report_artifacts(&torn, &report, b"case");
            torn.inject_publication_fault(PublicationFault::SummaryTrailerWrite);
            assert!(torn.publish_summary(&report).is_err());
            let reopened_torn = open_existing_attempt(&root.path, "torn")
                .expect("fresh descriptor-anchored reopen of prepared attempt");
            assert_eq!(
                reopened_torn.recover_summary(&report).unwrap(),
                SummaryRecovery::Incomplete
            );

            use std::os::unix::fs::symlink;
            let outside = root.path.join("outside");
            fs::create_dir(&outside).expect("create outside synthetic directory");
            symlink(&outside, root.path.join("symlink")).expect("create foreign attempt symlink");
            assert!(open_existing_attempt(&root.path, "symlink").is_err());

            let foreign = root.path.join("foreign");
            fs::create_dir(&foreign).expect("create a foreign ordinary directory");
            assert!(
                open_existing_attempt(&root.path, "foreign").is_err(),
                "recovery must not classify an unmarked foreign directory as an attempt"
            );
        }

        #[test]
        fn descriptor_rejects_named_directory_replacement() {
            use std::os::unix::fs::symlink;

            let root = TestRoot::new();
            let attempt = new_attempt(&root.path, "run").expect("create attempt");
            attempt
                .write_new(Path::new("cases/0.json"), b"case")
                .expect("write initial case");
            let cases = root.path.join("run/cases");
            let moved = root.path.join("run/cases-moved");
            fs::rename(&cases, &moved).expect("move cases directory");
            symlink(&root.path.join("outside"), &cases).expect("replace cases with symlink");
            assert!(attempt
                .write_new(Path::new("cases/1.json"), b"second")
                .is_err());
            assert!(!root.path.join("outside/1.json").exists());
            assert_eq!(fs::read(moved.join("0.json")).unwrap(), b"case");
        }
    }
}

#[cfg(not(unix))]
mod unix {
    use super::super::types::{NonLabelAdmissionRefusalV1, Result};
    use super::{evidence_error, RunReport};
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum SummaryRecovery {
        Committed,
        Incomplete,
        Indeterminate,
    }

    #[derive(Debug)]
    pub(crate) struct Attempt;

    #[derive(Debug)]
    pub(crate) struct NativeRawRetirement;

    #[derive(Debug)]
    pub(crate) enum RetireFailure {
        Kept(super::super::types::Error),
        Removed(super::super::types::Error),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct RetainedRaw;

    impl RetainedRaw {
        pub(crate) fn byte_len(&self) -> u64 {
            0
        }
    }

    impl NativeRawRetirement {
        pub(crate) fn open(_: &Path) -> Result<Self> {
            Err(evidence_error(
                "descriptor-anchored raw retirement is unsupported on this platform",
            ))
        }
        pub(crate) fn inspect(&self, _: &str, _: &str, _: u64) -> Result<RetainedRaw> {
            Err(evidence_error(
                "descriptor-anchored raw retirement is unsupported on this platform",
            ))
        }
        pub(crate) fn retire(
            &self,
            _: &str,
            _: &RetainedRaw,
            _: &str,
        ) -> std::result::Result<(), RetireFailure> {
            Err(RetireFailure::Kept(evidence_error(
                "descriptor-anchored raw retirement is unsupported on this platform",
            )))
        }
        pub(crate) fn publish_manifest(&self, _: &[u8]) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored raw retirement is unsupported on this platform",
            ))
        }
    }

    #[derive(Debug)]
    pub(crate) struct RepositoryEvidenceAnchor;

    pub(crate) struct ReadAnchor;
    impl ReadAnchor {
        pub(crate) fn open(_root: &Path) -> Result<Self> {
            Err(evidence_error(
                "descriptor-anchored reads are unsupported on this platform",
            ))
        }
        pub(crate) fn read(&self, _path: &Path, _cap: usize) -> Result<Vec<u8>> {
            Err(evidence_error(
                "descriptor-anchored reads are unsupported on this platform",
            ))
        }
        pub(crate) fn read_system_git(_cap: usize) -> Result<Vec<u8>> {
            Err(evidence_error(
                "descriptor-anchored reads are unsupported on this platform",
            ))
        }
        pub(crate) fn directory_identity(&self) -> Result<(u64, u64)> {
            Err(evidence_error(
                "descriptor-anchored reads are unsupported on this platform",
            ))
        }
    }

    impl RepositoryEvidenceAnchor {
        pub(crate) fn try_new() -> Result<Self> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        #[cfg(test)]
        pub(crate) fn for_test(_root: &Path) -> Result<Self> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }
    }

    pub(crate) fn new_attempt(_root: &Path, _label: &str) -> Result<Attempt> {
        Err(evidence_error(
            "descriptor-anchored evidence storage is unsupported on this platform",
        ))
    }

    pub(crate) fn new_attempt_creating_root(_root: &Path, _label: &str) -> Result<Attempt> {
        Err(evidence_error(
            "descriptor-anchored evidence storage is unsupported on this platform",
        ))
    }

    pub(crate) fn require_attempt_label_absent_creating_root(
        _root: &Path,
        _label: &str,
    ) -> Result<()> {
        Err(evidence_error(
            "descriptor-anchored evidence storage is unsupported on this platform",
        ))
    }

    pub(crate) fn open_existing_attempt(_root: &Path, _label: &str) -> Result<Attempt> {
        Err(evidence_error(
            "descriptor-anchored evidence storage is unsupported on this platform",
        ))
    }

    pub(crate) fn publish_non_label_admission_refusal(
        _repository: &RepositoryEvidenceAnchor,
        _refusal: &NonLabelAdmissionRefusalV1,
    ) -> Result<PathBuf> {
        Err(evidence_error(
            "descriptor-anchored evidence storage is unsupported on this platform",
        ))
    }

    #[cfg(test)]
    pub(crate) fn publish_non_label_admission_refusal_for_test(
        _repository: &RepositoryEvidenceAnchor,
        _refusal: &NonLabelAdmissionRefusalV1,
    ) -> Result<PathBuf> {
        Err(evidence_error(
            "descriptor-anchored evidence storage is unsupported on this platform",
        ))
    }

    pub(crate) fn read_full51_truncation_baseline(_repository: &Path) -> Result<[Vec<u8>; 3]> {
        Err(evidence_error(
            "descriptor-anchored comparison is unsupported on this platform",
        ))
    }

    pub(crate) fn read_cell_truncation_prerequisite(_repository: &Path) -> Result<[Vec<u8>; 3]> {
        Err(evidence_error(
            "descriptor-anchored five-pass evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_truncation_prerequisite(_repository: &Path) -> Result<[Vec<u8>; 4]> {
        Err(evidence_error(
            "descriptor-anchored timeout evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_quarter_grid_prerequisite(_repository: &Path) -> Result<[Vec<u8>; 5]> {
        Err(evidence_error(
            "descriptor-anchored clock-grid evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_charge_grid_prerequisite(_repository: &Path) -> Result<[Vec<u8>; 4]> {
        Err(evidence_error(
            "descriptor-anchored clock-grid evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_balance_prerequisite(_repository: &Path) -> Result<[Vec<u8>; 4]> {
        Err(evidence_error(
            "descriptor-anchored timeout evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_truncation_calibration_prerequisite(
        _repository: &Path,
    ) -> Result<[Vec<u8>; 3]> {
        Err(evidence_error(
            "descriptor-anchored six-pass evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_selective_midpoint_calibration_prerequisite(
        _repository: &Path,
    ) -> Result<[Vec<u8>; 7]> {
        Err(evidence_error(
            "descriptor-anchored 101-pass evidence is unsupported on this platform",
        ))
    }

    pub(crate) fn read_clock_balance_calibration_prerequisite(
        _repository: &Path,
    ) -> Result<[Vec<u8>; 3]> {
        Err(evidence_error(
            "descriptor-anchored seven-pass evidence is unsupported on this platform",
        ))
    }

    impl Attempt {
        pub(crate) fn read_full51_baseline_evidence(&self) -> Result<[Vec<u8>; 3]> {
            Err(evidence_error(
                "descriptor-anchored baseline evidence is unsupported on this platform",
            ))
        }
        pub(crate) fn label(&self) -> &str {
            ""
        }

        pub(crate) fn verify_acceptance_artifact(
            &self,
            _path: &str,
            _expected: &super::super::types::Sha256,
        ) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn verify_acceptance_artifacts(
            &self,
            _bindings: &std::collections::BTreeMap<String, super::super::types::Sha256>,
        ) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn publish_software_acceptance(
            &self,
            _bindings: &std::collections::BTreeMap<String, super::super::types::Sha256>,
            _bytes: &[u8],
        ) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn calibration_artifact_bindings(
            &self,
        ) -> Result<std::collections::BTreeMap<String, super::super::types::Sha256>> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn publish_calibration(
            &self,
            _prepared: &super::super::calibration::PreparedCalibration,
            _budget: &mut super::AttemptBudget,
            _before_summary: impl FnOnce() -> Result<()>,
        ) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn write_new(&self, _relative: &Path, _bytes: &[u8]) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn read_recorded_artifact(&self, _relative: &Path) -> Result<Vec<u8>> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn publish_preparation_qualification_summary(
            &self,
            _bytes: &[u8],
        ) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn publish_model_assembly_summary(&self, _bytes: &[u8]) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn publish_summary(&self, _report: &RunReport) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn publish_native_readiness_summary(&self, _bytes: &[u8]) -> Result<()> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }

        pub(crate) fn recover_summary(&self, _report: &RunReport) -> Result<SummaryRecovery> {
            Err(evidence_error(
                "descriptor-anchored evidence storage is unsupported on this platform",
            ))
        }
    }
}

pub(crate) use unix::{
    new_attempt, new_attempt_creating_root, open_existing_attempt,
    publish_non_label_admission_refusal, read_cell_truncation_prerequisite,
    read_clock_balance_calibration_prerequisite, read_clock_balance_prerequisite,
    read_clock_charge_grid_prerequisite, read_clock_quarter_grid_prerequisite,
    read_clock_selective_midpoint_calibration_prerequisite,
    read_clock_truncation_calibration_prerequisite, read_clock_truncation_prerequisite,
    read_full51_truncation_baseline, require_attempt_label_absent_creating_root, Attempt,
    NativeRawRetirement, ReadAnchor, RepositoryEvidenceAnchor, RetainedRaw, RetireFailure,
    SummaryRecovery,
};

fn validate_label(label: &str) -> Result<()> {
    if label.is_empty()
        || label == "."
        || label == ".."
        || label.len() > 128
        || !label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(evidence_error(
            "attempt label must be a nonempty portable single path component",
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn validate_artifact_path(
    path: &Path,
    allow_reserved_summary: bool,
) -> Result<Vec<std::ffi::CString>> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Component;

    let raw = path.as_os_str().as_bytes();
    if raw.is_empty() || path.is_absolute() {
        return Err(evidence_error(
            "artifact path must be nonempty and relative",
        ));
    }
    if raw
        .split(|byte| *byte == b'/')
        .any(|component| component.is_empty() || component == b"." || component == b"..")
    {
        return Err(evidence_error(
            "artifact path must not contain empty, dot, or parent components",
        ));
    }
    let mut components = Vec::new();
    for component in path.components() {
        let Component::Normal(name) = component else {
            return Err(evidence_error(
                "artifact path must contain only ordinary relative components",
            ));
        };
        let bytes = name.as_bytes();
        if bytes.is_empty()
            || bytes.len() > 128
            || bytes.contains(&0)
            || bytes.starts_with(b".powerscope-tmp-")
            || !bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'.' | b'_' | b'-'))
        {
            return Err(evidence_error("artifact path contains an unsafe component"));
        }
        components.push(
            CString::new(bytes).map_err(|_| evidence_error("artifact path contains a NUL byte"))?,
        );
    }
    if components.is_empty() {
        return Err(evidence_error("artifact path must contain a file name"));
    }
    if !allow_reserved_summary
        && components.len() == 1
        && components[0].as_bytes() == b"summary.json"
    {
        return Err(evidence_error(
            "summary.json is reserved for publish_summary",
        ));
    }
    if components.len() == 1 && components[0].as_bytes() == ATTEMPT_MARKER_NAME.as_bytes() {
        return Err(evidence_error(
            "the attempt marker path is reserved for descriptor-anchored recovery",
        ));
    }
    Ok(components)
}

#[cfg(not(unix))]
fn validate_artifact_path(
    _path: &Path,
    _allow_reserved_summary: bool,
) -> Result<Vec<std::ffi::CString>> {
    Err(evidence_error(
        "descriptor-anchored evidence storage is unsupported on this platform",
    ))
}

fn evidence_error(message: impl Into<String>) -> Error {
    Error::Evidence(message.into())
}
