//! Calibration shares the checked R2 child and evidence ownership while its
//! coordinator supplies the complete calibration inventory and model.

use super::*;
use crate::cell_current::calibration::{
    calibrate_with_budget, verify_response, CalibrationDriver, CalibrationInvocationRecord,
    CalibrationInvocationState, CalibrationReadiness, CalibrationRequest, CalibrationResponse,
};
use crate::cell_current::model::{parse_row_artifact, PreparedModelReference};
use std::collections::{HashMap, HashSet};

#[derive(Debug)]
pub struct CalibrationPublication {
    candidate: bool,
    finished_with_failures: bool,
    rerun_complete: bool,
    invalid_conditions: Vec<(u16, u8, u8)>,
    attempt_label: String,
    summary_sha256: Sha256,
    failure_detail: Option<String>,
}

impl CalibrationPublication {
    pub fn is_candidate(&self) -> bool {
        self.candidate
    }
    /// Uneven calibration only: every request returned or was recorded and
    /// some conditions failed; their points await the reviewed rerun.
    pub fn is_finished_with_failures(&self) -> bool {
        self.finished_with_failures
    }
    /// Failed-point rerun rung only: every listed condition validated.
    pub fn is_rerun_complete(&self) -> bool {
        self.rerun_complete
    }
    /// (event, slew index, load index) of each invalid condition.
    pub fn invalid_conditions(&self) -> &[(u16, u8, u8)] {
        &self.invalid_conditions
    }
    pub fn attempt_label(&self) -> &str {
        &self.attempt_label
    }
    /// Bounded local diagnostic for a blocked attempt. It may contain paths or
    /// tool text and must not be copied unreviewed into portable reports.
    pub fn failure_detail(&self) -> Option<&str> {
        self.failure_detail.as_deref()
    }
    pub fn summary_sha256(&self) -> &str {
        self.summary_sha256.as_str()
    }
}

trait NativeCalibrationDriver {
    fn fork_call(&mut self, _ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        Err(Error::Process(
            "driver does not support bounded parallel calls".into(),
        ))
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        None
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        None
    }
    fn take_reusable(&mut self) -> Option<R2ReusableNativeOutput> {
        None
    }
    #[allow(clippy::too_many_arguments)]
    fn reuse(
        &mut self,
        _inputs: &InputManifest,
        _profile: &ReferenceProfile,
        _key: &InvocationKey,
        _case: &Case,
        _source: &R2ReusableNativeOutput,
        _budget: &mut AttemptBudget,
        _attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        Err(Error::Process(
            "driver does not support reused calibration output".into(),
        ))
    }

    fn reserve_output_prefix(&mut self, label: &str) -> Result<()>;
    /// The reserved native output directory whose `call-*` children hold raws.
    fn output_prefix(&self) -> Option<PathBuf> {
        None
    }
    #[allow(clippy::too_many_arguments)]
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        admission: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)>;
}

impl NativeCalibrationDriver for CheckedR2NativeReadinessDriver {
    fn fork_call(&mut self, ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        let prefix = self
            .output_prefix
            .clone()
            .ok_or_else(|| Error::Process("parallel output prefix is absent".into()))?;
        Ok(Box::new(Self {
            output_root: self.output_root.clone(),
            output_prefix: Some(prefix),
            next_call: ordinal as u64,
            collect_numerical: true,
            numerical_failure: None,
            reusable: None,
            interrupted: Arc::clone(&self.interrupted),
        }))
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        Some(Arc::clone(&self.interrupted))
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        self.numerical_failure.take()
    }
    fn take_reusable(&mut self) -> Option<R2ReusableNativeOutput> {
        self.reusable.take()
    }
    fn reuse(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        key: &InvocationKey,
        case: &Case,
        source: &R2ReusableNativeOutput,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        self.reuse_reference(inputs, profile, key, case, source, budget, attempt)
    }

    fn reserve_output_prefix(&mut self, label: &str) -> Result<()> {
        R2NativeReadinessDriver::reserve_output_prefix(self, label)
    }
    fn output_prefix(&self) -> Option<PathBuf> {
        self.output_prefix.clone()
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
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        self.invoke_reference(inputs, profile, admission, key, case, budget, attempt)
    }
}

struct NativeCoordinator<'a> {
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    admission: &'a NativeAttemptAdmission,
    review: &'a NativeRecipeImplementationReview,
    resolver: &'a mut dyn NativeRecipeCodeIdentityResolver,
    driver: &'a mut dyn NativeCalibrationDriver,
    attempt: &'a evidence::Attempt,
    code_identity_failed: bool,
    // Successful native outputs keyed by deck SHA-256 (pooled profile only).
    reuse_sources: HashMap<String, R2ReusableNativeOutput>,
    // Pilot only: deck SHA-256 of each recorded failed native call and that
    // call's ordinal. A later request for the same deck is never relaunched.
    failed_sources: HashMap<String, usize>,
    // Uneven calibration only: switching raws deleted after their condition
    // validated. A later request for one of these decks is a hard stop.
    retired: RetiredRaws,
    #[cfg(test)]
    fail_worker_spawn_at: Option<usize>,
}

#[derive(Debug, Default)]
struct RetiredRaws {
    // The reserved native output prefix, anchored before dispatch.
    anchor: Option<evidence::NativeRawRetirement>,
    decks: HashSet<String>,
    records: Vec<serde_json::Value>,
}

impl NativeCoordinator<'_> {
    fn measure(&mut self) -> Result<NativeRecipeMeasuredCodeState> {
        measure_reviewed_r2_code_state(self.resolver, self.review).inspect_err(|_| {
            self.code_identity_failed = true;
        })
    }
}

impl CalibrationDriver for NativeCoordinator<'_> {
    fn reference(
        &mut self,
        case: &Case,
        level: usize,
        budget: &mut AttemptBudget,
    ) -> Result<Trace> {
        let key = InvocationKey::try_new(
            InvocationPhase::Calibration,
            case.id().event(),
            case.id().slew_index(),
            case.id().load_index(),
            case.id().kind(),
            level as u8,
        )?;
        let before = self.measure()?;
        budget.reserve_readiness_invocation()?;
        let reservations = budget.launch_count();
        let launches = budget.spawned_child_count();
        let result = self.driver.invoke(
            self.inputs,
            self.profile,
            self.admission,
            &key,
            case,
            budget,
            self.attempt,
        );
        if result.is_err() && budget.spawned_child_count() != launches {
            self.measure()?;
        }
        let (proof, trace) = result?;
        let after = self.measure()?;
        if budget.launch_count() != reservations + 1 || budget.spawned_child_count() != launches + 1
        {
            return Err(Error::Evidence(
                "calibration driver did not launch exactly one checked child".into(),
            ));
        }
        self.finish_reference(case, &key, budget, proof, trace, &before, &after)
    }

    fn reference_batch(
        &mut self,
        requests: &[CalibrationRequest<'_>],
        budget: &mut AttemptBudget,
    ) -> Vec<CalibrationResponse> {
        if crate::cell_current::process::pooled_calibration(self.profile) {
            self.pooled_references(requests, budget)
        } else {
            self.parallel_references(requests, budget)
        }
    }

    /// Uneven calibration: save the condition's compact row and confirm it
    /// reads back, then retire its three switching raws. Static-control raws
    /// are shared across conditions and stay.
    fn retire_validated_condition(
        &mut self,
        condition: usize,
        reference: &PreparedModelReference,
        invocations: &[CalibrationInvocationRecord],
        budget: &mut AttemptBudget,
    ) -> Result<()> {
        if !self.admission.is_uneven_calibration() {
            return Ok(());
        }
        let row = reference.row_artifact()?;
        let expected =
            crate::cell_current::model::CheckedModelReference::model_row(reference, self.profile)?;
        self.retire_condition(condition, &row, &expected, invocations, budget)
    }
}

impl NativeCoordinator<'_> {
    /// Save the row, then retire the switching raws only if the saved file
    /// reads back exactly.
    fn retire_condition(
        &mut self,
        condition: usize,
        row: &[u8],
        expected: &crate::cell_current::model::TableRow,
        invocations: &[CalibrationInvocationRecord],
        budget: &mut AttemptBudget,
    ) -> Result<()> {
        self.save_validated_row(condition, row, expected, budget)?;
        // A precision-check rung keeps every raw output for its grading replay.
        if self
            .profile
            .uneven_rerun()
            .is_some_and(|rerun| rerun.rung.retain_raws)
        {
            return Ok(());
        }
        self.retire_switching_raws(condition, invocations, budget)
    }

    fn save_validated_row(
        &mut self,
        condition: usize,
        row: &[u8],
        expected: &crate::cell_current::model::TableRow,
        budget: &mut AttemptBudget,
    ) -> Result<()> {
        if parse_row_artifact(row, self.inputs, self.profile)? != *expected {
            return Err(Error::Evidence(
                "saved model row does not encode the validated row".into(),
            ));
        }
        let path = PathBuf::from(format!("rows/condition-{condition:05}.bin"));
        budget.reserve_retirement_artifact(row.len() as u64)?;
        self.attempt.write_new(&path, row)?;
        let saved = self.attempt.read_recorded_artifact(&path)?;
        if saved != row || parse_row_artifact(&saved, self.inputs, self.profile)? != *expected {
            return Err(Error::Evidence(
                "saved model row does not read back as the validated row".into(),
            ));
        }
        Ok(())
    }

    /// For each of the condition's three switching calls (never shared with
    /// another condition): check the raw against its recorded hash, write its
    /// removal record, and only then delete it and return its reservation.
    fn retire_switching_raws(
        &mut self,
        condition: usize,
        invocations: &[CalibrationInvocationRecord],
        budget: &mut AttemptBudget,
    ) -> Result<()> {
        let prefix = self.driver.output_prefix().ok_or_else(|| {
            Error::Process("uneven calibration lacks its native output prefix".into())
        })?;
        let prefix_name = prefix
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::Process("native output prefix has no label".into()))?
            .to_owned();
        if invocations.len() != 9 {
            return Err(Error::Evidence(
                "validated condition does not have nine invocation records".into(),
            ));
        }
        for (level, record) in invocations[..3].iter().enumerate() {
            let CalibrationInvocationState::Returned {
                raw_sha256,
                deck_sha256,
                reused_from_ordinal: None,
            } = &record.state
            else {
                return Err(Error::Evidence(
                    "validated switching call is not an original native return".into(),
                ));
            };
            let switching = if self.profile.interior_probe() {
                CaseKind::Pilot
            } else {
                CaseKind::Calibration
            };
            if record.key.kind() != switching || usize::from(record.key.level()) != level {
                return Err(Error::Evidence(
                    "validated condition records are not in canonical order".into(),
                ));
            }
            let source = self
                .reuse_sources
                .remove(deck_sha256.as_str())
                .ok_or_else(|| {
                    Error::Evidence("validated switching raw has no retained source".into())
                })?;
            let run_name = source
                .run_dir
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| name.starts_with("call-"))
                .map(str::to_owned);
            let (Some(run_name), true, true) = (
                run_name,
                source.run_dir.parent() == Some(prefix.as_path()),
                &source.raw_sha256 == raw_sha256,
            ) else {
                return Err(Error::Evidence(
                    "validated switching raw is not this attempt's recorded output".into(),
                ));
            };
            let anchor = self.retired.anchor.as_ref().ok_or_else(|| {
                Error::Process("uneven calibration lacks its anchored output prefix".into())
            })?;
            let inspected =
                anchor.inspect(&run_name, raw_sha256.as_str(), budget.raw_byte_cap())?;
            let ordinal = condition * 9 + level;
            let entry = serde_json::json!({
                "ordinal": ordinal,
                "invocation_key": record.key,
                "path": format!("{prefix_name}/{run_name}/trace.raw"),
                "byte_len": inspected.byte_len(),
                "sha256": raw_sha256,
            });
            let bytes = serde_json::to_vec(&entry)
                .map_err(|_| Error::Evidence("raw-removal record serialization failed".into()))?;
            budget.reserve_retirement_artifact(bytes.len() as u64)?;
            self.attempt.write_new(
                Path::new(&format!("raw-removals/call-{ordinal:06}.json")),
                &bytes,
            )?;
            // The deck is never served again once its removal may have begun.
            self.retired.decks.insert(deck_sha256.as_str().to_owned());
            match anchor.retire(&run_name, &inspected, &format!("call-{ordinal:06}.raw")) {
                Ok(()) => {
                    self.retired.records.push(entry);
                    budget.release_deleted_raw()?;
                }
                // Removed but not durably synced: listed, reservation kept.
                Err(evidence::RetireFailure::Removed(error)) => {
                    let mut entry = entry;
                    entry["removal_sync_failed"] = true.into();
                    self.retired.records.push(entry);
                    return Err(error);
                }
                Err(evidence::RetireFailure::Kept(error)) => return Err(error),
            }
        }
        Ok(())
    }
}

impl NativeCoordinator<'_> {
    #[allow(clippy::too_many_arguments)]
    fn finish_reference(
        &self,
        case: &Case,
        key: &InvocationKey,
        budget: &mut AttemptBudget,
        mut proof: R2NativeInvocationProof,
        trace: Trace,
        before: &NativeRecipeMeasuredCodeState,
        after: &NativeRecipeMeasuredCodeState,
    ) -> Result<Trace> {
        verify_response(&trace, case, key.level(), self.inputs, self.profile)?;
        proof.verify_for_invocation(&key)?;
        if proof.raw_sha256 != *trace.provenance().raw_sha256()
            || proof.deck_sha256 != *trace.provenance().context().deck_sha256()
            || Some(&proof.parsed_raw_component_sha256)
                != trace.provenance().parsed_raw_component_sha256()
            || proof.effective_settings != *trace.provenance().context().effective_settings()
            || proof.staged_tree_index != StagedNativeSourceIndex::from_r2_manifest(self.inputs)?
            || trace
                .provenance()
                .native_maximum_step_observation()
                .map(|observation| observation.observed_maximum_gap_s())
                != Some(proof.maximum_timestep_proof.observed_maximum_gap_s)
        {
            return Err(Error::Evidence(
                "calibration trace and native proof identities disagree".into(),
            ));
        }
        proof.bind_reviewed_code_identity(reviewed_r2_code_identity(
            before,
            after,
            self.review,
        )?)?;
        let bytes = serde_json::to_vec(&proof)
            .map_err(|_| Error::Evidence("calibration native proof serialization failed".into()))?;
        budget.reserve_artifact(bytes.len() as u64)?;
        self.attempt
            .write_new(&r2_invocation_artifact_path(&key)?, &bytes)?;
        // A reused call staged nothing and holds no staging reservation.
        if proof.reused_native_call.is_none() {
            proof.cleanup_staging(self.inputs)?;
            budget.release_readiness_staging_after_cleanup()?;
        }
        Ok(trace)
    }
}

#[cfg(test)]
mod tests;

/// Manifest calibration limits with any exact-profile child timeout applied.
fn calibration_run_limits(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<crate::cell_current::types::RunLimits> {
    let limits = inputs.phase_limits().calibration().clone();
    let limits = if profile.long_preparation_calibration() {
        limits.for_long_preparation_calibration()
    } else {
        limits
    };
    match crate::cell_current::process::calibration_child_timeout_s(profile) {
        Some(seconds) => limits.with_per_child_wall_timeout_s(seconds),
        None => Ok(limits),
    }
}

#[allow(clippy::too_many_arguments)]
fn publish_at_with(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
    readiness: &CalibrationReadiness,
    issue: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    driver: &mut dyn NativeCalibrationDriver,
) -> Result<CalibrationPublication> {
    publish_mode_at_with(
        inputs,
        profile,
        attempt_root,
        label,
        readiness,
        issue,
        review,
        resolver,
        driver,
        CalibrationMode::Ordinary,
    )
}

/// Which admission and protocol a calibration attempt uses.
#[derive(Debug, Clone)]
enum CalibrationMode {
    Ordinary,
    Uneven,
    /// One failed-point rerun rung, with its record for the summary.
    UnevenRerun(serde_json::Value),
}

/// The uneven calibration uses its own admission and the manifest's limits
/// unchanged, records failures, and retires validated switching raws. A rerun
/// rung does the same with the rerun admission over its listed conditions.
#[allow(clippy::too_many_arguments)]
fn publish_mode_at_with(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
    readiness: &CalibrationReadiness,
    issue: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    driver: &mut dyn NativeCalibrationDriver,
    mode: CalibrationMode,
) -> Result<CalibrationPublication> {
    let uneven = !matches!(mode, CalibrationMode::Ordinary);
    let pre = measure_reviewed_r2_code_state(resolver, &review)?;
    let admission = match &mode {
        CalibrationMode::Ordinary => NativeAttemptAdmission::try_new_calibration(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        CalibrationMode::Uneven => NativeAttemptAdmission::try_new_uneven_calibration(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        CalibrationMode::UnevenRerun(_) => NativeAttemptAdmission::try_new_uneven_rerun(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
    };
    let pooled = crate::cell_current::process::pooled_calibration(profile);
    if uneven && !pooled {
        return Err(Error::Process(
            "the uneven calibration requires pooled dispatch".into(),
        ));
    }
    let limits = if uneven {
        inputs.phase_limits().calibration().clone()
    } else {
        calibration_run_limits(inputs, profile)?
    };
    let mut budget = AttemptBudget::try_new(&limits)?;
    budget.enable_calibration_storage(inputs.calibration_grid())?;
    if pooled {
        budget.enable_pooled_calibration_window(
            (crate::cell_current::process::POOLED_CALIBRATION_WINDOW_CONDITIONS * 9) as u64,
        )?;
    }
    if uneven {
        budget.enable_raw_deletion()?;
    }
    evidence::require_attempt_label_absent_creating_root(attempt_root, label)?;
    driver.reserve_output_prefix(label)?;
    let anchor = if uneven {
        let prefix = driver
            .output_prefix()
            .ok_or_else(|| Error::Process("uneven calibration lacks its output prefix".into()))?;
        Some(evidence::NativeRawRetirement::open(&prefix)?)
    } else {
        None
    };
    let attempt = evidence::new_attempt_creating_root(attempt_root, label)?;
    let mut coordinator = NativeCoordinator {
        inputs,
        profile,
        admission: &admission,
        review: &review,
        resolver,
        driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws {
            anchor,
            ..RetiredRaws::default()
        },
        #[cfg(test)]
        fail_worker_spawn_at: None,
    };
    let mut report = calibrate_with_budget(inputs, profile, budget, &mut coordinator)?;
    // Model construction must not create an unchecked interval before publication.
    let post = coordinator.measure();
    let identity_failed = coordinator.code_identity_failed;
    let removed = std::mem::take(&mut coordinator.retired.records);
    let anchor = coordinator.retired.anchor.take();
    drop(coordinator);
    let removal_manifest = if uneven {
        report.record_failures();
        let bytes = serde_json::to_vec(&serde_json::json!({
            "format": "powerscope-uneven-calibration-raw-removal-v1",
            "attempt_label": label,
            "rule": "AGENTS.md retention amendment, October 24, 2026: a validated condition's switching raws after its compact row is saved",
            "removed_count": removed.len(),
            "removed": removed,
        }))
        .map_err(|_| Error::Evidence("raw-removal manifest serialization failed".into()))?;
        report.claim_raw_removal_manifest(bytes.len() as u64)?;
        anchor
            .as_ref()
            .ok_or_else(|| {
                Error::Process("uneven calibration lacks its anchored output prefix".into())
            })?
            .publish_manifest(&bytes)?;
        Some((
            removed.len(),
            format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&bytes)),
        ))
    } else {
        None
    };
    if identity_failed {
        report.invalidate_native(Error::Approval(
            "calibration measured code identity changed".into(),
        ));
    }
    let recipe = match post {
        Ok(post) if !identity_failed => Some(NativeRecipeEvidenceBinding::try_new_reviewed(
            inputs,
            profile,
            issue.clone(),
            reviewed_r2_code_identity(&pre, &post, &review)?,
            review.clone(),
        )?),
        _ => None,
    };
    let mut native_evidence = serde_json::json!({
        "readiness_summary_sha256": CalibrationReadiness::SHA256,
        "implementation_review": review,
        "attempt_issue_status": issue,
        "native_recipe_evidence": recipe,
        "code_identity_failed": identity_failed,
        "measured_clean_head_at_admission": pre.head,
        "output_prefix_label": label,
        "reserved_invocation_count": report.budget().launch_count(),
        "launched_invocation_count": report.budget().spawned_child_count(),
        "storage_reserved_byte_upper_bound": report.budget().reserved_artifact_bytes(),
    });
    if crate::cell_current::process::pooled_calibration(profile) {
        native_evidence["reused_invocation_count"] = report.reused_invocation_count().into();
    }
    if let CalibrationMode::UnevenRerun(record) = &mode {
        native_evidence["failed_point_rerun"] = record.clone();
    }
    if let Some((count, sha256)) = removal_manifest {
        native_evidence["deleted_raw_count"] = count.into();
        native_evidence["released_raw_reservation_count"] =
            report.budget().deleted_raw_count().into();
        native_evidence["raw_removal_manifest"] = serde_json::json!({
            "path": format!("{label}/raw-removal-manifest.json"),
            "removed_count": count,
            "sha256": sha256,
        });
    }
    report.bind_native_evidence(attempt.calibration_artifact_bindings()?, native_evidence);
    let candidate = report.is_candidate();
    let finished_with_failures = report.is_finished_with_failures();
    let rerun_complete = report.is_rerun_complete();
    let invalid_conditions = report.invalid_conditions();
    let summary_sha256 = report.publish_with_check(&attempt, || {
        // Once already BLOCKED for changed code, retaining that refusal is
        // safe. A candidate or other terminal result must still bind the
        // reviewed tree immediately before its summary is committed.
        if !identity_failed {
            measure_reviewed_r2_code_state(resolver, &review)?;
        }
        Ok(())
    })?;
    Ok(CalibrationPublication {
        candidate,
        finished_with_failures,
        rerun_complete,
        invalid_conditions,
        attempt_label: label.to_owned(),
        summary_sha256,
        failure_detail: report.failure_detail(),
    })
}

/// Check each promoted recipe's genuine completed predecessor before any label.
fn verify_cell_truncation_prerequisite(root: &Path, profile: &ReferenceProfile) -> Result<()> {
    if profile
        .full51_precision_arm()
        .is_some_and(crate::cell_current::full51_precision::Arm::is_clock_grid)
    {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("clock-grid evidence repository is unavailable"))?;
        let completed = evidence::read_clock_balance_calibration_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_balance_calibration_prerequisite(
            &completed,
        )?;
        let stopped = evidence::read_clock_quarter_grid_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_quarter_grid_prerequisite(&stopped)?;
    }

    if matches!(
        profile.full51_precision_arm(),
        Some(
            crate::cell_current::full51_precision::Arm::ClockChargeGrid
                | crate::cell_current::full51_precision::Arm::ClockFirstOrderGrid
                | crate::cell_current::full51_precision::Arm::ClockEulerGrid
                | crate::cell_current::full51_precision::Arm::ClockIterationGrid
                | crate::cell_current::full51_precision::Arm::ClockNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockBypassIterationGrid
                | crate::cell_current::full51_precision::Arm::ClockBypass200kGrid
                | crate::cell_current::full51_precision::Arm::ClockBypass750kGrid
                | crate::cell_current::full51_precision::Arm::ClockLevelIterationGrid
                | crate::cell_current::full51_precision::Arm::ClockLevel200kGrid
                | crate::cell_current::full51_precision::Arm::ClockSwitchingTrapezoidalGrid
                | crate::cell_current::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSplitNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSelectiveNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSelectiveFineGrid
                | crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid
                | crate::cell_current::full51_precision::Arm::ClockHalfNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockMiddleTrapezoidalGrid
                | crate::cell_current::full51_precision::Arm::ClockBypass500kGrid
        )
    ) {
        let repository = root.parent().and_then(Path::parent).ok_or_else(|| {
            Error::approval("stopped clock-grid evidence repository is unavailable")
        })?;
        let stopped = evidence::read_clock_charge_grid_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_charge_grid_prerequisite(&stopped)?;
    }

    if profile.clock_selective_midpoint_calibration() {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("101-pass evidence repository is unavailable"))?;
        let records = evidence::read_clock_selective_midpoint_calibration_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_selective_midpoint_calibration_prerequisite(&records)?;
    }
    if profile.clock_balance_calibration() {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("seven-pass evidence repository is unavailable"))?;
        let records = evidence::read_clock_balance_calibration_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_balance_calibration_prerequisite(
            &records,
        )?;
    }
    if profile.full51_precision_arm()
        == Some(crate::cell_current::full51_precision::Arm::ClockTruncationFiveEighth)
    {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("clock balance evidence repository is unavailable"))?;
        let completed = evidence::read_clock_truncation_calibration_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_truncation_calibration_prerequisite(
            &completed,
        )?;
        let stopped = evidence::read_clock_balance_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_balance_prerequisite(&stopped)?;
    }

    if profile.clock_truncation_calibration() {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("six-pass evidence repository is unavailable"))?;
        let records = evidence::read_clock_truncation_calibration_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_clock_truncation_calibration_prerequisite(
            &records,
        )?;
    }
    if profile.cell_truncation_calibration()
        || profile.full51_precision_arm()
            == Some(crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter)
    {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("five-pass evidence repository is unavailable"))?;
        let records = evidence::read_cell_truncation_prerequisite(repository)?;
        crate::cell_current::full51_precision::verify_cell_truncation_prerequisite(&records)?;
        if profile.full51_precision_arm()
            == Some(crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter)
        {
            let records = evidence::read_clock_truncation_prerequisite(repository)?;
            crate::cell_current::full51_precision::verify_clock_truncation_prerequisite(&records)?;
        }
    }
    Ok(())
}

/// Live entry point; default tests instead inject the child and code resolver.
pub fn publish_native_calibration(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<CalibrationPublication> {
    publish_native_mode(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        false,
    )
}

/// Live uneven-grid calibration (plan step 4). `inputs` are the uneven-grid
/// inputs; the profile is derived from the candidate54 `base_profile`, parsed
/// on its own fine-grid `base_inputs`, through the fixed policy.
pub fn publish_native_uneven_calibration(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base_profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<CalibrationPublication> {
    let profile = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::POLICY_BYTES,
        inputs,
        base_inputs,
        base_profile,
    )?;
    publish_native_mode(
        inputs,
        &profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        true,
    )
}

fn publish_native_mode(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
    uneven: bool,
) -> Result<CalibrationPublication> {
    let live = LiveCalibration::open(
        inputs,
        profile,
        readiness_summary,
        issue_bytes,
        review_bytes,
    )?;
    let mut resolver = RepositoryCodeIdentityResolver::new(live.root.clone());
    let interrupts = NativeInterruptGuard::register()?;
    let mut driver = live.driver(&interrupts);
    publish_mode_at_with(
        inputs,
        profile,
        Path::new("scratch/cell-current"),
        label,
        &live.readiness,
        live.issue,
        live.review,
        &mut resolver,
        &mut driver,
        if uneven {
            CalibrationMode::Uneven
        } else {
            CalibrationMode::Ordinary
        },
    )
}

/// The checked records and repository of a live native calibration.
struct LiveCalibration {
    readiness: CalibrationReadiness,
    issue: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    root: PathBuf,
}

impl LiveCalibration {
    fn open(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        readiness_summary: &[u8],
        issue_bytes: &[u8],
        review_bytes: &[u8],
    ) -> Result<Self> {
        let readiness = CalibrationReadiness::from_bytes(readiness_summary)?;
        let issue = parse_native_attempt_issue_status(issue_bytes)?;
        let review = NativeRecipeImplementationReview::parse(review_bytes)?;
        super::super::process::verify_r2_review_inputs(inputs, profile, &review)?;
        let identity = review
            .run_identity()
            .ok_or_else(|| Error::approval("calibration requires a version-2 review identity"))?;
        let executable = std::env::current_exe()
            .map_err(|_| Error::approval("could not locate calibration executable"))?;
        identity.verify_executable(&executable)?;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        if std::env::current_dir()
            .map_err(|_| Error::approval("could not locate calibration repository"))?
            != root
        {
            return Err(Error::approval(
                "calibration must run from its reviewed repository root",
            ));
        }
        verify_r2_governing_record_identities(&root, &review)?;
        verify_cell_truncation_prerequisite(&root, profile)?;
        Ok(Self {
            readiness,
            issue,
            review,
            root,
        })
    }

    fn driver(&self, interrupts: &NativeInterruptGuard) -> CheckedR2NativeReadinessDriver {
        let mut driver =
            CheckedR2NativeReadinessDriver::new(PathBuf::from("scratch/cell-current-native-runs"));
        driver.interrupted = interrupts.flag();
        driver
    }
}

/// The failed-point rerun's rung attempts, in order.
#[derive(Debug)]
pub struct RerunPublication {
    rungs: Vec<CalibrationPublication>,
    remaining: Vec<(u16, u8, u8)>,
    stopped: bool,
}

impl RerunPublication {
    /// Every rung that ran, in order.
    pub fn rungs(&self) -> &[CalibrationPublication] {
        &self.rungs
    }
    /// Every listed condition validated in some rung.
    pub fn is_complete(&self) -> bool {
        !self.stopped && self.remaining.is_empty()
    }
    /// Every rung finished, and some listed conditions validated in none.
    pub fn is_finished_with_failures(&self) -> bool {
        !self.stopped && !self.remaining.is_empty()
    }
    /// Listed conditions no finished rung validated.
    pub fn remaining_conditions(&self) -> &[(u16, u8, u8)] {
        &self.remaining
    }
}

/// Run the failed-point rerun's rungs in order (plan step 5). Rung `x` is
/// the attempt `<label>-x` over the listed conditions no earlier rung
/// validated. A rung that neither completes nor finishes with failures stops
/// the rerun; no later rung starts.
#[allow(clippy::too_many_arguments)]
fn rerun_at_with(
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
    policy: &crate::cell_current::uneven_rerun::RerunPolicy,
    attempt_root: &Path,
    label: &str,
    readiness: &CalibrationReadiness,
    issue: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    driver_for_rung: &mut dyn FnMut() -> Box<dyn NativeCalibrationDriver>,
) -> Result<RerunPublication> {
    let mut remaining = policy.conditions().to_vec();
    let mut rungs: Vec<CalibrationPublication> = Vec::new();
    for &rung in policy.rungs() {
        if remaining.is_empty() {
            break;
        }
        let profile = policy.rung_profile(uneven, rung, remaining.clone())?;
        let record = serde_json::json!({
            "policy_sha256": policy.identity(),
            "rung": rung.id.to_string(),
            "conditions": remaining
                .iter()
                .map(|(event, slew, load)| serde_json::json!([event, slew, load]))
                .collect::<Vec<_>>(),
            "source_attempt_label": policy.source_attempt_label(),
            "source_summary_sha256": policy.source_summary_sha256(),
            "previous_rung_summary_sha256": rungs.last().map(CalibrationPublication::summary_sha256),
        });
        let mut driver = driver_for_rung();
        let publication = publish_mode_at_with(
            inputs,
            &profile,
            attempt_root,
            &format!("{label}-{}", rung.id),
            readiness,
            issue.clone(),
            review.clone(),
            resolver,
            driver.as_mut(),
            CalibrationMode::UnevenRerun(record),
        )?;
        let finished = publication.is_rerun_complete() || publication.is_finished_with_failures();
        // A stopped rung may leave conditions unrun, so only a finished rung
        // narrows the outstanding set.
        if finished {
            remaining = publication.invalid_conditions().to_vec();
        }
        rungs.push(publication);
        if !finished {
            return Ok(RerunPublication {
                rungs,
                remaining,
                stopped: true,
            });
        }
    }
    Ok(RerunPublication {
        rungs,
        remaining,
        stopped: false,
    })
}

/// Live failed-point rerun (plan step 5) under `policy_bytes`, one of the
/// fixed rerun policies, whose source terminal summary is `source_summary`.
/// Its records are checked against the policy before any label is reserved.
/// On the refined-grid inputs only the refined ladder and probe parse.
#[allow(clippy::too_many_arguments)]
pub fn publish_native_uneven_rerun(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base_profile: &ReferenceProfile,
    policy_bytes: &[u8],
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
    source_summary: &Path,
) -> Result<RerunPublication> {
    publish_rerun_policy(
        inputs,
        base_inputs,
        base_profile,
        policy_bytes,
        label,
        [readiness_summary, issue_bytes, review_bytes],
        Some(source_summary),
    )
}

/// Live refined-grid calibration of the new nodes
/// (`docs/development/uneven-grid-refined-plan.md`): `inputs` are the
/// refined-grid inputs and `policy_bytes` the fixed new-node policy, whose
/// single rung runs every refined node off the uneven grid. Its list follows
/// from the grid, so there is no source summary to check; the uneven grid's
/// rows join at assembly.
#[allow(clippy::too_many_arguments)]
pub fn publish_native_refined_calibration(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base_profile: &ReferenceProfile,
    policy_bytes: &[u8],
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<RerunPublication> {
    publish_rerun_policy(
        inputs,
        base_inputs,
        base_profile,
        policy_bytes,
        label,
        [readiness_summary, issue_bytes, review_bytes],
        None,
    )
}

/// A rerun policy on its grid's calibration profile: the uneven grid's
/// policies and the refined grid's ladder and probe, each checked against
/// its source summary, or the refined grid's new-node policy, which has none.
fn publish_rerun_policy(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base_profile: &ReferenceProfile,
    policy_bytes: &[u8],
    label: &str,
    [readiness_summary, issue_bytes, review_bytes]: [&[u8]; 3],
    source_summary: Option<&Path>,
) -> Result<RerunPublication> {
    // The inputs choose the grid's calibration profile; each rerun policy
    // parses only on its own grid's inputs.
    let calibration_policy = if inputs.calibration_grid()
        == crate::cell_current::types::CalibrationGrid::UnevenRefined
    {
        crate::cell_current::uneven_grid::REFINED_POLICY_BYTES
    } else {
        crate::cell_current::uneven_grid::POLICY_BYTES
    };
    let uneven = crate::cell_current::uneven_grid::parse(
        calibration_policy,
        inputs,
        base_inputs,
        base_profile,
    )?;
    let policy = crate::cell_current::uneven_rerun::parse(policy_bytes, inputs, &uneven)?;
    match source_summary {
        Some(source) => {
            crate::cell_current::uneven_rerun::verify_source(source, &policy, inputs, &uneven)?
        }
        None if policy.is_refined_nodes() => {}
        None => {
            return Err(Error::approval(
                "only the refined grid's new-node policy runs without a source summary",
            ))
        }
    }
    // Every rung shares the policy identity the review record binds.
    let first = policy.rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())?;
    let live = LiveCalibration::open(inputs, &first, readiness_summary, issue_bytes, review_bytes)?;
    let mut resolver = RepositoryCodeIdentityResolver::new(live.root.clone());
    let interrupts = NativeInterruptGuard::register()?;
    let mut driver_for_rung =
        || -> Box<dyn NativeCalibrationDriver> { Box::new(live.driver(&interrupts)) };
    rerun_at_with(
        inputs,
        &uneven,
        &policy,
        Path::new("scratch/cell-current"),
        label,
        &live.readiness,
        live.issue.clone(),
        live.review.clone(),
        &mut resolver,
        &mut driver_for_rung,
    )
}

mod parallel;

mod preparation_diagnostic;
pub use preparation_diagnostic::{
    publish_native_bounded_recovery_diagnostic, publish_native_five_case_probe,
    publish_native_full51_precision_diagnostic, publish_native_nand_baseline_probe,
    publish_native_preparation_diagnostic, publish_native_preparation_precision_probe,
    publish_native_preparation_qualification, publish_native_settling_probe,
    publish_native_uneven_grid_pilot, PreparationDiagnosticPublication,
};
