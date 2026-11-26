use super::*;
use crate::cell_current::{load_inputs, parse_inputs, parse_profile, process};
use std::sync::atomic::{AtomicU64, Ordering};

fn bytes(path: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn ready() -> CalibrationReadiness {
    CalibrationReadiness::from_bytes(&bytes(
        "docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-6/summary.json",
    ))
    .unwrap()
}

fn inputs() -> (InputManifest, ReferenceProfile) {
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-calibration-provisional.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

fn records(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> (
    NativeAttemptIssueStatus,
    NativeRecipeImplementationReview,
    Resolver,
) {
    let (_, _, issue, review, _, state) =
        super::super::tests::fake_r2_readiness_components_for_inputs(true);
    let mut record = serde_json::to_value(review).unwrap();
    record["run_identity"]["input_manifest_sha256"] =
        serde_json::json!(inputs.original_bytes_sha256());
    record["run_identity"]["profile_sha256"] = serde_json::json!(profile.profile_sha256());
    let review =
        NativeRecipeImplementationReview::parse(&serde_json::to_vec(&record).unwrap()).unwrap();
    (
        issue,
        review,
        Resolver {
            state,
            calls: 0,
            fail_at: usize::MAX,
        },
    )
}

struct Resolver {
    state: NativeRecipeMeasuredCodeState,
    calls: usize,
    fail_at: usize,
}
impl NativeRecipeCodeIdentityResolver for Resolver {
    fn measure(&mut self) -> Result<NativeRecipeMeasuredCodeState> {
        self.calls += 1;
        if self.calls == self.fail_at {
            return Err(Error::approval("synthetic changed code"));
        }
        Ok(self.state.clone())
    }
}

struct Root(PathBuf);
impl Root {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "droop-native-calibration-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct FailureDriver {
    reserved: usize,
    calls: usize,
}
impl NativeCalibrationDriver for FailureDriver {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        self.reserved += 1;
        Ok(())
    }
    fn invoke(
        &mut self,
        _: &InputManifest,
        _: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        key: &InvocationKey,
        _: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        assert_eq!(key.phase(), InvocationPhase::Calibration);
        assert_eq!(
            (
                key.event().get(),
                key.slew_index(),
                key.load_index(),
                key.level()
            ),
            (0, 0, 0, 0)
        );
        budget.admit_launch()?;
        budget.record_child_spawn();
        self.calls += 1;
        retain_r2_diagnostic_streams(attempt, key, b"synthetic private diagnostic", b"", budget)?;
        Err(Error::Process("synthetic child failure".into()))
    }
}

#[test]
fn calibration_amendment_changes_only_the_approved_storage_fields_and_profile_binding() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    assert!(process::calibration_r2_inputs(&inputs));
    assert!(process::calibration_r2_profile(&profile));
    let mut previous: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/input-manifest-r2-readiness.json",
    ))
    .unwrap();
    previous["phase_limits"]["calibration"]["raw_byte_cap"] = serde_json::json!(16 * 1024 * 1024);
    previous["phase_limits"]["calibration"]["attempt_byte_cap"] =
        serde_json::json!(144_u64 * 1024 * 1024 * 1024);
    let current: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/input-manifest-r2-calibration.json",
    ))
    .unwrap();
    assert_eq!(previous, current);
    let mut previous: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json",
    ))
    .unwrap();
    previous["input_manifest_sha256"] = serde_json::json!(inputs.original_bytes_sha256());
    let current: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-provisional.json",
    ))
    .unwrap();
    assert_eq!(previous, current);
    assert_eq!(profile.ngspice_command_header(), "ngspice-47, Build ");
    assert_eq!(
        process::r2_executable_path(&inputs),
        "/opt/homebrew/Cellar/ngspice/47/bin/ngspice"
    );
    let (issue, review, _) = records(&inputs, &profile);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &profile, issue.clone(), &review)
            .is_err()
    );
    let mut changed =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-provisional.json");
    changed.push(b' ');
    let changed = parse_profile(&changed, &inputs).unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &changed,
        issue,
        &review,
        &ready()
    )
    .is_err());
    let mut changed = bytes("fixtures/cell-current/input-manifest-r2-calibration.json");
    changed.push(b' ');
    assert!(!process::calibration_r2_inputs(
        &parse_inputs(&changed).unwrap()
    ));
}

#[test]
fn calibration_readiness_requires_the_exact_retained_measured_result() {
    let original =
        bytes("docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-6/summary.json");
    assert!(CalibrationReadiness::from_bytes(&original).is_ok());
    let summary: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(summary["outcome"], "ready");
    assert_eq!(summary["completed_invocation_count"], 756);
    assert_eq!(
        summary["invocation_inventory"].as_array().unwrap().len(),
        756
    );
    assert_eq!(summary["invocations"].as_array().unwrap().len(), 756);
    for field in [
        "outcome",
        "completed_invocation_count",
        "invocations",
        "native_recipe_evidence",
    ] {
        let mut altered = summary.clone();
        altered[field] = serde_json::Value::Null;
        assert!(CalibrationReadiness::from_bytes(&serde_json::to_vec(&altered).unwrap()).is_err());
    }
    assert!(CalibrationReadiness::from_bytes(b"{\"outcome\":\"ready\"}").is_err());
}

#[test]
fn calibration_amendment_preserves_all_6804_canonical_decks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let previous_inputs = parse_inputs(&bytes(
        "fixtures/cell-current/input-manifest-r2-readiness.json",
    ))
    .unwrap();
    let previous_profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"),
        &previous_inputs,
    )
    .unwrap();
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for (case, previous) in events::cases(&inputs, kind)
            .unwrap()
            .iter()
            .zip(events::cases(&previous_inputs, kind).unwrap())
        {
            for level in 0..3 {
                assert_eq!(
                    render_checked_deck(&inputs, &profile, case, level)
                        .unwrap()
                        .bytes(),
                    render_checked_deck(&previous_inputs, &previous_profile, &previous, level)
                        .unwrap()
                        .bytes()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn native_calibration_late_code_failure_does_not_commit_a_summary() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    resolver.fail_at = 5;
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(publish_at_with(
        &inputs,
        &profile,
        &root.0,
        "late",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver
    )
    .is_err());
    assert_eq!(driver.calls, 1);
    assert!(root.0.join("late/cases/case-0000.json").exists());
    assert!(!root.0.join("late/summary.json").exists());
    assert!(evidence::new_attempt(&root.0, "late").is_err());
}

#[test]
fn calibration_reserves_the_full_6804_call_inventory_without_releasing_retained_output() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    let initial = budget.reserved_artifact_bytes();
    assert_eq!(initial, (756 + 128 + 8) * 1024 * 1024 + 256);
    for index in 0..6804 {
        budget.reserve_readiness_invocation().unwrap();
        assert_eq!(
            budget.reserved_artifact_bytes(),
            initial + (index + 1) * 21 * 1024 * 1024 + 64 * 1024 * 1024
        );
        budget.admit_launch().unwrap();
        budget.reserve_native_diagnostic_streams(10, 0).unwrap();
        budget.reserve_artifact(100).unwrap();
        budget.release_readiness_staging_after_cleanup().unwrap();
    }
    assert_eq!(
        budget.reserved_artifact_bytes() + 64 * 1024 * 1024,
        150_827_172_096
    );
    assert!(
        budget.reserved_artifact_bytes() < inputs.phase_limits().calibration().attempt_byte_cap()
    );
    assert!(budget.admit_launch().is_err());
}

#[test]
fn native_calibration_failure_retains_streams_and_stops_without_retry() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    for fail_at in [usize::MAX, 2, 3, 4] {
        let (inputs, profile) = inputs();
        let (issue, review, mut resolver) = records(&inputs, &profile);
        resolver.fail_at = fail_at;
        let mut driver = FailureDriver {
            reserved: 0,
            calls: 0,
        };
        let root = Root::new();
        let result = publish_at_with(
            &inputs,
            &profile,
            &root.0,
            "one",
            &ready(),
            issue.clone(),
            review.clone(),
            &mut resolver,
            &mut driver,
        )
        .unwrap();
        assert!(!result.is_candidate());
        assert_eq!(
            result.failure_detail(),
            Some(if fail_at == usize::MAX {
                "process error: synthetic child failure"
            } else {
                "approval error: calibration measured code identity changed"
            })
        );
        assert_eq!(driver.reserved, 1);
        let calls = if fail_at == 2 { 0 } else { 1 };
        assert_eq!(driver.calls, calls);
        let summary: serde_json::Value =
            serde_json::from_slice(&fs::read(root.0.join("one/summary.json")).unwrap()).unwrap();
        assert_eq!(
            summary["native_evidence"]["launched_invocation_count"],
            calls
        );
        assert_eq!(
            summary["native_evidence"]["code_identity_failed"],
            fail_at != usize::MAX
        );
        assert_eq!(summary["outcome"], "blocked");
        assert!(summary["library"].is_null());
        assert_eq!(summary["invocations"].as_array().unwrap().len(), 6804);
        if calls == 1 {
            let path =
                "one/invocations/calibration/event-00-calibration-slew-0-load-0/level-0.stdout.txt";
            assert_eq!(
                fs::read(root.0.join(path)).unwrap(),
                b"synthetic private diagnostic"
            );
        }
        assert!(publish_at_with(
            &inputs,
            &profile,
            &root.0,
            "one",
            &ready(),
            issue,
            review,
            &mut resolver,
            &mut driver
        )
        .is_err());
        assert_eq!(driver.reserved, 1);
    }
}

#[test]
fn native_calibration_refuses_wrong_review_before_reserving_outputs() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let mut value = serde_json::to_value(review).unwrap();
    value["run_identity"]["profile_sha256"] = serde_json::json!("f".repeat(64));
    let review =
        NativeRecipeImplementationReview::parse(&serde_json::to_vec(&value).unwrap()).unwrap();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    let root = Root::new();
    assert!(publish_at_with(
        &inputs,
        &profile,
        &root.0,
        "unused",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    assert_eq!(driver.calls, 0);
    assert!(!root.0.join("unused").exists());
}

struct ReplayDriver {
    corrupt: bool,
}
impl NativeCalibrationDriver for ReplayDriver {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        budget.admit_launch()?;
        budget.record_child_spawn();
        let stdout=bytes("docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-5/invocations/readiness/event-03-calibration_final_control-slew-1-load-1/level-0.stdout.txt");
        let streams = retain_r2_diagnostic_streams(attempt, key, &stdout, b"", budget)?;
        let direct = validate_retained_r2_diagnostics(
            inputs, profile, key, &stdout, b"", &streams, attempt, budget,
        )?;
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            inputs,
            profile,
            key.level(),
            direct.clone(),
        )?;
        let rendered = render_checked_deck(inputs, profile, case, key.level() as usize)?;
        let context = RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            inputs,
            profile,
            effective.clone(),
        )?;
        let raw = bytes("fixtures/cell-current/ngspice-47-r2-settling-trace.raw.txt");
        let trace = parse_retained_r2_trace(&raw, case, profile, &context, key, attempt, budget)?;
        let mut proof = R2NativeInvocationProof::from_checked_components(
            key.clone(),
            StagedNativeSourceIndex::from_r2_manifest(inputs)?,
            context.deck_sha256().clone(),
            trace.provenance().raw_sha256().clone(),
            trace
                .provenance()
                .parsed_raw_component_sha256()
                .unwrap()
                .clone(),
            direct,
            effective,
            trace
                .provenance()
                .native_maximum_step_observation()
                .unwrap()
                .clone(),
            None,
        )?;
        if self.corrupt {
            proof.raw_sha256 = Sha256::try_new("f".repeat(64), "synthetic mismatch")?;
        }
        Ok((proof, trace))
    }
}

#[test]
fn native_calibration_adapter_replays_saved_bytes_and_checks_proof_before_cleanup() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    for corrupt in [false, true] {
        let (inputs, profile) = inputs();
        let (issue, review, mut resolver) = records(&inputs, &profile);
        let admission = NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &profile,
            issue,
            &review,
            &ready(),
        )
        .unwrap();
        let root = Root::new();
        let attempt = evidence::new_attempt(&root.0, "replay").unwrap();
        let mut driver = ReplayDriver { corrupt };
        let mut coordinator = NativeCoordinator {
            inputs: &inputs,
            profile: &profile,
            admission: &admission,
            review: &review,
            resolver: &mut resolver,
            driver: &mut driver,
            attempt: &attempt,
            code_identity_failed: false,
            reuse_sources: HashMap::new(),
            failed_sources: HashMap::new(),
            retired: RetiredRaws::default(),
            fail_worker_spawn_at: None,
        };
        let case = events::cases(&inputs, CaseKind::CalibrationFinalControl)
            .unwrap()
            .into_iter()
            .find(|c| {
                c.id().event().get() == 3 && c.id().slew_index() == 1 && c.id().load_index() == 1
            })
            .unwrap();
        let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
        budget
            .enable_calibration_storage(inputs.calibration_grid())
            .unwrap();
        let base = budget.reserved_artifact_bytes();
        let result = coordinator.reference(&case, 0, &mut budget);
        assert_eq!(result.is_err(), corrupt);
        assert_eq!(budget.launch_count(), 1);
        assert_eq!(budget.spawned_child_count(), 1);
        assert_eq!(
            budget.reserved_artifact_bytes(),
            base + 21 * 1024 * 1024 + if corrupt { 64 * 1024 * 1024 } else { 0 }
        );
        let path=root.0.join("replay/invocations/calibration/event-03-calibration_final_control-slew-1-load-1/level-0.json");
        assert_eq!(path.is_file(), !corrupt);
        if !corrupt {
            let proof: serde_json::Value =
                serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            assert_eq!(
                proof["per_call_code_identity"]["measured_clean_head_after"],
                "a".repeat(40)
            );
        }
    }
}

#[test]
fn calibration_refined_grid_preserves_settings_decks_and_exact_admission() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, old_profile) = inputs();
    let original = bytes("fixtures/cell-current/reference-profile-r2-calibration-provisional.json");
    let refined =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-grid-provisional.json");
    let old: serde_json::Value = serde_json::from_slice(&original).unwrap();
    let mut new: serde_json::Value = serde_json::from_slice(&refined).unwrap();
    for (event, old_event) in new["event_grids"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(old["event_grids"].as_array().unwrap())
    {
        let grid = event["time_grid_s"].as_array().unwrap();
        assert!(grid.len() > 3000 && grid.len() <= 11096);
        assert_eq!(grid.first().unwrap(), &serde_json::json!(-8e-9));
        assert_eq!(grid.last().unwrap(), &serde_json::json!(8e-9));
        event["time_grid_s"] = old_event["time_grid_s"].clone();
    }
    assert_eq!(new, old);
    let profile = parse_profile(&refined, &inputs).unwrap();
    assert!(process::calibration_r2_profile(&profile));
    let (issue, review, _) = records(&inputs, &profile);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &profile, issue.clone(), &review)
            .is_err()
    );
    let mut altered = refined.clone();
    altered.push(b' ');
    let altered = parse_profile(&altered, &inputs).unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &altered,
        issue,
        &review,
        &ready()
    )
    .is_err());
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                assert_eq!(
                    render_checked_deck(&inputs, &profile, &case, level)
                        .unwrap()
                        .bytes(),
                    render_checked_deck(&inputs, &old_profile, &case, level)
                        .unwrap()
                        .bytes()
                );
            }
        }
    }
}

#[test]
fn calibration_breakpoint_guards_preserve_voltage_and_fixed_execution_settings() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, old_profile) = inputs();
    let raw =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-breakpoint-provisional.json");
    let profile = parse_profile(&raw, &inputs).unwrap();
    let mut new: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let old: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-provisional.json",
    ))
    .unwrap();
    for (event, old_event) in new["event_grids"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(old["event_grids"].as_array().unwrap())
    {
        assert!(event["time_grid_s"].as_array().unwrap().len() <= 11096);
        event["time_grid_s"] = old_event["time_grid_s"].clone();
    }
    assert_eq!(new, old);
    let (issue, review, _) = records(&inputs, &profile);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &profile, issue.clone(), &review)
            .is_err()
    );
    let mut changed = raw;
    changed.push(b' ');
    let changed = parse_profile(&changed, &inputs).unwrap();
    assert!(!process::breakpoint_r2_profile(&changed));
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &changed,
        issue,
        &review,
        &ready()
    )
    .is_err());
    let mut guarded = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let old =
                crate::cell_current::deck::emitted_input_waveforms(&inputs, &old_profile, &case, 0)
                    .unwrap();
            let new =
                crate::cell_current::deck::emitted_input_waveforms(&inputs, &profile, &case, 0)
                    .unwrap();
            for (before, after) in old.inputs().iter().zip(new.inputs()) {
                assert_eq!(before.pin(), after.pin());
                let before = before.curve_v();
                let after = after.curve_v();
                assert_eq!(before.points().first(), after.points().first());
                assert_eq!(before.points().last(), after.points().last());
                for point in after.points() {
                    assert!((point.value() - before.value_at(point.t_s()).unwrap()).abs() <= 1e-12);
                }
                if before.points().len() > 2 {
                    assert_eq!(
                        after.points().len(),
                        before.points().len() + 2 * (before.points().len() - 2)
                    );
                    guarded += 1;
                }
            }
            for level in 0..3 {
                assert_eq!(
                    crate::cell_current::deck::emitted_input_waveforms(
                        &inputs, &profile, &case, level
                    )
                    .unwrap(),
                    new
                );
                let old_deck = render_checked_deck(&inputs, &old_profile, &case, level).unwrap();
                let new_deck = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let old_lines = old_deck
                    .text()
                    .lines()
                    .filter(|line| !line.starts_with("V_IN_"))
                    .collect::<Vec<_>>();
                let new_lines = new_deck
                    .text()
                    .lines()
                    .filter(|line| !line.starts_with("V_IN_"))
                    .collect::<Vec<_>>();
                assert_eq!(old_lines, new_lines);
            }
        }
    }
    assert!(guarded >= 756);
}

#[test]
fn calibration_precision_profile_preserves_stimulus_limits_and_checks_exact_admission() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile("precision", [1e-22, 5e-23, 2.5e-23], [1e-9, 5e-10, 2.5e-10]);
}

#[test]
fn calibration_charge_profile_preserves_stimulus_limits_and_checks_exact_admission() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile("charge", [1e-19, 5e-20, 2.5e-20], [1e-6, 5e-7, 2.5e-7]);
}

#[test]
fn calibration_discontinuous_profile_keeps_native_physics_and_exact_admission() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile(
        "discontinuous",
        [1e-19, 5e-20, 2.5e-20],
        [1e-6, 5e-7, 2.5e-7],
    );
}

#[test]
fn calibration_discontinuous_newton_profile_restores_original_solving_tolerances() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile(
        "discontinuous-newton",
        [1e-19, 5e-20, 2.5e-20],
        [1e-6, 5e-7, 2.5e-7],
    );
}

#[test]
fn calibration_discontinuous_slopes_profile_preserves_settings_and_exact_revision() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile(
        "discontinuous-slopes",
        [1e-19, 5e-20, 2.5e-20],
        [1e-6, 5e-7, 2.5e-7],
    );
}

#[test]
fn calibration_discontinuous_settling_profile_changes_only_final_observation_window() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile(
        "discontinuous-settling",
        [1e-19, 5e-20, 2.5e-20],
        [1e-6, 5e-7, 2.5e-7],
    );
}

#[test]
fn calibration_discontinuous_raw_first_profile_preserves_native_decks_and_exact_route() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_calculation_profile(
        "discontinuous-raw-first",
        [1e-19, 5e-20, 2.5e-20],
        [1e-6, 5e-7, 2.5e-7],
    );
}

#[test]
fn calibration_prepared_profile_changes_only_observation_windows_and_keeps_native_decks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-raw-first-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-prepared-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let previous: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut current: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    let expected = serde_json::json!({"start_s":-3e-9,"end_s":-2e-9});
    assert_eq!(current["event_grids"].as_array().unwrap().len(), 84);
    for (index, grid) in current["event_grids"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        assert_eq!(grid["preparation_settling_window"], expected);
        grid["preparation_settling_window"] =
            previous["event_grids"][index]["preparation_settling_window"].clone();
    }
    assert_eq!(
        current["initial_control_recipe"]["settling_window"],
        expected
    );
    current["initial_control_recipe"] = previous["initial_control_recipe"].clone();
    assert_eq!(current, previous);
    assert!(new.discontinuous_current());
    assert!(new.discontinuous_local_slopes());
    assert!(new.raw_current_comparison_first());
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue, &review).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut decks = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                assert_eq!(
                    render_checked_deck(&inputs, &old, &case, level)
                        .unwrap()
                        .text(),
                    render_checked_deck(&inputs, &new, &case, level)
                        .unwrap()
                        .text()
                );
                decks += 1;
            }
        }
    }
    assert_eq!(decks, 6804);
}

#[test]
fn calibration_guard_profile_moves_only_preparation_and_preserves_every_call() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let previous_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-prepared-provisional.json");
    let current_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-guard-provisional.json");
    let previous = parse_profile(&previous_bytes, &inputs).unwrap();
    let current = parse_profile(&current_bytes, &inputs).unwrap();
    let previous_json: serde_json::Value = serde_json::from_slice(&previous_bytes).unwrap();
    let mut current_json: serde_json::Value = serde_json::from_slice(&current_bytes).unwrap();
    assert_eq!(
        current_json
            .as_object_mut()
            .unwrap()
            .remove("preparation_guard_s"),
        Some(serde_json::json!(1e-9))
    );
    assert_eq!(current_json, previous_json);
    assert!(current.discontinuous_current());
    assert!(current.discontinuous_local_slopes());
    assert!(current.raw_current_comparison_first());
    let (issue, review, _) = records(&inputs, &current);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &current,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &current, issue.clone(), &review)
            .is_err()
    );
    let (_, old_review, _) = records(&inputs, &previous);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &current,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for mutation in [None, Some(0.0), Some(2e-9)] {
        let mut changed: serde_json::Value = serde_json::from_slice(&current_bytes).unwrap();
        if let Some(value) = mutation {
            changed["preparation_guard_s"] = serde_json::json!(value);
        } else {
            changed
                .as_object_mut()
                .unwrap()
                .remove("preparation_guard_s");
        }
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut altered = current_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    let mut moved = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = current.event_grid(case.id().event()).unwrap();
            assert_eq!(grid.preparation_settle_s(), 1e-10);
            assert_eq!(current.preparation_guard_s(grid), 1e-9);
            assert_eq!(previous.preparation_guard_s(grid), 1e-10);
            for level in 0..3 {
                let old = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let new = render_checked_deck(&inputs, &current, &case, level).unwrap();
                // Source lines carry the intentional preparation shift. All options,
                // models, loads, transient duration and diagnostics remain identical.
                let fixed_lines = |text: &str| {
                    text.lines()
                        .filter(|line| !line.starts_with("V_IN_"))
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                };
                assert_eq!(fixed_lines(old.text()), fixed_lines(new.text()));
                let old_inputs = old.into_invocation();
                let new_inputs = new.into_invocation();
                let old_inputs = old_inputs.emitted_inputs().inputs();
                let new_inputs = new_inputs.emitted_inputs().inputs();
                assert_eq!(old_inputs.len(), new_inputs.len());
                for (old_input, new_input) in old_inputs.iter().zip(new_inputs) {
                    assert_eq!(old_input.pin(), new_input.pin());
                    let old_points = old_input.curve_v().points();
                    let new_points = new_input.curve_v().points();
                    assert_eq!(old_points.len(), new_points.len());
                    for (old_point, new_point) in old_points.iter().zip(new_points) {
                        if old_point.t_s() > 0.0 && old_point.t_s() < 2e-9 {
                            assert!((new_point.t_s() - (old_point.t_s() - 0.9e-9)).abs() < 1e-22);
                            assert!((new_point.value() - old_point.value()).abs() < 1e-11);
                            assert!(new_point.t_s() > 0.0);
                            moved += 1;
                        } else {
                            assert_eq!(new_point, old_point);
                        }
                    }
                    for segment in new_points.windows(2) {
                        if segment[0].value() != segment[1].value() && segment[1].t_s() < 2e-9 {
                            assert!(segment[1].t_s() <= 1e-9 + 1e-22);
                        }
                    }
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
    assert!(moved > 0);
}

#[test]
fn calibration_fine_charge_profile_changes_only_solver_charge_accuracy() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-guard-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-fine-charge-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([1e-22, 5e-23, 2.5e-23]))
    );
    assert_eq!(old_json, new_json);
    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for value in [
        serde_json::json!(null),
        serde_json::json!([1e-19, 5e-20, 2.5e-20]),
        serde_json::json!([1e-22, 5e-23]),
        serde_json::json!([-1e-22, 5e-23, 2.5e-23]),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed["charge_tolerances_c"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(
                    new_charge,
                    ([1e-22, 5e-23, 2.5e-23][level], old_charge.1, old_charge.2)
                );
                let old_option = format!(".option chgtol={:.17e}", old_charge.0);
                let new_option = format!(".option chgtol={:.17e}", new_charge.0);
                assert_eq!(before.text().matches(&old_option).count(), 1);
                assert_eq!(after.text().matches(&new_option).count(), 1);
                assert_eq!(
                    before.text().replacen(&old_option, &new_option, 1),
                    after.text()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_charge_scale_profile_changes_only_solver_charge_accuracy() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-iterations-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-charge-scale-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([1e-21, 5e-22, 2.5e-22]))
    );
    assert_eq!(
        old_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([1e-22, 5e-23, 2.5e-23]))
    );
    assert_eq!(old_json, new_json);
    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for value in [
        serde_json::json!(null),
        serde_json::json!([1e-19, 5e-20, 2.5e-20]),
        serde_json::json!([1e-22, 5e-23]),
        serde_json::json!([-1e-22, 5e-23, 2.5e-23]),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed["charge_tolerances_c"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            assert_eq!(
                process::calibration_transient_iteration_limit(&new),
                Some(100)
            );
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(
                    new_charge,
                    ([1e-21, 5e-22, 2.5e-22][level], old_charge.1, old_charge.2)
                );
                let old_option = format!(".option chgtol={:.17e}", old_charge.0);
                let new_option = format!(".option chgtol={:.17e}", new_charge.0);
                assert_eq!(before.text().matches(&old_option).count(), 1);
                assert_eq!(after.text().matches(&new_option).count(), 1);
                assert_eq!(
                    before.text().replacen(&old_option, &new_option, 1),
                    after.text()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_coarse_charge_profile_preserves_both_finer_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-charge-scale-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-coarse-charge-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([5e-22, 5e-22, 2.5e-22]))
    );
    assert_eq!(
        old_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([1e-21, 5e-22, 2.5e-22]))
    );
    assert_eq!(old_json, new_json);
    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for value in [
        serde_json::json!(null),
        serde_json::json!([1e-19, 5e-20, 2.5e-20]),
        serde_json::json!([1e-22, 5e-23]),
        serde_json::json!([-1e-22, 5e-23, 2.5e-23]),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed["charge_tolerances_c"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    let mut changed_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            assert_eq!(
                process::calibration_transient_iteration_limit(&new),
                Some(100)
            );
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(
                    new_charge,
                    ([5e-22, 5e-22, 2.5e-22][level], old_charge.1, old_charge.2)
                );
                let old_option = format!(".option chgtol={:.17e}", old_charge.0);
                let new_option = format!(".option chgtol={:.17e}", new_charge.0);
                assert_eq!(before.text().matches(&old_option).count(), 1);
                assert_eq!(after.text().matches(&new_option).count(), 1);
                assert_eq!(
                    before.text().replacen(&old_option, &new_option, 1),
                    after.text()
                );
                if level == 0 {
                    assert_ne!(before.text(), after.text());
                    changed_count += 1;
                } else {
                    assert_eq!(before.text(), after.text());
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
    assert_eq!(changed_count, 2268);
}

#[test]
fn calibration_iteration_profile_changes_only_transient_iteration_budget() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-fine-charge-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-iterations-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("transient_iteration_limit"),
        Some(serde_json::json!(100))
    );
    assert_eq!(old_json, new_json);
    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for value in [
        serde_json::json!(null),
        serde_json::json!(10),
        serde_json::json!(0),
        serde_json::json!(-100),
        serde_json::json!(100.5),
        serde_json::json!(200),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed["transient_iteration_limit"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                assert_eq!(process::calibration_transient_iteration_limit(&old), None);
                assert_eq!(
                    process::calibration_transient_iteration_limit(&new),
                    Some(100)
                );
                assert!(!before.text().contains("itl4="));
                assert_eq!(after.text().matches(".option itl4=100\n").count(), 1);
                assert_eq!(
                    before.text(),
                    after.text().replace(".option itl4=100\n", "")
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

fn check_calculation_profile(name: &str, charge_c: [f64; 3], voltage_v: [f64; 3]) {
    let (inputs, _) = inputs();
    let old_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-breakpoint-provisional.json");
    let new_bytes = bytes(&format!(
        "fixtures/cell-current/reference-profile-r2-calibration-{name}-provisional.json"
    ));
    let old_profile = parse_profile(&old_bytes, &inputs).unwrap();
    let profile = parse_profile(&new_bytes, &inputs).unwrap();
    let preceding = matches!(name, "discontinuous-settling" | "discontinuous-raw-first").then(|| {
        let previous = if name == "discontinuous-raw-first" { "settling" } else { "slopes" };
        parse_profile(&bytes(&format!("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-{previous}-provisional.json")), &inputs).unwrap()
    });
    let old: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    new["event_grids"][0]["time_grid_s"] = old["event_grids"][0]["time_grid_s"].clone();
    for level in 0..3 {
        if matches!(
            name,
            "discontinuous-newton"
                | "discontinuous-slopes"
                | "discontinuous-settling"
                | "discontinuous-raw-first"
        ) {
            assert_eq!(profile.level(level).unwrap().relative_tolerance(), 1e-5);
            assert_eq!(profile.level(level).unwrap().absolute_tolerance_a(), 1e-12);
        } else {
            assert!(
                profile.level(level).unwrap().relative_tolerance()
                    < old_profile.level(level).unwrap().relative_tolerance()
            );
        }
        assert!(
            profile.level(level).unwrap().absolute_tolerance_a()
                <= old_profile.level(level).unwrap().absolute_tolerance_a()
        );
        new["levels"][level]["relative_tolerance"] =
            old["levels"][level]["relative_tolerance"].clone();
        new["levels"][level]["absolute_tolerance_a"] =
            old["levels"][level]["absolute_tolerance_a"].clone();
    }
    if name.starts_with("discontinuous") {
        assert_eq!(
            new.as_object_mut()
                .unwrap()
                .remove("current_representation")
                .unwrap(),
            if name == "discontinuous-raw-first" {
                "discontinuous-v3"
            } else if matches!(name, "discontinuous-slopes" | "discontinuous-settling") {
                "discontinuous-v2"
            } else {
                "discontinuous-v1"
            }
        );
        assert!(profile.discontinuous_current());
        assert_eq!(
            profile.discontinuous_local_slopes(),
            matches!(
                name,
                "discontinuous-slopes" | "discontinuous-settling" | "discontinuous-raw-first"
            )
        );
    }
    assert_eq!(
        profile.raw_current_comparison_first(),
        name == "discontinuous-raw-first"
    );
    if matches!(name, "discontinuous-settling" | "discontinuous-raw-first") {
        assert_eq!(
            new["final_control_recipe"]["settling_window"],
            serde_json::json!({"start_s":7e-9,"end_s":8e-9})
        );
        new["final_control_recipe"] = old["final_control_recipe"].clone();
        let previous: serde_json::Value = serde_json::from_slice(&bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-slopes-provisional.json")).unwrap();
        let mut exact: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        exact["final_control_recipe"] = previous["final_control_recipe"].clone();
        if name == "discontinuous-raw-first" {
            exact["current_representation"] = previous["current_representation"].clone();
        }
        assert_eq!(exact, previous);
    }
    assert_eq!(new, old);
    let (issue, review, _) = records(&inputs, &profile);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &profile, issue.clone(), &review)
            .is_err()
    );
    let mut changed = new_bytes;
    changed.push(b' ');
    if name.starts_with("discontinuous") {
        assert!(parse_profile(&changed, &inputs).is_err());
    } else {
        let changed = parse_profile(&changed, &inputs).unwrap();
        assert!(process::calibration_precision_tolerances(&changed, 0).is_none());
        assert!(!process::breakpoint_r2_profile(&changed));
        assert!(NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &changed,
            issue,
            &review,
            &ready()
        )
        .is_err());
    }
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old_profile, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                if let Some(previous) = &preceding {
                    assert_eq!(
                        after.text(),
                        render_checked_deck(&inputs, previous, &case, level)
                            .unwrap()
                            .text()
                    );
                }
                assert_eq!(
                    before
                        .text()
                        .lines()
                        .filter(|line| !line.starts_with(".option "))
                        .collect::<Vec<_>>(),
                    after
                        .text()
                        .lines()
                        .filter(|line| !line.starts_with(".option "))
                        .collect::<Vec<_>>()
                );
                let extra = after
                    .text()
                    .lines()
                    .filter(|line| line.starts_with(".option chgtol="))
                    .collect::<Vec<_>>();
                assert_eq!(extra.len(), 1);
                let fields = extra[0]
                    .split_whitespace()
                    .skip(1)
                    .map(|field| field.split_once('=').unwrap())
                    .collect::<Vec<_>>();
                let expected = [
                    ("chgtol", charge_c[level]),
                    ("vntol", voltage_v[level]),
                    ("trtol", 1.0),
                ];
                for ((name, value), (expected_name, expected_value)) in fields.iter().zip(expected)
                {
                    assert_eq!(*name, expected_name);
                    assert_eq!(value.parse::<f64>().unwrap(), expected_value);
                }
            }
        }
    }
}

#[test]
fn calibration_input_corner_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-coarse-charge-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-corners-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v3", "discontinuous-v4")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(!old.input_corner_anchoring());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v4", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_raw_excursions_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-corners-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursions-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v4", "discontinuous-v5")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(!old.retain_raw_excursions());
    assert!(old.input_corner_anchoring() && new.retain_raw_excursions());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v5", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_mixed_comparison_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursions-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-mixed-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v5", "discontinuous-v6")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(!old.mixed_current_comparison());
    assert!(new.mixed_current_comparison());
    assert!(old.input_corner_anchoring() && new.retain_raw_excursions());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v6", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_aggregate_steps_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-mixed-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-aggregate-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v6", "discontinuous-v7")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(!old.aggregate_current_steps());
    assert!(new.aggregate_current_steps());
    assert!(new.mixed_current_comparison());
    assert!(old.input_corner_anchoring() && new.retain_raw_excursions());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v7", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_raw_excursion_timing_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-aggregate-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursion-timing-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v7", "discontinuous-v8")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(old.aggregate_current_steps());
    assert!(!old.raw_excursion_timing());
    assert!(new.raw_excursion_timing());
    assert!(new.aggregate_current_steps());
    assert!(new.mixed_current_comparison());
    assert!(old.input_corner_anchoring() && new.retain_raw_excursions());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v8", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_cluster_estimation_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursion-timing-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-cluster-estimation-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v8", "discontinuous-v9")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(old.aggregate_current_steps());
    assert!(old.raw_excursion_timing());
    assert!(!old.cluster_edge_estimation());
    assert!(new.cluster_edge_estimation());
    assert!(new.raw_excursion_timing());
    assert!(new.aggregate_current_steps());
    assert!(new.mixed_current_comparison());
    assert!(old.input_corner_anchoring() && new.retain_raw_excursions());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v9", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_finest_charge_profile_preserves_both_coarser_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-cluster-estimation-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-finest-charge-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([5e-22, 5e-22, 1.25e-22]))
    );
    assert_eq!(
        old_json
            .as_object_mut()
            .unwrap()
            .remove("charge_tolerances_c"),
        Some(serde_json::json!([5e-22, 5e-22, 2.5e-22]))
    );
    assert_eq!(old_json, new_json);
    assert!(old.cluster_edge_estimation() && new.cluster_edge_estimation());
    assert!(old.raw_excursion_timing() && new.raw_excursion_timing());
    assert!(old.aggregate_current_steps() && new.aggregate_current_steps());
    assert!(old.mixed_current_comparison() && new.mixed_current_comparison());
    assert!(old.retain_raw_excursions() && new.retain_raw_excursions());
    assert!(old.input_corner_anchoring() && new.input_corner_anchoring());
    assert_eq!(
        String::from_utf8(old_bytes.clone())
            .unwrap()
            .replace("2.49999999999999977e-22", "1.24999999999999988e-22")
            .as_bytes(),
        new_bytes.as_slice()
    );

    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for value in [
        serde_json::json!(null),
        serde_json::json!([1e-19, 5e-20, 2.5e-20]),
        serde_json::json!([1e-22, 5e-23]),
        serde_json::json!([-1e-22, 5e-23, 2.5e-23]),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed["charge_tolerances_c"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    let mut changed_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            assert_eq!(
                process::calibration_transient_iteration_limit(&new),
                Some(100)
            );
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(
                    new_charge,
                    ([5e-22, 5e-22, 1.25e-22][level], old_charge.1, old_charge.2)
                );
                let old_option = format!(".option chgtol={:.17e}", old_charge.0);
                let new_option = format!(".option chgtol={:.17e}", new_charge.0);
                assert_eq!(before.text().matches(&old_option).count(), 1);
                assert_eq!(after.text().matches(&new_option).count(), 1);
                assert_eq!(
                    before.text().replacen(&old_option, &new_option, 1),
                    after.text()
                );
                if level == 2 {
                    assert_ne!(before.text(), after.text());
                    changed_count += 1;
                } else {
                    assert_eq!(before.text(), after.text());
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
    assert_eq!(changed_count, 2268);
}

#[test]
fn calibration_binary_step_profile_refines_steps_without_changing_waveforms_or_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-cluster-estimation-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-binary-step-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("native_raw_encoding"),
        Some(serde_json::json!("ngspice-real-f64-le"))
    );
    for level in 0..3 {
        let before = old_json["levels"][level]["maximum_timestep_s"]
            .as_f64()
            .unwrap();
        let after = new_json["levels"][level]["maximum_timestep_s"]
            .as_f64()
            .unwrap();
        assert_eq!(before / 2.0, after);
        old_json["levels"][level]["maximum_timestep_s"] = serde_json::json!(after);
    }
    assert!(!old.binary_native_raw() && new.binary_native_raw());
    assert_eq!(old_json, new_json);
    assert!(old.cluster_edge_estimation() && new.cluster_edge_estimation());
    assert!(old.raw_excursion_timing() && new.raw_excursion_timing());
    assert!(old.aggregate_current_steps() && new.aggregate_current_steps());
    assert!(old.mixed_current_comparison() && new.mixed_current_comparison());
    assert!(old.retain_raw_excursions() && new.retain_raw_excursions());
    assert!(old.input_corner_anchoring() && new.input_corner_anchoring());

    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for (field, value) in [
        ("native_raw_encoding", serde_json::json!(null)),
        ("native_raw_encoding", serde_json::json!("ascii")),
        (
            "native_raw_encoding",
            serde_json::json!("ngspice-real-f64-be"),
        ),
        (
            "charge_tolerances_c",
            serde_json::json!([5e-22, 5e-22, 1.25e-22]),
        ),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed[field] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    let mut changed_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            assert_eq!(
                process::calibration_transient_iteration_limit(&new),
                Some(100)
            );
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(new_charge, old_charge);
                assert_eq!(
                    old.level(level).unwrap().maximum_timestep_s() / 2.0,
                    new.level(level).unwrap().maximum_timestep_s()
                );
                let old_tran = before
                    .text()
                    .lines()
                    .find(|s| s.starts_with(".tran "))
                    .unwrap();
                let new_tran = after
                    .text()
                    .lines()
                    .find(|s| s.starts_with(".tran "))
                    .unwrap();
                let old_tokens: Vec<_> = old_tran.split_whitespace().collect();
                let new_tokens: Vec<_> = new_tran.split_whitespace().collect();
                assert_eq!(old_tokens.len(), 5);
                assert_eq!(new_tokens.len(), 5);
                for i in [1, 4] {
                    assert_eq!(
                        old_tokens[i].parse::<f64>().unwrap() / 2.0,
                        new_tokens[i].parse::<f64>().unwrap()
                    );
                }
                for i in [0, 2, 3] {
                    assert_eq!(old_tokens[i], new_tokens[i]);
                }
                assert_eq!(
                    before.text().replacen(old_tran, new_tran, 1).replacen(
                        "set filetype=ascii",
                        "set filetype=binary",
                        1
                    ),
                    after.text()
                );
                changed_count += 1;
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
    assert_eq!(changed_count, 6804);
}

#[test]
fn calibration_supplemental_timing_profile_preserves_all_native_calculations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-binary-step-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-supplemental-timing-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    assert!(
        String::from_utf8(old_bytes)
            .unwrap()
            .replace("discontinuous-v9", "discontinuous-v10")
            .as_bytes()
            == new_bytes,
        "profile bytes differ beyond the representation marker"
    );
    assert!(old.aggregate_current_steps());
    assert!(old.raw_excursion_timing());
    assert!(old.cluster_edge_estimation());
    assert!(!old.supplemental_raw_timing() && new.supplemental_raw_timing());
    assert!(old.binary_native_raw() && new.binary_native_raw());
    assert!(new.cluster_edge_estimation());
    assert!(new.raw_excursion_timing());
    assert!(new.aggregate_current_steps());
    assert!(new.mixed_current_comparison());
    assert!(old.input_corner_anchoring() && new.retain_raw_excursions());
    assert!(
        new.input_corner_anchoring()
            && new.raw_current_comparison_first()
            && new.discontinuous_local_slopes()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let changed = String::from_utf8(new_bytes.clone())
        .unwrap()
        .replace("discontinuous-v10", "discontinuous-unreviewed");
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn calibration_refined_step_profile_refines_steps_without_changing_waveforms_or_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-supplemental-timing-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-refined-step-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for level in 0..3 {
        let before = old_json["levels"][level]["maximum_timestep_s"]
            .as_f64()
            .unwrap();
        let after = new_json["levels"][level]["maximum_timestep_s"]
            .as_f64()
            .unwrap();
        assert_eq!(before / 2.0, after);
        old_json["levels"][level]["maximum_timestep_s"] = serde_json::json!(after);
    }
    assert!(old.binary_native_raw() && new.binary_native_raw());
    assert!(old.supplemental_raw_timing() && new.supplemental_raw_timing());
    assert_eq!(old_json, new_json);
    assert!(old.cluster_edge_estimation() && new.cluster_edge_estimation());
    assert!(old.raw_excursion_timing() && new.raw_excursion_timing());
    assert!(old.aggregate_current_steps() && new.aggregate_current_steps());
    assert!(old.mixed_current_comparison() && new.mixed_current_comparison());
    assert!(old.retain_raw_excursions() && new.retain_raw_excursions());
    assert!(old.input_corner_anchoring() && new.input_corner_anchoring());

    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for (field, value) in [
        ("native_raw_encoding", serde_json::json!(null)),
        ("native_raw_encoding", serde_json::json!("ascii")),
        (
            "native_raw_encoding",
            serde_json::json!("ngspice-real-f64-be"),
        ),
        (
            "charge_tolerances_c",
            serde_json::json!([5e-22, 5e-22, 1.25e-22]),
        ),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed[field] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    let mut changed_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            assert_eq!(
                process::calibration_transient_iteration_limit(&new),
                Some(100)
            );
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(new_charge, old_charge);
                assert_eq!(
                    old.level(level).unwrap().maximum_timestep_s() / 2.0,
                    new.level(level).unwrap().maximum_timestep_s()
                );
                let old_tran = before
                    .text()
                    .lines()
                    .find(|s| s.starts_with(".tran "))
                    .unwrap();
                let new_tran = after
                    .text()
                    .lines()
                    .find(|s| s.starts_with(".tran "))
                    .unwrap();
                let old_tokens: Vec<_> = old_tran.split_whitespace().collect();
                let new_tokens: Vec<_> = new_tran.split_whitespace().collect();
                assert_eq!(old_tokens.len(), 5);
                assert_eq!(new_tokens.len(), 5);
                for i in [1, 4] {
                    assert_eq!(
                        old_tokens[i].parse::<f64>().unwrap() / 2.0,
                        new_tokens[i].parse::<f64>().unwrap()
                    );
                }
                for i in [0, 2, 3] {
                    assert_eq!(old_tokens[i], new_tokens[i]);
                }
                assert_eq!(before.text().replacen(old_tran, new_tran, 1), after.text());
                changed_count += 1;
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
    assert_eq!(changed_count, 6804);
}

#[test]
fn calibration_backward_euler_profile_preserves_inputs_steps_tolerances_and_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-refined-step-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-backward-euler-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("maximum_integration_order"),
        Some(serde_json::json!(1))
    );
    for level in 0..3 {
        assert_eq!(old_json["levels"][level]["integration_method"], "gear");
        assert_eq!(
            new_json["levels"][level]["integration_method"],
            "trapezoidal"
        );
        old_json["levels"][level]["integration_method"] = serde_json::json!("trapezoidal");
    }
    assert_eq!(process::calibration_maximum_integration_order(&old), None);
    assert_eq!(
        process::calibration_maximum_integration_order(&new),
        Some(1)
    );
    assert!(old.binary_native_raw() && new.binary_native_raw());
    assert!(old.supplemental_raw_timing() && new.supplemental_raw_timing());
    assert_eq!(old_json, new_json);
    assert!(old.cluster_edge_estimation() && new.cluster_edge_estimation());
    assert!(old.raw_excursion_timing() && new.raw_excursion_timing());
    assert!(old.aggregate_current_steps() && new.aggregate_current_steps());
    assert!(old.mixed_current_comparison() && new.mixed_current_comparison());
    assert!(old.retain_raw_excursions() && new.retain_raw_excursions());
    assert!(old.input_corner_anchoring() && new.input_corner_anchoring());

    assert!(
        new.discontinuous_current()
            && new.discontinuous_local_slopes()
            && new.raw_current_comparison_first()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for (field, value) in [
        ("maximum_integration_order", serde_json::json!(null)),
        ("maximum_integration_order", serde_json::json!(2)),
        ("native_raw_encoding", serde_json::json!(null)),
        ("native_raw_encoding", serde_json::json!("ascii")),
        (
            "native_raw_encoding",
            serde_json::json!("ngspice-real-f64-be"),
        ),
        (
            "charge_tolerances_c",
            serde_json::json!([5e-22, 5e-22, 1.25e-22]),
        ),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed[field] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    let mut changed_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(new.preparation_guard_s(grid), 1e-9);
            assert_eq!(
                process::calibration_transient_iteration_limit(&new),
                Some(100)
            );
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.clone().into_invocation().emitted_inputs(),
                    after.clone().into_invocation().emitted_inputs()
                );
                let old_charge = process::calibration_precision_tolerances(&old, level).unwrap();
                let new_charge = process::calibration_precision_tolerances(&new, level).unwrap();
                assert_eq!(new_charge, old_charge);
                assert_eq!(
                    old.level(level).unwrap().maximum_timestep_s(),
                    new.level(level).unwrap().maximum_timestep_s()
                );
                assert_eq!(
                    before
                        .text()
                        .replacen(".option method=gear", ".option method=trap", 1)
                        .replacen(
                            ".option itl4=100\n",
                            ".option maxord=1\n.option itl4=100\n",
                            1
                        ),
                    after.text()
                );
                changed_count += 1;
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
    assert_eq!(changed_count, 6804);
}

#[derive(Clone, Copy)]
enum ParallelFault {
    Numerical,
    Process,
    ProcessSecond,
    Panic,
    Spawn,
}

struct ParallelFake {
    fault: ParallelFault,
    ordinal: usize,
    cancel: Arc<AtomicBool>,
    barrier: Arc<std::sync::Barrier>,
    active: Arc<std::sync::atomic::AtomicUsize>,
    peak: Arc<std::sync::atomic::AtomicUsize>,
    calls: Arc<std::sync::Mutex<Vec<usize>>>,
    numerical: Option<serde_json::Value>,
}
impl NativeCalibrationDriver for ParallelFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        Some(self.cancel.clone())
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        self.numerical.take()
    }
    fn fork_call(&mut self, ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        Ok(Box::new(Self {
            fault: self.fault,
            ordinal,
            cancel: self.cancel.clone(),
            barrier: self.barrier.clone(),
            active: self.active.clone(),
            peak: self.peak.clone(),
            calls: self.calls.clone(),
            numerical: None,
        }))
    }
    fn invoke(
        &mut self,
        _: &InputManifest,
        _: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        _: &InvocationKey,
        _: &Case,
        budget: &mut AttemptBudget,
        _: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        budget.admit_launch()?;
        budget.record_child_spawn();
        self.calls.lock().unwrap().push(self.ordinal);
        let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(active, Ordering::SeqCst);
        if !matches!(self.fault, ParallelFault::Spawn) {
            self.barrier.wait();
        }
        if !matches!(self.fault, ParallelFault::Numerical) {
            if self.ordinal % 2
                == if matches!(self.fault, ParallelFault::ProcessSecond) {
                    0
                } else {
                    1
                }
                || matches!(self.fault, ParallelFault::Spawn)
            {
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
                while !self.cancel.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
                    std::thread::yield_now();
                }
                assert!(
                    self.cancel.load(Ordering::SeqCst),
                    "peer must receive cancellation before join"
                );
            }
            self.active.fetch_sub(1, Ordering::SeqCst);
            if matches!(self.fault, ParallelFault::Panic) && self.ordinal % 2 == 0 {
                self.numerical = Some(serde_json::json!({"stale_token": true}));
                panic!("synthetic worker panic");
            }
            return Err(Error::Process("synthetic hard failure".into()));
        }
        budget.reserve_native_diagnostic_streams(0, 0)?;
        budget.reserve_artifact(20)?;
        budget.release_readiness_staging_after_cleanup()?;
        self.numerical = Some(serde_json::json!({"synthetic_ordinal": self.ordinal}));
        self.active.fetch_sub(1, Ordering::SeqCst);
        Err(Error::Trace("synthetic unsettled waveform".into()))
    }
}

#[test]
fn parallel_native_workers_overlap_bound_concurrency_and_drain_on_hard_failure() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let cases = events::cases(&inputs, CaseKind::Calibration).unwrap();
    for (fault, fail_worker_spawn_at) in [
        (ParallelFault::Numerical, None),
        (ParallelFault::Process, None),
        (ParallelFault::ProcessSecond, None),
        (ParallelFault::Panic, None),
        (ParallelFault::Spawn, Some(0)),
        (ParallelFault::Spawn, Some(1)),
    ] {
        let (issue, review, mut resolver) = records(&inputs, &profile);
        let admission = NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &profile,
            issue,
            &review,
            &ready(),
        )
        .unwrap();
        let root = Root::new();
        let attempt = evidence::new_attempt_creating_root(&root.0, "parallel-test").unwrap();
        let mut driver = ParallelFake {
            fault,
            ordinal: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            barrier: Arc::new(std::sync::Barrier::new(2)),
            active: Arc::new(0.into()),
            peak: Arc::new(0.into()),
            calls: Arc::new(std::sync::Mutex::new(Vec::new())),
            numerical: None,
        };
        let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
        budget
            .enable_calibration_storage(inputs.calibration_grid())
            .unwrap();
        let requests: Vec<_> = (0..6)
            .map(|ordinal| CalibrationRequest {
                ordinal,
                case: &cases[ordinal % 2],
                level: ordinal / 2,
            })
            .collect();
        let mut coordinator = NativeCoordinator {
            inputs: &inputs,
            profile: &profile,
            admission: &admission,
            review: &review,
            resolver: &mut resolver,
            driver: &mut driver,
            attempt: &attempt,
            code_identity_failed: false,
            reuse_sources: HashMap::new(),
            failed_sources: HashMap::new(),
            retired: RetiredRaws::default(),
            fail_worker_spawn_at,
        };
        let responses = coordinator.reference_batch(&requests, &mut budget);
        drop(coordinator);
        if matches!(fault, ParallelFault::Spawn) {
            assert!(driver.peak.load(Ordering::SeqCst) <= 1);
        } else {
            assert_eq!(driver.peak.load(Ordering::SeqCst), 2);
        }
        assert_eq!(
            driver.active.load(Ordering::SeqCst),
            0,
            "both workers must be drained before return"
        );
        if matches!(fault, ParallelFault::Numerical) {
            assert_eq!(responses.len(), 6);
            assert!(!budget.is_poisoned());
            assert!(!driver.cancel.load(Ordering::SeqCst));
            for (index, response) in responses.iter().enumerate() {
                assert!(response.result.is_err());
                assert_eq!(
                    response.numerical_evidence.as_ref().unwrap()["synthetic_ordinal"],
                    index
                );
                assert!(
                    response.numerical_evidence.as_ref().unwrap()["per_call_code_identity"]
                        .is_object()
                );
            }
        } else {
            assert_eq!(responses.len(), 2);
            assert!(responses
                .iter()
                .all(|r| r.result.is_err() && r.numerical_evidence.is_none()));
            assert!(budget.is_poisoned());
            let expected = if matches!(fault, ParallelFault::ProcessSecond) {
                1
            } else {
                fail_worker_spawn_at.unwrap_or(0)
            };
            assert_eq!(
                responses
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| r.initiated_cancellation.then_some(i))
                    .collect::<Vec<_>>(),
                vec![expected]
            );
        }
        if matches!(fault, ParallelFault::Spawn) {
            assert!(budget.spawned_child_count() <= 1);
            assert!(responses.iter().any(|r| r
                .result
                .as_ref()
                .unwrap_err()
                .to_string()
                .contains("thread creation failed")));
        } else {
            assert_eq!(budget.spawned_child_count() as usize, responses.len());
        }
        let mut calls = driver.calls.lock().unwrap().clone();
        calls.sort();
        assert_eq!(
            calls,
            (0..budget.spawned_child_count() as usize).collect::<Vec<_>>()
        );
    }
}

#[test]
fn parallel_profile_preserves_all_6804_native_calculations_and_rejects_protocol_mutations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-backward-euler-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-backward-euler-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json
            .as_object_mut()
            .unwrap()
            .remove("calibration_execution"),
        Some(serde_json::json!({"workers":2,"numerical_failures":"collect_all_conditions"}))
    );
    assert_eq!(old_json, new_json);
    assert!(!process::parallel_calibration(&old));
    assert!(process::parallel_calibration(&new));
    assert_eq!(
        process::calibration_maximum_integration_order(&new),
        Some(1)
    );
    assert!(
        new.binary_native_raw() && new.supplemental_raw_timing() && new.cluster_edge_estimation()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for execution in [
        serde_json::json!(null),
        serde_json::json!({"workers":1,"numerical_failures":"collect_all_conditions"}),
        serde_json::json!({"workers":3,"numerical_failures":"collect_all_conditions"}),
        serde_json::json!({"workers":2,"numerical_failures":"fail_fast"}),
    ] {
        let mut changed: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
        changed["calibration_execution"] = execution;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.bytes(), after.bytes());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level).unwrap(),
                    process::calibration_precision_tolerances(&new, level).unwrap()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn trapezoidal_profile_preserves_all_inputs_limits_and_parallel_protocol() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-backward-euler-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-trapezoidal-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(old_json["maximum_integration_order"], 1);
    assert_eq!(new_json["maximum_integration_order"], 2);
    old_json["maximum_integration_order"] = serde_json::json!(2);
    assert_eq!(old_json, new_json);
    assert_eq!(
        process::calibration_maximum_integration_order(&new),
        Some(2)
    );
    assert!(process::parallel_calibration(&old) && process::parallel_calibration(&new));
    assert!(
        new.binary_native_raw() && new.supplemental_raw_timing() && new.cluster_edge_estimation()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for (field, value) in [
        ("maximum_integration_order", serde_json::json!(null)),
        ("maximum_integration_order", serde_json::json!(3)),
        (
            "calibration_execution",
            serde_json::json!({"workers":3,"numerical_failures":"collect_all_conditions"}),
        ),
        ("native_raw_encoding", serde_json::json!("ascii")),
        (
            "current_representation",
            serde_json::json!("discontinuous-v9"),
        ),
        (
            "charge_tolerances_c",
            serde_json::json!([5e-22, 5e-22, 1.25e-22]),
        ),
    ] {
        let mut changed = new_json.clone();
        changed[field] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before
                        .text()
                        .replacen(".option maxord=1\n", ".option maxord=2\n", 1),
                    after.text()
                );
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn damped_trapezoidal_profile_preserves_all_inputs_limits_and_parallel_protocol() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-trapezoidal-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-damped-trapezoidal-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert!(old_json.get("trapezoidal_damping").is_none());
    assert_eq!(new_json["trapezoidal_damping"], 0.495);
    old_json["trapezoidal_damping"] = serde_json::json!(0.495);
    assert_eq!(old_json, new_json);
    assert_eq!(
        process::calibration_maximum_integration_order(&new),
        Some(2)
    );
    assert!(process::parallel_calibration(&old) && process::parallel_calibration(&new));
    assert!(
        new.binary_native_raw() && new.supplemental_raw_timing() && new.cluster_edge_estimation()
    );
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(
        NativeAttemptAdmission::try_new_reviewed(&inputs, &new, issue.clone(), &review).is_err()
    );
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    assert_eq!(process::calibration_trapezoidal_damping(&old), None);
    assert_eq!(process::calibration_trapezoidal_damping(&new), Some(0.495));
    for (field, value) in [
        ("trapezoidal_damping", serde_json::json!(null)),
        ("trapezoidal_damping", serde_json::json!(0.5)),
        ("maximum_integration_order", serde_json::json!(null)),
        ("maximum_integration_order", serde_json::json!(3)),
        (
            "calibration_execution",
            serde_json::json!({"workers":3,"numerical_failures":"collect_all_conditions"}),
        ),
        ("native_raw_encoding", serde_json::json!("ascii")),
        (
            "current_representation",
            serde_json::json!("discontinuous-v9"),
        ),
        (
            "charge_tolerances_c",
            serde_json::json!([5e-22, 5e-22, 1.25e-22]),
        ),
    ] {
        let mut changed = new_json.clone();
        changed[field] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    before.text().replacen(
                        ".option maxord=2\n",
                        ".option maxord=2\n.option xmu=4.94999999999999996e-1\n",
                        1
                    ),
                    after.text()
                );
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn gear_timeout_profile_reproduces_attempt_28_decks_with_parallel_collection_and_child_limit() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-refined-step-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-gear-timeout-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(new_json["calibration_child_timeout_s"], 120);
    assert_eq!(
        new_json["calibration_execution"],
        serde_json::json!({"workers": 2, "numerical_failures": "collect_all_conditions"})
    );
    let stripped = new_json.as_object_mut().unwrap();
    stripped.remove("calibration_child_timeout_s");
    stripped.remove("calibration_execution");
    assert_eq!(old_json, new_json);

    // Gear-2 exactly as attempt 28: no damping or maximum-order option.
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        process::calibration_transient_iteration_limit(&old)
    );
    assert!(process::calibration_r2_profile(&new));
    assert!(process::parallel_calibration(&new) && !process::parallel_calibration(&old));
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
    ] {
        assert_eq!(before, after);
    }
    assert!(new.binary_native_raw() && new.supplemental_raw_timing());
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    // Only the calibration child limit changes; every other limit is the manifest's.
    let manifest = inputs.phase_limits().calibration().clone();
    assert_eq!(calibration_run_limits(&inputs, &old).unwrap(), manifest);
    let limits = calibration_run_limits(&inputs, &new).unwrap();
    assert_eq!(
        limits.per_child_wall_timeout(),
        std::time::Duration::from_secs(120)
    );
    assert_eq!(
        manifest.per_child_wall_timeout(),
        std::time::Duration::from_secs(30)
    );
    assert_eq!(
        limits.clone().with_per_child_wall_timeout_s(30).unwrap(),
        manifest
    );
    assert_eq!(
        limits.total_attempt_wall_timeout(),
        std::time::Duration::from_secs(204_120)
    );
    assert!(manifest.clone().with_per_child_wall_timeout_s(0).is_err());
    assert!(manifest.with_per_child_wall_timeout_s(204_121).is_err());
    assert_eq!(process::calibration_child_timeout_s(&old), None);

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    // New fields are bound to this exact profile; trapezoidal options are refused.
    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for (field, value) in [
        ("calibration_child_timeout_s", serde_json::json!(null)),
        ("calibration_child_timeout_s", serde_json::json!(30)),
        ("calibration_child_timeout_s", serde_json::json!(121)),
        ("calibration_execution", serde_json::json!(null)),
        ("maximum_integration_order", serde_json::json!(2)),
        ("trapezoidal_damping", serde_json::json!(0.495)),
    ] {
        let mut changed = original.clone();
        changed[field] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut old_with_timeout = old_json.clone();
    old_with_timeout["calibration_child_timeout_s"] = serde_json::json!(120);
    assert!(parse_profile(&serde_json::to_vec(&old_with_timeout).unwrap(), &inputs).is_err());
    let mut changed = new_bytes;
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    // Every native deck and emitted input is byte-identical to attempt 28's profile.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn unmatched_alignment_profile_is_the_gear_profile_plus_one_comparison_rule() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-gear-timeout-provisional.json");
    let new_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-unmatched-alignment-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["unmatched_jump_alignment"],
        crate::cell_current::inputs::UNMATCHED_JUMP_ALIGNMENT
    );
    new_json
        .as_object_mut()
        .unwrap()
        .remove("unmatched_jump_alignment");
    assert_eq!(old_json, new_json);

    // Only the comparison route changes; execution, limits and budgets are the Gear-2 profile's.
    assert!(new.unmatched_jump_alignment() && !old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        process::calibration_transient_iteration_limit(&old)
    );
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    // The rule field is bound to this exact profile and value.
    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!("nearest_interval"),
    ] {
        let mut changed = original.clone();
        changed["unmatched_jump_alignment"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut old_with_rule = old_json.clone();
    old_with_rule["unmatched_jump_alignment"] =
        crate::cell_current::inputs::UNMATCHED_JUMP_ALIGNMENT.into();
    assert!(parse_profile(&serde_json::to_vec(&old_with_rule).unwrap(), &inputs).is_err());

    // Every native deck and emitted input is byte-identical to the Gear-2 profile.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn wide_feature_profile_is_the_alignment_profile_plus_one_comparison_rule() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-unmatched-alignment-provisional.json");
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-wide-feature-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["wide_feature_alignment"],
        crate::cell_current::inputs::WIDE_FEATURE_ALIGNMENT
    );
    new_json
        .as_object_mut()
        .unwrap()
        .remove("wide_feature_alignment");
    assert_eq!(old_json, new_json);

    // Only the wide-feature route is added; both profiles keep the jump alignment.
    assert!(new.wide_feature_alignment() && !old.wide_feature_alignment());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    // The rule field is bound to its exact profiles and value.
    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!("any_wide_feature"),
    ] {
        let mut changed = original.clone();
        changed["wide_feature_alignment"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut old_with_rule = old_json.clone();
    old_with_rule["wide_feature_alignment"] =
        crate::cell_current::inputs::WIDE_FEATURE_ALIGNMENT.into();
    assert!(parse_profile(&serde_json::to_vec(&old_with_rule).unwrap(), &inputs).is_err());

    // Every native deck stays byte-identical to attempt 32's decks.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn feature_crossing_profile_preserves_decks_limits_and_review_binding() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-wide-feature-provisional.json",
    );
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-feature-crossing-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["raw_feature_timing"],
        "unique_half_amplitude_crossing"
    );
    new_json
        .as_object_mut()
        .unwrap()
        .remove("raw_feature_timing");
    assert_eq!(old_json, new_json);

    // Only feature timestamps change; both profiles keep wide-feature and jump alignment.
    assert!(new.feature_crossing_timing() && !old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    // The rule field is bound to its exact profiles and value.
    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!("any_wide_feature"),
    ] {
        let mut changed = original.clone();
        changed["raw_feature_timing"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut old_with_rule = old_json.clone();
    old_with_rule["raw_feature_timing"] = "unique_half_amplitude_crossing".into();
    assert!(parse_profile(&serde_json::to_vec(&old_with_rule).unwrap(), &inputs).is_err());

    // Every native deck stays byte-identical to attempt 32's decks.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn subfeature_profile_preserves_decks_limits_and_review_binding() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-feature-crossing-provisional.json",
    );
    let new_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-subfeature-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["raw_subfeature_timing"],
        "mutual_nearest_turning_points"
    );
    new_json
        .as_object_mut()
        .unwrap()
        .remove("raw_subfeature_timing");
    assert_eq!(old_json, new_json);

    // Only feature timestamps change; both profiles keep wide-feature and jump alignment.
    assert!(new.subfeature_timing() && !old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    // The rule field is bound to its exact profiles and value.
    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!("any_wide_feature"),
    ] {
        let mut changed = original.clone();
        changed["raw_subfeature_timing"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut old_with_rule = old_json.clone();
    old_with_rule["raw_subfeature_timing"] = "mutual_nearest_turning_points".into();
    assert!(parse_profile(&serde_json::to_vec(&old_with_rule).unwrap(), &inputs).is_err());

    // Every native deck stays byte-identical to attempt 32's decks.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.text(), after.text());
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn uniform_charge_profile_changes_only_charge_and_requires_its_own_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-subfeature-provisional.json");
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["charge_tolerances_c"],
        serde_json::json!([6.25e-23, 6.25e-23, 6.25e-23])
    );
    new_json["charge_tolerances_c"] = old_json["charge_tolerances_c"].clone();
    assert_eq!(old_json, new_json);
    assert!(new.subfeature_timing() && old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!([5e-22, 5e-22, 2.5e-22]),
        serde_json::json!([6.25e-23, 6.25e-23]),
    ] {
        let mut changed = original.clone();
        changed["charge_tolerances_c"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes.clone();
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    // All 6,804 decks change exactly their charge tolerance token.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let old_charge = process::calibration_precision_tolerances(&old, level)
                    .unwrap()
                    .0;
                assert_eq!(
                    process::calibration_precision_tolerances(&new, level),
                    Some((6.25e-23, [1e-6, 5e-7, 2.5e-7][level], 1.0))
                );
                assert_eq!(
                    before.text().replace(
                        &format!("chgtol={old_charge:.17e}"),
                        &format!("chgtol={:.17e}", 6.25e-23)
                    ),
                    after.text()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn uniform_charge_5e22_profile_raises_only_the_finest_charge_tolerance() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-subfeature-provisional.json");
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-5e22-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["charge_tolerances_c"],
        serde_json::json!([5e-22, 5e-22, 5e-22])
    );
    new_json["charge_tolerances_c"] = old_json["charge_tolerances_c"].clone();
    assert_eq!(old_json, new_json);
    assert!(new.subfeature_timing() && old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!([5e-22, 5e-22, 2.5e-22]),
        serde_json::json!([6.25e-23, 6.25e-23, 6.25e-23]),
        serde_json::json!([5e-22, 5e-22]),
    ] {
        let mut changed = original.clone();
        changed["charge_tolerances_c"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes.clone();
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        process::calibration_transient_iteration_limit(&old)
    );

    // Levels 0 and 1 render byte-identically to attempt 32's profile; level 2
    // changes only its charge tolerance token (2.5e-22 -> 5e-22).
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let old_charge = process::calibration_precision_tolerances(&old, level)
                    .unwrap()
                    .0;
                assert_eq!(
                    process::calibration_precision_tolerances(&new, level),
                    Some((5e-22, [1e-6, 5e-7, 2.5e-7][level], 1.0))
                );
                assert_eq!(
                    before.text().replace(
                        &format!("chgtol={old_charge:.17e}"),
                        &format!("chgtol={:.17e}", 5e-22)
                    ),
                    after.text()
                );
                if level < 2 {
                    assert_eq!(before.text(), after.text());
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn uniform_charge_iterations_profile_changes_only_iteration_allowance() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-provisional.json",
    );
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-iterations-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["transient_iteration_limit"],
        serde_json::json!(200)
    );
    new_json["transient_iteration_limit"] = old_json["transient_iteration_limit"].clone();
    assert_eq!(old_json, new_json);
    assert!(new.subfeature_timing() && old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!(100),
        serde_json::json!(400),
    ] {
        let mut changed = original.clone();
        changed["transient_iteration_limit"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes.clone();
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    assert_eq!(
        process::calibration_transient_iteration_limit(&old),
        Some(100)
    );
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        Some(200)
    );

    // Preserve every waveform, numerical setting and limit except the explicitly
    // selected Newton iteration ceiling, including both control inventories.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    process::calibration_precision_tolerances(&new, level),
                    process::calibration_precision_tolerances(&old, level)
                );
                assert_eq!(
                    before
                        .text()
                        .replace(".option itl4=100\n", ".option itl4=200\n"),
                    after.text()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

#[test]
fn uniform_charge_iterations_1000_profile_changes_only_iteration_allowance() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let old_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-iterations-provisional.json",
    );
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-iterations-1000-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["transient_iteration_limit"],
        serde_json::json!(1000)
    );
    new_json["transient_iteration_limit"] = old_json["transient_iteration_limit"].clone();
    assert_eq!(old_json, new_json);
    assert!(new.subfeature_timing() && old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!(200),
        serde_json::json!(400),
    ] {
        let mut changed = original.clone();
        changed["transient_iteration_limit"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes.clone();
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    assert_eq!(
        process::calibration_transient_iteration_limit(&old),
        Some(200)
    );
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        Some(1000)
    );

    // Preserve every waveform, numerical setting and limit except the explicitly
    // selected Newton iteration ceiling, including both control inventories.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    process::calibration_precision_tolerances(&new, level),
                    process::calibration_precision_tolerances(&old, level)
                );
                assert_eq!(
                    before
                        .text()
                        .replace(".option itl4=200\n", ".option itl4=1000\n"),
                    after.text()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 6804);
}

const FINE_GRID_MANIFEST: &str =
    "fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json";
const FINE_GRID_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-provisional.json";
const UNIFORM_5E22_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-5e22-provisional.json";

pub(super) fn fine_grid_pair() -> (InputManifest, ReferenceProfile) {
    let inputs = load_inputs(
        &bytes(FINE_GRID_MANIFEST),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let profile = parse_profile(&bytes(FINE_GRID_PROFILE), &inputs).unwrap();
    (inputs, profile)
}

fn uniform_5e22_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = inputs();
    let profile = parse_profile(&bytes(UNIFORM_5E22_PROFILE), &inputs).unwrap();
    (inputs, profile)
}

#[test]
fn fine_grid_inputs_change_only_the_grid_and_its_aggregate_budgets() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (fine_inputs, fine) = fine_grid_pair();
    let (inputs, old) = uniform_5e22_pair();
    assert_eq!(
        fine_inputs.original_bytes_sha256().as_str(),
        process::CALIBRATION_FINE_GRID_R2_INPUT_SHA256
    );
    assert_eq!(
        fine.profile_sha256().as_str(),
        process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
    );

    // Manifest: only the grid selector and three calibration ceilings differ.
    let mut fine_json: serde_json::Value =
        serde_json::from_slice(&bytes(FINE_GRID_MANIFEST)).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/input-manifest-r2-calibration.json",
    ))
    .unwrap();
    assert_eq!(fine_json["calibration_grid"], "uniform_sixths_7x7");
    let calibration = &fine_json["phase_limits"]["calibration"];
    assert_eq!(calibration["maximum_child_invocations"], 37_044);
    assert_eq!(calibration["total_attempt_wall_timeout_s"], 37_044 * 30);
    assert_eq!(
        calibration["attempt_byte_cap"],
        768_u64 * 1024 * 1024 * 1024
    );
    fine_json
        .as_object_mut()
        .unwrap()
        .remove("calibration_grid");
    for field in [
        "maximum_child_invocations",
        "total_attempt_wall_timeout_s",
        "attempt_byte_cap",
    ] {
        fine_json["phase_limits"]["calibration"][field] =
            old_json["phase_limits"]["calibration"][field].clone();
    }
    assert_eq!(fine_json, old_json);

    // Profile: only its manifest binding differs from the attempt-37 profile.
    let mut fine_profile_json: serde_json::Value =
        serde_json::from_slice(&bytes(FINE_GRID_PROFILE)).unwrap();
    fine_profile_json["input_manifest_sha256"] =
        serde_json::json!(process::CALIBRATION_R2_INPUT_SHA256);
    let old_profile_json: serde_json::Value =
        serde_json::from_slice(&bytes(UNIFORM_5E22_PROFILE)).unwrap();
    assert_eq!(fine_profile_json, old_profile_json);
    assert!(fine.subfeature_timing() && fine.feature_crossing_timing());
    assert!(fine.unmatched_jump_alignment() && fine.discontinuous_current());
    for (before, after) in [
        (old.binary_native_raw(), fine.binary_native_raw()),
        (
            old.supplemental_raw_timing(),
            fine.supplemental_raw_timing(),
        ),
        (
            old.cluster_edge_estimation(),
            fine.cluster_edge_estimation(),
        ),
        (old.raw_excursion_timing(), fine.raw_excursion_timing()),
        (
            old.aggregate_current_steps(),
            fine.aggregate_current_steps(),
        ),
        (
            old.mixed_current_comparison(),
            fine.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), fine.retain_raw_excursions()),
        (old.input_corner_anchoring(), fine.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            fine.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            fine.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), fine.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&fine),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&fine),
        ),
    ] {
        assert_eq!(before, after);
    }
    for level in 0..3 {
        assert_eq!(
            process::calibration_precision_tolerances(&fine, level),
            process::calibration_precision_tolerances(&old, level)
        );
    }
    assert_eq!(
        process::calibration_transient_iteration_limit(&fine),
        Some(100)
    );
    assert_eq!(process::calibration_child_timeout_s(&fine), Some(120));
    assert_eq!(process::calibration_trapezoidal_damping(&fine), None);
    assert_eq!(process::calibration_maximum_integration_order(&fine), None);
    assert_eq!(
        old.event_numerical_budgets(),
        fine.event_numerical_budgets()
    );
    assert_eq!(
        old.control_numerical_budgets(),
        fine.control_numerical_budgets()
    );
    let old_limits = calibration_run_limits(&inputs, &old).unwrap();
    let fine_limits = calibration_run_limits(&fine_inputs, &fine).unwrap();
    assert_eq!(fine_limits.maximum_child_invocations(), 37_044);
    assert_eq!(
        fine_limits.total_attempt_wall_timeout().as_secs(),
        1_111_320
    );
    assert_eq!(fine_limits.attempt_byte_cap(), 824_633_720_832);
    for (before, after) in [
        (
            old_limits.per_child_wall_timeout(),
            fine_limits.per_child_wall_timeout(),
        ),
        (old_limits.term_grace(), fine_limits.term_grace()),
        (old_limits.post_kill_reap(), fine_limits.post_kill_reap()),
    ] {
        assert_eq!(before, after);
    }
    for (before, after) in [
        (
            old_limits.per_stream_byte_cap(),
            fine_limits.per_stream_byte_cap(),
        ),
        (old_limits.raw_byte_cap(), fine_limits.raw_byte_cap()),
        (old_limits.maximum_samples(), fine_limits.maximum_samples()),
        (
            old_limits.artifact_byte_cap(),
            fine_limits.artifact_byte_cap(),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(
        fine_inputs.phase_limits().readiness(),
        inputs.phase_limits().readiness()
    );
    assert_eq!(
        fine_inputs.phase_limits().acceptance(),
        inputs.phase_limits().acceptance()
    );
}

#[test]
fn fine_grid_pair_is_exact_and_admitted_only_with_its_own_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (fine_inputs, fine) = fine_grid_pair();
    let (inputs, old) = uniform_5e22_pair();
    // Cross-pairing is refused at parse time by the embedded manifest hash.
    assert!(parse_profile(&bytes(FINE_GRID_PROFILE), &inputs).is_err());
    assert!(parse_profile(&bytes(UNIFORM_5E22_PROFILE), &fine_inputs).is_err());
    let mut changed = bytes(FINE_GRID_PROFILE);
    changed.push(b' ');
    assert!(parse_profile(&changed, &fine_inputs).is_err());

    // The grid selector belongs only to the exact amended manifest bytes.
    let fine_bytes = bytes(FINE_GRID_MANIFEST);
    let mut spaced = fine_bytes.clone();
    spaced.push(b' ');
    assert!(parse_inputs(&spaced).is_err());
    let without_selector = String::from_utf8(fine_bytes.clone())
        .unwrap()
        .replace("  \"calibration_grid\": \"uniform_sixths_7x7\",\n", "");
    assert!(parse_inputs(without_selector.as_bytes()).is_err());
    let legacy_with_selector = String::from_utf8(bytes(
        "fixtures/cell-current/input-manifest-r2-calibration.json",
    ))
    .unwrap()
    .replacen(
        "  \"design_sha256\"",
        "  \"calibration_grid\": \"uniform_sixths_7x7\",\n  \"design_sha256\"",
        1,
    );
    assert!(parse_inputs(legacy_with_selector.as_bytes()).is_err());

    let (issue, review, _) = records(&fine_inputs, &fine);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &fine_inputs,
        &fine,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &fine_inputs,
        &fine,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &old, issue, &review, &ready())
            .is_err()
    );
}

#[test]
fn fine_grid_reserves_the_full_37044_call_inventory_within_its_cap() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let limits = inputs.phase_limits().calibration();
    let mut budget = AttemptBudget::try_new(limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    let initial = budget.reserved_artifact_bytes();
    assert_eq!(initial, (4_116 + 704 + 48) * 1024 * 1024 + 256);
    for _ in 0..37_044 {
        budget.reserve_readiness_invocation().unwrap();
        budget.admit_launch().unwrap();
        budget.reserve_native_diagnostic_streams(10, 0).unwrap();
        budget.reserve_artifact(100).unwrap();
        budget.release_readiness_staging_after_cleanup().unwrap();
    }
    // 37,044 x 21 MiB + 64 MiB staging + 4,116 MiB reports + 704 MiB model
    // + 48 MiB summary + 256 bytes, as documented in the amendment.
    assert_eq!(
        budget.reserved_artifact_bytes() + 64 * 1024 * 1024,
        820_884_013_312
    );
    assert!(budget.reserved_artifact_bytes() + 64 * 1024 * 1024 < limits.attempt_byte_cap());
    assert!(budget.admit_launch().is_err());
}

#[test]
fn fine_grid_decks_match_attempt_37_at_shared_coordinates_and_change_only_stimulus_or_load() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (fine_inputs, fine) = fine_grid_pair();
    let (inputs, old) = uniform_5e22_pair();
    let mut shared = 0;
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let fine_cases = events::cases(&fine_inputs, kind).unwrap();
        let old_cases = events::cases(&inputs, kind).unwrap();
        for (event_fine, event_old) in fine_cases.chunks_exact(49).zip(old_cases.chunks_exact(9)) {
            for level in 0..3 {
                let decks = event_fine
                    .iter()
                    .map(|case| render_checked_deck(&fine_inputs, &fine, case, level).unwrap())
                    .collect::<Vec<_>>();
                for (index, case) in event_fine.iter().enumerate() {
                    let (i, j) = (index / 7, index % 7);
                    if i % 3 == 0 && j % 3 == 0 {
                        let legacy = &event_old[(i / 3) * 3 + j / 3];
                        assert_eq!(
                            decks[index].bytes(),
                            render_checked_deck(&inputs, &old, legacy, level)
                                .unwrap()
                                .bytes()
                        );
                        shared += 1;
                        continue;
                    }
                    // Against the same slew at the lowest load only C_LOAD may
                    // differ; against the same load at the fastest slew only
                    // the input-source lines may differ.
                    for (other, allowed) in [(i * 7, "C_LOAD "), (j, "V_IN_")] {
                        let differing = decks[index]
                            .text()
                            .lines()
                            .zip(decks[other].text().lines())
                            .filter(|(a, b)| a != b)
                            .collect::<Vec<_>>();
                        assert_eq!(
                            decks[index].text().lines().count(),
                            decks[other].text().lines().count()
                        );
                        assert!(
                            differing.iter().all(|(a, _)| a.starts_with(allowed)),
                            "{:?} {level} {allowed}",
                            case.id()
                        );
                    }
                    changed += 1;
                }
            }
        }
    }
    assert_eq!(shared, 6_804);
    assert_eq!(changed, 30_240);
}

#[test]
fn fine_grid_iterations_1000_profile_changes_only_iteration_allowance() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes =
        bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-provisional.json");
    let new_bytes = bytes(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-iterations-1000-provisional.json",
    );
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let mut new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        new_json["transient_iteration_limit"],
        serde_json::json!(1000)
    );
    new_json["transient_iteration_limit"] = old_json["transient_iteration_limit"].clone();
    assert_eq!(old_json, new_json);
    assert!(new.subfeature_timing() && old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!(200),
        serde_json::json!(400),
    ] {
        let mut changed = original.clone();
        changed["transient_iteration_limit"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes.clone();
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    assert_eq!(
        process::calibration_transient_iteration_limit(&old),
        Some(100)
    );
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        Some(1000)
    );

    // Preserve every waveform, numerical setting and limit except the explicitly
    // selected Newton iteration ceiling, including both control inventories.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    process::calibration_precision_tolerances(&new, level),
                    process::calibration_precision_tolerances(&old, level)
                );
                assert_eq!(
                    before
                        .text()
                        .replace(".option itl4=100\n", ".option itl4=1000\n"),
                    after.text()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 37_044);
}

#[test]
fn fine_grid_guard10fs_profile_matches_the_pilot_only() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_fine_grid_guard_profile("iterations-1000", "guard10fs", 5e-15, 1e-14);
}

#[test]
fn fine_grid_guard20fs_profile_matches_the_screen_only() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_fine_grid_guard_profile("guard10fs", "guard20fs", 1e-14, 2e-14);
}

fn check_fine_grid_guard_profile(
    old_name: &str,
    new_name: &str,
    old_guard_s: f64,
    new_guard_s: f64,
) {
    let (inputs, _) = fine_grid_pair();
    let fixture = |name: &str| {
        bytes(&format!(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-{name}-provisional.json"
    ))
    };
    let old_bytes = fixture(old_name);
    let new_bytes = fixture(new_name);
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut old_json: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    let new_json: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    old_json["breakpoint_guard_s"] = serde_json::json!(new_guard_s);
    assert_eq!(old_json, new_json);
    assert!(new.subfeature_timing() && old.subfeature_timing());
    assert!(new.feature_crossing_timing() && old.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && old.unmatched_jump_alignment());
    for (before, after) in [
        (old.binary_native_raw(), new.binary_native_raw()),
        (old.supplemental_raw_timing(), new.supplemental_raw_timing()),
        (old.cluster_edge_estimation(), new.cluster_edge_estimation()),
        (old.raw_excursion_timing(), new.raw_excursion_timing()),
        (old.aggregate_current_steps(), new.aggregate_current_steps()),
        (
            old.mixed_current_comparison(),
            new.mixed_current_comparison(),
        ),
        (old.retain_raw_excursions(), new.retain_raw_excursions()),
        (old.input_corner_anchoring(), new.input_corner_anchoring()),
        (
            old.raw_current_comparison_first(),
            new.raw_current_comparison_first(),
        ),
        (
            old.discontinuous_local_slopes(),
            new.discontinuous_local_slopes(),
        ),
        (old.discontinuous_current(), new.discontinuous_current()),
        (
            process::parallel_calibration(&old),
            process::parallel_calibration(&new),
        ),
        (
            process::calibration_r2_profile(&old),
            process::calibration_r2_profile(&new),
        ),
    ] {
        assert_eq!(before, after);
    }
    assert_eq!(process::calibration_trapezoidal_damping(&new), None);
    assert_eq!(process::calibration_maximum_integration_order(&new), None);
    assert_eq!(process::calibration_child_timeout_s(&new), Some(120));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(old.event_numerical_budgets(), new.event_numerical_budgets());
    assert_eq!(
        old.control_numerical_budgets(),
        new.control_numerical_budgets()
    );

    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());

    let original: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for value in [
        serde_json::json!(null),
        serde_json::json!(5e-15),
        serde_json::json!(new_guard_s * 2.0),
    ] {
        let mut changed = original.clone();
        changed["breakpoint_guard_s"] = value;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut changed = new_bytes.clone();
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());

    assert_eq!(
        process::calibration_transient_iteration_limit(&old),
        Some(1000)
    );
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        Some(1000)
    );

    assert_eq!(process::calibration_breakpoint_guard_s(&old), old_guard_s);
    assert_eq!(process::calibration_breakpoint_guard_s(&new), new_guard_s);
    // Every production deck must match the exact tested candidate renderer.
    // Also compare against the unchanged old deck outside the source knots.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let pilot = {
                    let _reset =
                        crate::cell_current::deck::replay_guard_override::enable(new_guard_s);
                    render_checked_deck(&inputs, &old, &case, level).unwrap()
                };
                assert_eq!(after.bytes(), pilot.bytes());
                let strip_sources = |text: &str| {
                    text.lines()
                        .filter(|line| !line.starts_with("V_IN_"))
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                };
                assert_eq!(strip_sources(before.text()), strip_sources(after.text()));
                assert_eq!(
                    process::calibration_precision_tolerances(&old, level),
                    process::calibration_precision_tolerances(&new, level)
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 37_044);
}

#[test]
fn recovery_profile_matches_exact_pilot_settings_and_preserves_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    for (name, charge) in [("recovery", 2.5e-22), ("recovery-charge4", 4e-22)] {
        check_recovery_profile_settings(name, charge);
    }
}

fn check_recovery_profile_settings(name: &str, charge: f64) {
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-guard20fs-provisional.json");
    let new_bytes = bytes(&format!(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-{name}-provisional.json"
    ));
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["charge_tolerances_c"] = serde_json::json!([charge, charge, charge]);
    expected["transient_iteration_limit"] = serde_json::json!(1_000_000);
    expected["breakpoint_guard_s"] = serde_json::json!(4e-14);
    expected["finite_corner_retention"] = serde_json::json!("single_corner_overlap_keep_raw");
    for level in expected["levels"].as_array_mut().unwrap() {
        level["relative_tolerance"] = serde_json::json!(1e-6);
    }
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    assert!(new.subfeature_timing() && new.feature_crossing_timing());
    assert!(new.unmatched_jump_alignment() && process::parallel_calibration(&new));
    assert_eq!(
        process::calibration_transient_iteration_limit(&new),
        Some(1_000_000)
    );
    assert_eq!(process::calibration_breakpoint_guard_s(&new), 4e-14);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    for key in [
        "finite_corner_retention",
        "charge_tolerances_c",
        "transient_iteration_limit",
        "breakpoint_guard_s",
    ] {
        let mut changed = expected.clone();
        changed[key] = serde_json::Value::Null;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    // Canonical production decks must exactly match the diagnostic renderer:
    // all roles/levels, all event centers, grid edges and the three hard cases.
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let key = (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            );
            if ![(0, 0), (3, 3), (6, 6)].contains(&(key.1, key.2))
                && ![(27, 2, 5), (34, 1, 3), (47, 3, 0)].contains(&key)
            {
                continue;
            }
            for level in 0..3 {
                let expected = {
                    let _relative = process::replay_relative_override::enable();
                    let _iterations = process::replay_iteration_override::enable_limit(1_000_000);
                    let _guard = crate::cell_current::deck::replay_guard_override::enable(4e-14);
                    let deck = render_checked_deck(&inputs, &old, &case, level).unwrap();
                    let text = std::str::from_utf8(deck.bytes()).unwrap();
                    let old_token = format!("chgtol={:.17e}", 5e-22);
                    assert_eq!(text.matches(&old_token).count(), 1);
                    text.replace(&old_token, &format!("chgtol={:.17e}", charge))
                };
                let actual = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(expected.as_bytes(), actual.bytes());
                count += 1;
            }
        }
    }
    assert_eq!(count, 2295);
}

#[test]
fn cell_policy_profile_matches_fixed_diagnostic_decks_and_preserves_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-recovery-charge4-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-cell-policy-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["breakpoint_guard_s"] = serde_json::json!(8e-14);
    expected["cell_numerical_policy"] = serde_json::json!("nand_klu_edf_charge2_v1");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            if case.id().slew_index() != 3 || case.id().load_index() != 3 {
                continue;
            }
            let cell = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let expected = {
                    let _guard = crate::cell_current::deck::replay_guard_override::enable(8e-14);
                    let _solver = (cell == crate::cell_current::Cell::Nand2_1)
                        .then(crate::cell_current::deck::replay_klu_override::enable);
                    let deck = render_checked_deck(&inputs, &old, &case, level).unwrap();
                    if cell == crate::cell_current::Cell::Edfxtp1 {
                        deck.text().replace(
                            &format!("chgtol={:.17e}", 4e-22),
                            &format!("chgtol={:.17e}", 2e-22),
                        )
                    } else {
                        deck.text().to_owned()
                    }
                };
                let actual = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(expected.as_bytes(), actual.bytes());
                count += 1;
            }
        }
    }
    assert_eq!(count, 756);
    for field in [
        "cell_numerical_policy",
        "breakpoint_guard_s",
        "charge_tolerances_c",
    ] {
        let mut changed = expected.clone();
        changed[field] = serde_json::Value::Null;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

#[test]
fn nand_charge_profile_changes_only_cell_charge_and_preserves_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_nand_charge_profile(
        "reference-profile-r2-calibration-fine-grid-nand-charge4e18-provisional.json",
        "nand_klu_charge4e18_edf_charge2_v2",
        4e-18,
    );
}

#[test]
fn nand_charge4e20_profile_changes_only_cell_charge_and_preserves_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_nand_charge_profile(
        "reference-profile-r2-calibration-fine-grid-nand-charge4e20-provisional.json",
        "nand_klu_charge4e20_edf_charge2_v3",
        4e-20,
    );
}

fn check_nand_charge_profile(filename: &str, policy: &str, charge_c: f64) {
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-cell-policy-provisional.json");
    let new_bytes = bytes(&format!("fixtures/cell-current/{filename}"));
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] = serde_json::json!(policy);
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let key = (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            );
            if (key.1 != 3 || key.2 != 3)
                && ![
                    (2, 1, 3),
                    (5, 1, 1),
                    (5, 1, 3),
                    (5, 2, 2),
                    (5, 4, 6),
                    (2, 1, 5),
                    (2, 3, 6),
                    (2, 3, 5),
                    (2, 0, 2),
                    (7, 0, 0),
                ]
                .contains(&key)
            {
                continue;
            }
            let cell = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let original = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let expected = if cell == crate::cell_current::Cell::Nand2_1 {
                    let before = format!("chgtol={:.17e} ", 4e-22);
                    assert_eq!(original.text().matches(&before).count(), 1);
                    original
                        .text()
                        .replace(&before, &format!("chgtol={charge_c:.17e} "))
                } else {
                    original.text().to_owned()
                };
                let actual = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(expected.as_bytes(), actual.bytes());
                assert_eq!(
                    crate::cell_current::process::calibration_precision_for_cell(
                        &new,
                        level,
                        Some(cell)
                    )
                    .unwrap()
                    .0,
                    match cell {
                        crate::cell_current::Cell::Nand2_1 => charge_c,
                        crate::cell_current::Cell::Edfxtp1 => 2e-22,
                        _ => 4e-22,
                    }
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 846);
    for field in [
        "cell_numerical_policy",
        "breakpoint_guard_s",
        "charge_tolerances_c",
    ] {
        let mut changed = expected.clone();
        changed[field] = serde_json::Value::Null;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

const NAND_CHARGE4E20_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-charge4e20-provisional.json";
const FAST_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-fast-provisional.json";

const MUX_TIMING_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-mux-timing-provisional.json";
const MUX_TIMING_FAST_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-mux-timing-fast-provisional.json";

#[test]
fn fast_profile_changes_only_execution_and_preserves_all_37044_decks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_fast_profile(NAND_CHARGE4E20_PROFILE, FAST_PROFILE, 13_020);
}

#[test]
fn mux_timing_fast_profile_changes_only_execution_and_preserves_all_37044_decks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_fast_profile(MUX_TIMING_PROFILE, MUX_TIMING_FAST_PROFILE, 13_020);
    let (inputs, _) = fine_grid_pair();
    let fast = parse_profile(&bytes(MUX_TIMING_FAST_PROFILE), &inputs).unwrap();
    assert!(fast.isolated_crossing_timing());
    assert!(!parse_profile(&bytes(FAST_PROFILE), &inputs)
        .unwrap()
        .isolated_crossing_timing());
}

fn check_fast_profile(old_path: &str, new_path: &str, distinct_decks: usize) {
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes(old_path);
    let new_bytes = bytes(new_path);
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["calibration_execution"] = serde_json::json!({
        "workers": 4,
        "numerical_failures": "collect_all_conditions",
        "identical_deck_reuse": "within_attempt",
    });
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(process::parallel_calibration(&new) && process::pooled_calibration(&new));
    assert!(process::parallel_calibration(&old) && !process::pooled_calibration(&old));
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    let mut decks = std::collections::BTreeSet::new();
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(before.bytes(), after.bytes());
                decks.insert(after.into_invocation().deck_sha256().as_str().to_owned());
                count += 1;
            }
        }
    }
    assert_eq!(count, 37_044);
    // Only these distinct decks launch ngspice in a pooled attempt.
    assert_eq!(decks.len(), distinct_decks);
    for execution in [
        serde_json::json!({"workers": 2, "numerical_failures": "collect_all_conditions", "identical_deck_reuse": "within_attempt"}),
        serde_json::json!({"workers": 4, "numerical_failures": "collect_all_conditions"}),
        serde_json::json!({"workers": 4, "numerical_failures": "collect_all_conditions", "identical_deck_reuse": "across_attempts"}),
        serde_json::json!({"workers": 4, "numerical_failures": "stop", "identical_deck_reuse": "within_attempt"}),
    ] {
        let mut changed = expected.clone();
        changed["calibration_execution"] = execution;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut old_with_reuse: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    old_with_reuse["calibration_execution"]["identical_deck_reuse"] =
        serde_json::json!("within_attempt");
    assert!(parse_profile(&serde_json::to_vec(&old_with_reuse).unwrap(), &inputs).is_err());
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

#[test]
fn pooled_budget_bounds_window_and_reused_calls_cannot_launch_or_release_staging() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    // The window may be raised only after storage is enabled.
    assert!(budget.enable_pooled_calibration_window(4).is_err());
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    let base = budget.reserved_artifact_bytes();
    let mut pair = Vec::new();
    for _ in 0..2 {
        pair.push(budget.fork_calibration_call().unwrap());
    }
    assert!(budget.fork_calibration_reuse().is_err(), "pair bound");
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    assert!(budget.enable_pooled_calibration_window(1).is_err());
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(3).unwrap();
    let native = budget.fork_calibration_call().unwrap();
    let native_credit = budget.reserved_artifact_bytes() - base;
    let mut reuse = budget.fork_calibration_reuse().unwrap();
    let reuse_credit = budget.reserved_artifact_bytes() - base - native_credit;
    assert_eq!(reuse_credit, 2 * 1024 * 1024 + 1024 * 1024);
    assert!(reuse_credit < native_credit / 20);
    let third = budget.fork_calibration_reuse().unwrap();
    assert!(budget.fork_calibration_reuse().is_err(), "window bound");
    assert!(reuse.is_reuse_call() && !native.is_reuse_call());
    reuse.reserve_native_diagnostic_streams(10, 10).unwrap();
    reuse.reserve_artifact(100).unwrap();
    let mut no_launch = budget_after_fork(&mut budget);
    assert!(no_launch.admit_launch().is_err());
    assert!(no_launch.is_poisoned());
    let mut no_release = budget_after_fork(&mut budget);
    assert!(no_release
        .release_readiness_staging_after_cleanup()
        .is_err());
    budget.join_calibration_call(reuse).unwrap();
    budget.join_calibration_call(third).unwrap();
    budget.join_calibration_call(native).unwrap();
    assert_eq!(budget.launch_count(), 0);
    assert_eq!(
        budget.reserved_artifact_bytes(),
        base + native_credit + 2 * reuse_credit
    );
}

fn budget_after_fork(budget: &mut AttemptBudget) -> AttemptBudget {
    let mut fresh = AttemptBudget::try_new(&budget_limits()).unwrap();
    fresh
        .enable_calibration_storage(inputs().0.calibration_grid())
        .unwrap();
    fresh.enable_pooled_calibration_window(2).unwrap();
    let _ = budget;
    fresh.fork_calibration_reuse().unwrap()
}

fn budget_limits() -> crate::cell_current::types::RunLimits {
    inputs().0.phase_limits().calibration().clone()
}

const SETTLING_STDOUT: &str = "docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-5/invocations/readiness/event-03-calibration_final_control-slew-1-load-1/level-0.stdout.txt";
const SETTLING_RAW: &str = "fixtures/cell-current/ngspice-47-r2-settling-trace.raw.txt";

#[derive(Clone, Copy, PartialEq)]
enum PooledFault {
    None,
    Process,
    Numerical,
}

/// Replays the saved event-3 final-control raw as a native child. Reuse goes
/// through the production `reuse_reference` against the written raw file.
struct PooledFake {
    ordinal: usize,
    runs: PathBuf,
    fault: PooledFault,
    cancel: Arc<AtomicBool>,
    launched: Arc<std::sync::Mutex<Vec<usize>>>,
    reusable: Option<R2ReusableNativeOutput>,
    numerical: Option<serde_json::Value>,
}
impl NativeCalibrationDriver for PooledFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        Some(self.cancel.clone())
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        self.numerical.take()
    }
    fn take_reusable(&mut self) -> Option<R2ReusableNativeOutput> {
        self.reusable.take()
    }
    fn fork_call(&mut self, ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        Ok(Box::new(Self {
            ordinal,
            runs: self.runs.clone(),
            fault: self.fault,
            cancel: self.cancel.clone(),
            launched: self.launched.clone(),
            reusable: None,
            numerical: None,
        }))
    }
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        budget.admit_launch()?;
        budget.record_child_spawn();
        self.launched.lock().unwrap().push(self.ordinal);
        match self.fault {
            PooledFault::Process => return Err(Error::Process("synthetic hard failure".into())),
            PooledFault::Numerical => {
                budget.reserve_native_diagnostic_streams(0, 0)?;
                budget.reserve_artifact(20)?;
                budget.release_readiness_staging_after_cleanup()?;
                self.numerical = Some(serde_json::json!({"synthetic_ordinal": self.ordinal}));
                return Err(Error::Trace("synthetic unsettled waveform".into()));
            }
            PooledFault::None => {}
        }
        let stdout = if profile
            .full51_precision_arm()
            .is_some_and(crate::cell_current::full51_precision::Arm::is_clock_grid)
        {
            // Synthetic diagnostics for this fake's clock-control outputs.
            synthetic_settings_stdout(inputs, profile, key, case)?
        } else {
            bytes(SETTLING_STDOUT)
        };
        let streams = retain_r2_diagnostic_streams(attempt, key, &stdout, b"", budget)?;
        let direct = validate_retained_r2_diagnostics(
            inputs, profile, key, &stdout, b"", &streams, attempt, budget,
        )?;
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            inputs,
            profile,
            key.level(),
            direct.clone(),
        )?;
        let rendered = render_checked_deck(inputs, profile, case, key.level() as usize)?;
        let context = RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            inputs,
            profile,
            effective.clone(),
        )?;
        let raw = if profile
            .full51_precision_arm()
            .is_some_and(crate::cell_current::full51_precision::Arm::is_clock_grid)
        {
            synthetic_pooled_clock_control_raw(&context, profile)?
        } else {
            bytes(SETTLING_RAW)
        };
        let trace = parse_retained_r2_trace(&raw, case, profile, &context, key, attempt, budget)?;
        let run_dir = self.runs.join(format!("call-{:04}", self.ordinal));
        fs::create_dir(&run_dir).unwrap();
        fs::write(run_dir.join("trace.raw"), &raw).unwrap();
        self.reusable = Some(R2ReusableNativeOutput {
            native_process_wall_elapsed_ns: None,
            source_key: key.clone(),
            source_call_ordinal: self.ordinal,
            run_dir,
            deck_sha256: context.deck_sha256().clone(),
            raw_sha256: trace.provenance().raw_sha256().clone(),
            staged_tree_index: StagedNativeSourceIndex::from_r2_manifest(inputs)?,
            stdout: stdout.into(),
            stderr: Vec::new().into(),
        });
        let proof = R2NativeInvocationProof::from_checked_components(
            key.clone(),
            StagedNativeSourceIndex::from_r2_manifest(inputs)?,
            context.deck_sha256().clone(),
            trace.provenance().raw_sha256().clone(),
            trace
                .provenance()
                .parsed_raw_component_sha256()
                .unwrap()
                .clone(),
            direct,
            effective,
            trace
                .provenance()
                .native_maximum_step_observation()
                .unwrap()
                .clone(),
            None,
        )?;
        Ok((proof, trace))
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
        let mut real = CheckedR2NativeReadinessDriver::new(self.runs.clone());
        real.collect_numerical = true;
        real.reuse_reference(inputs, profile, key, case, source, budget, attempt)
    }
}

/// Saved diagnostic output rewritten to report this invocation's exact
/// precision, iteration, method and order settings. No simulator runs.
fn synthetic_settings_stdout(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    key: &InvocationKey,
    case: &Case,
) -> Result<Vec<u8>> {
    let cell = inputs
        .events()
        .iter()
        .find(|e| e.id() == case.id().event())
        .unwrap()
        .cell();
    let (charge, voltage, truncation) = process::calibration_precision_for_case(
        profile,
        key.level() as usize,
        Some(cell),
        Some(case.id().kind()),
        Some(case.id()),
    )?
    .unwrap();
    Ok(String::from_utf8(bytes(SETTLING_STDOUT))
        .unwrap()
        .replace(
            "chgtol      (charge)  = 1e-14",
            &format!("chgtol      (charge)  = {charge:e}"),
        )
        .replace(
            "vntol       (voltage) = 1e-06",
            &format!("vntol       (voltage) = {voltage:e}"),
        )
        .replace(
            "reltol      (current) = 1e-05",
            "reltol      (current) = 7.5e-07",
        )
        .replace(
            "itl4 (transient iterations) = 10",
            &format!(
                "itl4 (transient iterations) = {}",
                process::calibration_iteration_limit_for_invocation(
                    profile,
                    key.level() as usize,
                    Some(cell),
                    Some(case.id().kind())
                )?
                .unwrap()
            ),
        )
        .replace("trtol = 7.000000", &format!("trtol = {truncation:e}"))
        .replace(
            "Integration Method = GEAR",
            &format!(
                "Integration Method = {}",
                match process::calibration_method_for_invocation(
                    profile,
                    key.level() as usize,
                    Some(cell),
                    Some(case.id().kind())
                )? {
                    crate::cell_current::IntegrationMethod::Gear => "GEAR",
                    crate::cell_current::IntegrationMethod::Trapezoidal => "TRAPEZOIDAL",
                }
            ),
        )
        .replace(
            "MaxOrder = 2",
            &format!(
                "MaxOrder = {}",
                process::calibration_order_for_invocation(
                    profile,
                    Some(cell),
                    Some(case.id().kind())
                )?
                .unwrap_or(2)
            ),
        )
        .into_bytes())
}

/// Constant synthetic output, with every emitted input corner and native gap
/// checked by the production binary trace reader. No simulator or live archive.
fn synthetic_pooled_clock_control_raw(
    context: &RunContext,
    profile: &ReferenceProfile,
) -> Result<Vec<u8>> {
    let grid = profile.event_grid(context.case_id().event())?;
    let end = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
    let step = context.effective_settings().maximum_timestep_s() * 0.8;
    let count = (end / step).ceil() as usize;
    let mut times: Vec<f64> = (0..=count).map(|i| end * i as f64 / count as f64).collect();
    for input in context.emitted_inputs().inputs() {
        times.extend(
            input
                .curve_v()
                .points()
                .iter()
                .map(|p| p.t_s())
                .filter(|t| *t >= 0.0 && *t <= end),
        );
    }
    times.sort_by(f64::total_cmp);
    // Near-coincident uniform points and exact corners must remain distinct
    // after subtracting the native origin in the strict trace parser.
    times.dedup_by(|a, b| (*a - *b).abs() < step * 1e-6);
    let inputs = context.emitted_inputs().inputs();
    let mut raw = format!("Title: synthetic pooled control\nDate: synthetic\nCommand: {}\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: {}\nNo. Points: {}\nVariables:\n\t0\ttime\ttime\n\t1\ti(v_vpwr)\tcurrent\n\t2\tv(out)\tvoltage\n", profile.ngspice_command_header(), inputs.len() + 3, times.len());
    for (index, input) in inputs.iter().enumerate() {
        raw.push_str(&format!(
            "\t{}\tv({})\tvoltage\n",
            index + 3,
            input.pin().as_str().to_ascii_lowercase()
        ));
    }
    raw.push_str("Binary:\n");
    let mut raw = raw.into_bytes();
    for t in times {
        for value in [t, -1e-9, 1.8] {
            raw.extend_from_slice(&value.to_le_bytes());
        }
        for input in inputs {
            raw.extend_from_slice(&input.curve_v().value_at(t)?.to_le_bytes());
        }
    }
    Ok(raw)
}

/// Event-3 final controls at load 1 share one deck at every slew.
fn shared_final_controls(inputs: &InputManifest) -> Vec<Case> {
    let mut cases: Vec<_> = events::cases(inputs, CaseKind::CalibrationFinalControl)
        .unwrap()
        .into_iter()
        .filter(|c| c.id().event().get() == 3 && c.id().load_index() == 1)
        .collect();
    cases.sort_by_key(|c| (c.id().slew_index() + 2) % 3);
    assert_eq!(cases.len(), 3);
    cases
}

struct PooledRun {
    responses: Vec<CalibrationResponse>,
    budget: AttemptBudget,
    launched: Vec<usize>,
    root: Root,
    cancelled: bool,
}

fn run_pooled(fault: PooledFault, cases: &[Case], ordinals: &[usize]) -> PooledRun {
    let (inputs, profile) = inputs();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission =
        NativeAttemptAdmission::try_new_calibration(&inputs, &profile, issue, &review, &ready())
            .unwrap();
    let root = Root::new();
    let attempt = evidence::new_attempt_creating_root(&root.0, "pooled-test").unwrap();
    let runs = root.0.join("runs");
    fs::create_dir(&runs).unwrap();
    let mut driver = PooledFake {
        ordinal: 0,
        runs,
        fault,
        cancel: Arc::new(AtomicBool::new(false)),
        launched: Arc::new(std::sync::Mutex::new(Vec::new())),
        reusable: None,
        numerical: None,
    };
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    let requests: Vec<_> = cases
        .iter()
        .zip(ordinals)
        .map(|(case, &ordinal)| CalibrationRequest {
            ordinal,
            case,
            level: 0,
        })
        .collect();
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let responses = coordinator.pooled_references(&requests, &mut budget);
    // A later window reuses the published source without a new child.
    if fault == PooledFault::None {
        assert_eq!(coordinator.reuse_sources.len(), 1);
    }
    drop(coordinator);
    let launched = driver.launched.lock().unwrap().clone();
    PooledRun {
        responses,
        budget,
        launched,
        root,
        cancelled: driver.cancel.load(Ordering::SeqCst),
    }
}

#[test]
fn pooled_reuse_answers_identical_decks_once_with_full_per_request_checks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let cases = shared_final_controls(&inputs);
    let run = run_pooled(PooledFault::None, &cases, &[10, 11, 12]);
    assert_eq!(run.launched, vec![10]);
    assert_eq!(run.budget.launch_count(), 1);
    assert_eq!(run.budget.spawned_child_count(), 1);
    assert!(!run.budget.is_poisoned());
    assert_eq!(
        run.responses
            .iter()
            .map(|r| (r.result.is_ok(), r.reused_from))
            .collect::<Vec<_>>(),
        vec![(true, None), (true, Some(10)), (true, Some(10))]
    );
    let raw = run.responses[0]
        .result
        .as_ref()
        .unwrap()
        .provenance()
        .raw_sha256();
    for (response, case) in run.responses.iter().zip(&cases) {
        let trace = response.result.as_ref().unwrap();
        assert_eq!(trace.case_id(), case.id());
        assert_eq!(trace.provenance().raw_sha256(), raw);
    }
    for (index, case) in cases.iter().enumerate() {
        let path = run.root.0.join(format!(
            "pooled-test/invocations/calibration/event-03-calibration_final_control-slew-{}-load-1/level-0.json",
            case.id().slew_index()
        ));
        let proof: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(proof["per_call_code_identity"].is_object());
        if index == 0 {
            assert!(proof.get("reused_native_call").is_none());
        } else {
            assert_eq!(proof["reused_native_call"]["source_call_ordinal"], 10);
            assert_eq!(
                proof["reused_native_call"]["source_invocation_key"]["slew_index"],
                cases[0].id().slew_index()
            );
            // The source's streams are retained again under this request's key.
            assert!(path.with_extension("stdout.txt").is_file());
        }
    }
}

#[test]
fn clock_quarter_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_quarter_grid_pair());
}

#[test]
fn clock_charge_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_charge_grid_pair());
}

#[test]
fn clock_first_order_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_first_order_grid_pair());
}

#[test]
fn clock_euler_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_euler_grid_pair());
}

#[test]
fn clock_bypass_iteration_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_bypass_iteration_grid_pair());
}

#[test]
fn clock_no_bypass_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_no_bypass_grid_pair());
}

#[test]
fn clock_iteration_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_iteration_grid_pair());
}

fn check_clock_grid_fresh_controls((inputs, profile): (InputManifest, ReferenceProfile)) {
    let cases: Vec<_> = events::cases(&inputs, CaseKind::CalibrationFinalControl)
        .unwrap()
        .into_iter()
        .filter(|c| {
            c.id().event().get() == 34 && c.id().load_index() == 0 && c.id().slew_index() < 3
        })
        .collect();
    assert_eq!(cases.len(), 3);
    let decks: Vec<_> = cases
        .iter()
        .map(|c| {
            render_checked_deck(&inputs, &profile, c, 0)
                .unwrap()
                .into_invocation()
                .deck_sha256()
                .clone()
        })
        .collect();
    assert!(decks.iter().all(|d| d == &decks[0]));
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission = NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let root = Root::new();
    let attempt = evidence::new_attempt_creating_root(&root.0, "fresh-controls").unwrap();
    let runs = root.0.join("runs");
    fs::create_dir(&runs).unwrap();
    let mut driver = PooledFake {
        ordinal: 0,
        runs,
        fault: PooledFault::None,
        cancel: Arc::new(AtomicBool::new(false)),
        launched: Arc::new(std::sync::Mutex::new(Vec::new())),
        reusable: None,
        numerical: None,
    };
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_clock_quarter_grid_storage().unwrap();
    budget.enable_pooled_calibration_window(36).unwrap();
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let first: Vec<_> = cases[..2]
        .iter()
        .enumerate()
        .map(|(ordinal, case)| CalibrationRequest {
            ordinal,
            case,
            level: 0,
        })
        .collect();
    let responses = coordinator.pooled_references(&first, &mut budget);
    assert_eq!(responses.len(), 2);
    for r in &responses {
        assert!(r.result.is_ok(), "{:?}", r.result);
        assert!(r.reused_from.is_none());
    }
    assert_eq!(
        coordinator.reuse_sources.len(),
        1,
        "successful outputs must actually populate the reuse cache"
    );
    let later = coordinator.pooled_references(
        &[CalibrationRequest {
            ordinal: 2,
            case: &cases[2],
            level: 0,
        }],
        &mut budget,
    );
    assert_eq!(later.len(), 1);
    assert!(later[0].result.is_ok(), "{:?}", later[0].result);
    assert!(later[0].reused_from.is_none());
    drop(coordinator);
    let mut launched = driver.launched.lock().unwrap().clone();
    launched.sort();
    assert_eq!(launched, [0, 1, 2]);
    assert_eq!(budget.launch_count(), 3);
    assert_eq!(budget.spawned_child_count(), 3);
    for case in &cases {
        let key = InvocationKey::try_new(
            InvocationPhase::Calibration,
            case.id().event(),
            case.id().slew_index(),
            case.id().load_index(),
            case.id().kind(),
            0,
        )
        .unwrap();
        let proof: serde_json::Value = serde_json::from_slice(
            &fs::read(
                root.0
                    .join("fresh-controls")
                    .join(r2_invocation_artifact_path(&key).unwrap()),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(proof.get("reused_native_call").is_none());
    }
}

#[test]
fn pooled_reuse_reruns_native_after_numerical_failure_and_stops_after_hard_failure() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = inputs();
    let cases = shared_final_controls(&inputs);
    let numerical = run_pooled(PooledFault::Numerical, &cases, &[0, 1, 2]);
    let mut launched = numerical.launched.clone();
    launched.sort();
    assert_eq!(launched, vec![0, 1, 2]);
    assert_eq!(numerical.budget.launch_count(), 3);
    assert!(!numerical.budget.is_poisoned());
    assert!(numerical
        .responses
        .iter()
        .all(|r| r.numerical_evidence.is_some() && r.reused_from.is_none()));

    let hard = run_pooled(PooledFault::Process, &cases, &[0, 1, 2]);
    assert_eq!(hard.launched, vec![0]);
    assert!(hard.cancelled && hard.budget.is_poisoned());
    assert_eq!(hard.responses.len(), 3);
    assert!(hard.responses[0].initiated_cancellation);
    assert!(hard.responses[1..].iter().all(|r| r
        .result
        .as_ref()
        .is_err_and(|e| e.to_string().contains("not dispatched"))));
}

#[test]
fn reuse_reference_rechecks_deck_raw_identity_and_reservation() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let cases = shared_final_controls(&inputs);
    let root = Root::new();
    let attempt = evidence::new_attempt_creating_root(&root.0, "reuse-test").unwrap();
    let run_dir = root.0.join("call-0000");
    fs::create_dir(&run_dir).unwrap();
    let raw = bytes(SETTLING_RAW);
    fs::write(run_dir.join("trace.raw"), &raw).unwrap();
    let deck = render_checked_deck(&inputs, &profile, &cases[0], 0)
        .unwrap()
        .into_invocation()
        .deck_sha256()
        .clone();
    let key = |case: &Case| {
        InvocationKey::try_new(
            InvocationPhase::Calibration,
            case.id().event(),
            case.id().slew_index(),
            case.id().load_index(),
            case.id().kind(),
            0,
        )
        .unwrap()
    };
    let source = R2ReusableNativeOutput {
        native_process_wall_elapsed_ns: Some(23_000_000),
        source_key: key(&cases[0]),
        source_call_ordinal: 0,
        run_dir: run_dir.clone(),
        deck_sha256: deck,
        raw_sha256: Sha256::try_new(
            format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&raw)),
            "raw",
        )
        .unwrap(),
        staged_tree_index: StagedNativeSourceIndex::from_r2_manifest(&inputs).unwrap(),
        stdout: bytes(SETTLING_STDOUT).into(),
        stderr: Vec::new().into(),
    };
    let mut driver = CheckedR2NativeReadinessDriver::new(root.0.clone());
    driver.collect_numerical = true;
    let mut parent = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    parent
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    parent.enable_pooled_calibration_window(8).unwrap();

    // A native reservation cannot be answered by reuse.
    let mut native = parent.fork_calibration_call().unwrap();
    assert!(driver
        .reuse_reference(
            &inputs,
            &profile,
            &key(&cases[1]),
            &cases[1],
            &source,
            &mut native,
            &attempt
        )
        .is_err());
    // A different deck is refused before any stream is copied.
    let other = events::cases(&inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let mut budget = parent.fork_calibration_reuse().unwrap();
    let error = driver
        .reuse_reference(
            &inputs,
            &profile,
            &key(&other),
            &other,
            &source,
            &mut budget,
            &attempt,
        )
        .unwrap_err();
    assert!(error.to_string().contains("exact deck"));
    // The accepted case parses the verified raw for its own identity.
    let mut budget = parent.fork_calibration_reuse().unwrap();
    let (proof, trace) = driver
        .reuse_reference(
            &inputs,
            &profile,
            &key(&cases[1]),
            &cases[1],
            &source,
            &mut budget,
            &attempt,
        )
        .unwrap();
    assert_eq!(trace.case_id(), cases[1].id());
    assert_eq!(budget.launch_count(), 0);
    assert_eq!(proof.native_process_wall_elapsed_ns, Some(23_000_000));
    assert_eq!(
        serde_json::to_value(&proof).unwrap()["native_process_wall_elapsed_ns"],
        23_000_000
    );
    assert_eq!(proof.reused_native_call.unwrap().source_call_ordinal, 0);
    // A changed raw file is refused.
    let mut changed = raw.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    fs::write(run_dir.join("trace.raw"), &changed).unwrap();
    let mut budget = parent.fork_calibration_reuse().unwrap();
    let error = driver
        .reuse_reference(
            &inputs,
            &profile,
            &key(&cases[2]),
            &cases[2],
            &source,
            &mut budget,
            &attempt,
        )
        .unwrap_err();
    assert!(error.to_string().contains("changed"), "{error}");
    // A symlinked run directory is refused.
    fs::write(run_dir.join("trace.raw"), &raw).unwrap();
    let link = root.0.join("call-link");
    std::os::unix::fs::symlink(&run_dir, &link).unwrap();
    let linked = R2ReusableNativeOutput {
        native_process_wall_elapsed_ns: None,
        run_dir: link,
        ..source.clone()
    };
    let mut budget = parent.fork_calibration_reuse().unwrap();
    assert!(driver
        .reuse_reference(
            &inputs,
            &profile,
            &key(&cases[2]),
            &cases[2],
            &linked,
            &mut budget,
            &attempt
        )
        .is_err());
}

/// Numerical-failure child that records concurrency. The first job blocks
/// until five later jobs finish, which a pair barrier could never allow.
struct QueueFake {
    ordinal: usize,
    cancel: Arc<AtomicBool>,
    active: Arc<std::sync::atomic::AtomicUsize>,
    peak: Arc<std::sync::atomic::AtomicUsize>,
    finished: Arc<std::sync::atomic::AtomicUsize>,
    numerical: Option<serde_json::Value>,
}
impl NativeCalibrationDriver for QueueFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        Some(self.cancel.clone())
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        self.numerical.take()
    }
    fn fork_call(&mut self, ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        Ok(Box::new(Self {
            ordinal,
            cancel: self.cancel.clone(),
            active: self.active.clone(),
            peak: self.peak.clone(),
            finished: self.finished.clone(),
            numerical: None,
        }))
    }
    fn invoke(
        &mut self,
        _: &InputManifest,
        _: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        _: &InvocationKey,
        _: &Case,
        budget: &mut AttemptBudget,
        _: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        budget.admit_launch()?;
        budget.record_child_spawn();
        let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(active, Ordering::SeqCst);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        if self.ordinal == 0 {
            while self.finished.load(Ordering::SeqCst) < 5 && std::time::Instant::now() < deadline {
                std::thread::yield_now();
            }
            assert!(self.finished.load(Ordering::SeqCst) >= 5, "queue stalled");
        } else {
            while self.peak.load(Ordering::SeqCst) < 4 && std::time::Instant::now() < deadline {
                std::thread::yield_now();
            }
        }
        budget.reserve_native_diagnostic_streams(0, 0)?;
        budget.reserve_artifact(20)?;
        budget.release_readiness_staging_after_cleanup()?;
        self.numerical = Some(serde_json::json!({"synthetic_ordinal": self.ordinal}));
        self.active.fetch_sub(1, Ordering::SeqCst);
        self.finished.fetch_add(1, Ordering::SeqCst);
        Err(Error::Trace("synthetic unsettled waveform".into()))
    }
}

#[test]
fn pooled_queue_reports_thread_creation_refusal_at_any_worker() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let cases = events::cases(&inputs, CaseKind::Calibration).unwrap();
    for refused in [0, 1] {
        let (issue, review, mut resolver) = records(&inputs, &profile);
        let admission = NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &profile,
            issue,
            &review,
            &ready(),
        )
        .unwrap();
        let root = Root::new();
        let attempt = evidence::new_attempt_creating_root(&root.0, "queue-refusal").unwrap();
        // Ordinals start at 1 so no job waits for the slow-peer condition.
        let requests: Vec<_> = (1..4)
            .map(|ordinal| CalibrationRequest {
                ordinal,
                case: &cases[ordinal * 9],
                level: 0,
            })
            .collect();
        let mut driver = QueueFake {
            ordinal: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            active: Arc::new(0.into()),
            peak: Arc::new(0.into()),
            finished: Arc::new(0.into()),
            numerical: None,
        };
        let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
        budget
            .enable_calibration_storage(inputs.calibration_grid())
            .unwrap();
        budget.enable_pooled_calibration_window(72).unwrap();
        let base = budget.reserved_artifact_bytes();
        let mut coordinator = NativeCoordinator {
            inputs: &inputs,
            profile: &profile,
            admission: &admission,
            review: &review,
            resolver: &mut resolver,
            driver: &mut driver,
            attempt: &attempt,
            code_identity_failed: false,
            reuse_sources: HashMap::new(),
            failed_sources: HashMap::new(),
            retired: RetiredRaws::default(),
            fail_worker_spawn_at: Some(refused),
        };
        let responses = coordinator.pooled_references(&requests, &mut budget);
        drop(coordinator);
        assert_eq!(responses.len(), 3);
        assert!(budget.is_poisoned());
        assert!(budget.launch_count() <= u64::from(refused > 0));
        if refused == 0 {
            // Every unstarted reservation was joined and stays fully charged.
            assert_eq!(
                budget.reserved_artifact_bytes(),
                base + 3 * (21 + 64) * 1024 * 1024
            );
        }
        // A job worker 0 already started may finish numerically; every
        // other job reports the refusal and exactly one carries the trigger.
        let refusals = responses
            .iter()
            .filter(|r| {
                r.result
                    .as_ref()
                    .is_err_and(|e| e.to_string().contains("thread creation failed"))
            })
            .count();
        assert!(refusals >= 2, "{refusals}");
        assert_eq!(
            responses
                .iter()
                .filter(|r| r.initiated_cancellation)
                .count(),
            1
        );
    }
}

#[test]
fn pooled_queue_runs_four_children_without_waiting_for_a_slow_peer() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission =
        NativeAttemptAdmission::try_new_calibration(&inputs, &profile, issue, &review, &ready())
            .unwrap();
    let root = Root::new();
    let attempt = evidence::new_attempt_creating_root(&root.0, "queue-test").unwrap();
    let cases = events::cases(&inputs, CaseKind::Calibration).unwrap();
    let requests: Vec<_> = (0..12)
        .map(|ordinal| CalibrationRequest {
            ordinal,
            case: &cases[ordinal * 9],
            level: 0,
        })
        .collect();
    let mut driver = QueueFake {
        ordinal: 0,
        cancel: Arc::new(AtomicBool::new(false)),
        active: Arc::new(0.into()),
        peak: Arc::new(0.into()),
        finished: Arc::new(0.into()),
        numerical: None,
    };
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let responses = coordinator.pooled_references(&requests, &mut budget);
    drop(coordinator);
    // One code-identity measurement before dispatch and one after the window.
    assert_eq!(resolver.calls, 2);
    assert_eq!(driver.peak.load(Ordering::SeqCst), 4);
    assert_eq!(driver.active.load(Ordering::SeqCst), 0);
    assert_eq!(responses.len(), 12);
    assert_eq!(budget.launch_count(), 12);
    assert!(!budget.is_poisoned());
    for (index, response) in responses.iter().enumerate() {
        let evidence = response.numerical_evidence.as_ref().unwrap();
        assert_eq!(evidence["synthetic_ordinal"], index);
        assert!(evidence["per_call_code_identity"].is_object());
    }
}

#[test]
fn mux_charge8_profile_changes_only_mux_charge_and_preserves_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_mux_profile(
        "reference-profile-r2-calibration-fine-grid-mux-charge8-provisional.json",
        false,
    );
}

#[test]
fn mux_timing_profile_preserves_decks_limits_and_old_profile_behavior() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_mux_profile(
        "reference-profile-r2-calibration-fine-grid-mux-timing-provisional.json",
        true,
    );
}

fn check_mux_profile(filename: &str, isolated_crossing: bool) {
    let policy = "nand_klu_charge4e20_mux_charge8_edf_charge2_v4";
    let charge_c = 8e-22;
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-charge4e20-provisional.json");
    let new_bytes = bytes(&format!("fixtures/cell-current/{filename}"));
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] = serde_json::json!(policy);
    if isolated_crossing {
        expected["raw_subfeature_timing"] =
            serde_json::json!("isolated_crossing_then_mutual_nearest_turning_points");
    }
    assert!(!old.isolated_crossing_timing());
    assert_eq!(new.isolated_crossing_timing(), isolated_crossing);

    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let key = (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            );
            if (key.1 != 3 || key.2 != 3)
                && !((key.0 == 13 && key.1 == 0) || (key.0 == 27 && key.1 == 2))
            {
                continue;
            }
            let cell = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let original = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let expected = if cell == crate::cell_current::Cell::Mux2_2 {
                    let before = format!("chgtol={:.17e} ", 4e-22);
                    assert_eq!(original.text().matches(&before).count(), 1);
                    original
                        .text()
                        .replace(&before, &format!("chgtol={charge_c:.17e} "))
                } else {
                    original.text().to_owned()
                };
                let actual = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(expected.as_bytes(), actual.bytes());
                assert_eq!(
                    crate::cell_current::process::calibration_precision_for_cell(
                        &new,
                        level,
                        Some(cell)
                    )
                    .unwrap()
                    .0,
                    match cell {
                        crate::cell_current::Cell::Nand2_1 => 4e-20,
                        crate::cell_current::Cell::Mux2_2 => charge_c,
                        crate::cell_current::Cell::Edfxtp1 => 2e-22,
                        _ => 4e-22,
                    }
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 882);
    for field in [
        "cell_numerical_policy",
        "raw_subfeature_timing",
        "breakpoint_guard_s",
        "charge_tolerances_c",
    ] {
        let mut changed = expected.clone();
        changed[field] = serde_json::Value::Null;
        assert!(parse_profile(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
    }
    let mut altered = new_bytes;
    altered.push(b' ');
    assert!(parse_profile(&altered, &inputs).is_err());
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

const CLKBUF_KLU_FAST_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-klu-fast-provisional.json";

#[test]
fn clkbuf_klu_fast_profile_adds_only_the_clock_buffer_solver() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes(MUX_TIMING_FAST_PROFILE);
    let new_bytes = bytes(CLKBUF_KLU_FAST_PROFILE);
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] =
        serde_json::json!("nand_clkbuf_klu_charge4e20_mux_charge8_edf_charge2_v5");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(process::pooled_calibration(&new) && new.isolated_crossing_timing());
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    for cell in crate::cell_current::Cell::ALL {
        assert_eq!(
            new.klu_cell(Some(cell)),
            matches!(
                cell,
                crate::cell_current::Cell::Nand2_1 | crate::cell_current::Cell::Clkbuf16
            )
        );
        assert_eq!(
            old.klu_cell(Some(cell)),
            cell == crate::cell_current::Cell::Nand2_1
        );
        for level in 0..3 {
            assert_eq!(
                process::calibration_precision_for_cell(&new, level, Some(cell)),
                process::calibration_precision_for_cell(&old, level, Some(cell))
            );
        }
    }
    let (mut changed, mut count) = (0, 0);
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let clkbuf = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell()
                == crate::cell_current::Cell::Clkbuf16;
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let expected = if clkbuf {
                    changed += 1;
                    assert_eq!(before.text().matches("\n.control\n").count(), 1);
                    before
                        .text()
                        .replace("\n.control\n", "\n.option klu\n.control\n")
                } else {
                    before.text().to_owned()
                };
                assert_eq!(expected.as_bytes(), after.bytes());
                count += 1;
            }
        }
    }
    assert_eq!((count, changed), (37_044, 2 * 49 * 9));
    let mut altered = expected.clone();
    altered["cell_numerical_policy"] =
        serde_json::json!("nand_klu_charge4e20_mux_charge8_edf_charge2_v4");
    assert!(parse_profile(&serde_json::to_vec(&altered).unwrap(), &inputs).is_err());
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

#[test]
fn edf_charge4_fast_profile_changes_only_flip_flop_charge() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-charge4-fast-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] = serde_json::json!(
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4_v7"
    );
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(process::pooled_calibration(&new) && new.isolated_crossing_timing());
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    for cell in crate::cell_current::Cell::ALL {
        assert_eq!(new.klu_cell(Some(cell)), old.klu_cell(Some(cell)));
        for level in 0..3 {
            let mut settings =
                process::calibration_precision_for_cell(&old, level, Some(cell)).unwrap();
            if cell == crate::cell_current::Cell::Edfxtp1 {
                assert_eq!(settings.0, 2e-22);
                settings.0 = 4e-22;
            }
            assert_eq!(
                process::calibration_precision_for_cell(&new, level, Some(cell)),
                Some(settings)
            );
        }
    }
    let (mut count, mut changed) = (0, 0);
    let mut distinct_decks = std::collections::HashSet::new();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let edf = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell()
                == crate::cell_current::Cell::Edfxtp1;
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let expected = if edf {
                    changed += 1;
                    let token = format!("chgtol={:.17e}", 2e-22);
                    assert_eq!(before.text().matches(&token).count(), 1);
                    before
                        .text()
                        .replace(&token, &format!("chgtol={:.17e}", 4e-22))
                } else {
                    before.text().to_owned()
                };
                assert_eq!(expected.as_bytes(), after.bytes());
                distinct_decks.insert(after.into_invocation().deck_sha256().as_str().to_owned());
                count += 1;
            }
        }
    }
    assert_eq!((count, changed), (37_044, 48 * 49 * 9));
    assert_eq!(distinct_decks.len(), 13_020);
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

#[test]
fn edf_precision_fast_profile_preserves_waveforms_and_other_cells() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_edf_fixed_guard_profile(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-precision-fast-provisional.json",
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard40fs_v9",
        4e-14,
        4e-20,
    );
}

#[test]
fn edf_step_fast_profile_preserves_waveforms_and_other_cells() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_edf_fixed_guard_profile(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-step-fast-provisional.json",
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard62p5fs_v10",
        6.25e-14,
        4e-20,
    );
}

#[test]
fn edf_half_step_fast_profile_preserves_waveforms_and_other_cells() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_edf_fixed_guard_profile(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-half-step-fast-provisional.json",
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard31p25fs_v11",
        3.125e-14,
        4e-20,
    );
}

#[test]
fn edf_charge2e20_fast_profile_preserves_waveforms_and_other_cells() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_edf_fixed_guard_profile(
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-charge2e20-fast-provisional.json",
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge2e20_guard31p25fs_v12",
        3.125e-14,
        2e-20,
    );
}

fn check_edf_fixed_guard_profile(path: &str, policy: &str, guard_s: f64, charge_c: f64) {
    use crate::cell_current::Cell;
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json");
    let new_bytes = bytes(path);
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] = serde_json::json!(policy);
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(process::pooled_calibration(&new) && new.isolated_crossing_timing());
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    for cell in Cell::ALL {
        assert_eq!(new.klu_cell(Some(cell)), old.klu_cell(Some(cell)));
        for level in 0..3 {
            assert!(process::calibration_precision_for_cell(&new, level, Some(cell)).is_none());
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let mut settings =
                    process::calibration_precision_for_cell(&old, level, Some(cell)).unwrap();
                if cell == Cell::Edfxtp1 {
                    settings.0 = charge_c;
                }
                assert_eq!(
                    process::calibration_precision_for_invocation(
                        &new,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(settings)
                );
                assert_eq!(
                    process::calibration_breakpoint_guard_for_invocation(
                        &new,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if cell == Cell::Edfxtp1 {
                        guard_s
                    } else {
                        8e-14
                    }
                );
                assert!(process::calibration_precision_for_invocation(
                    &new,
                    level,
                    None,
                    Some(kind)
                )
                .is_err());
                assert!(process::calibration_breakpoint_guard_for_invocation(
                    &new,
                    None,
                    Some(kind)
                )
                .is_err());
            }
            for kind in [
                None,
                Some(CaseKind::HeldOut),
                Some(CaseKind::HeldOutInitialControl),
                Some(CaseKind::HeldOutFinalControl),
            ] {
                assert!(process::calibration_precision_for_invocation(
                    &new,
                    level,
                    Some(cell),
                    kind
                )
                .is_err());
                assert!(process::calibration_breakpoint_guard_for_invocation(
                    &new,
                    Some(cell),
                    kind
                )
                .is_err());
            }
        }
    }
    let (mut count, mut changed) = (0, 0);
    let mut distinct = std::collections::HashSet::new();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let edf = inputs
                .events()
                .iter()
                .find(|e| e.id() == case.id().event())
                .unwrap()
                .cell()
                == Cell::Edfxtp1;
            // Check the union of both knot sets, including all original corners
            // and endpoints. Piecewise-linear equality here checks the complete
            // physical waveform rather than only a sampled subset.
            let before_waves =
                crate::cell_current::deck::emitted_input_waveforms(&inputs, &old, &case, 0)
                    .unwrap();
            let after_waves =
                crate::cell_current::deck::emitted_input_waveforms(&inputs, &new, &case, 0)
                    .unwrap();
            assert_eq!(before_waves.inputs().len(), after_waves.inputs().len());
            for (before, after) in before_waves.inputs().iter().zip(after_waves.inputs()) {
                assert_eq!(before.pin(), after.pin());
                let a = before.curve_v();
                let b = after.curve_v();
                if !edf {
                    assert_eq!(a, b);
                }
                assert_eq!(a.points().first(), b.points().first());
                assert_eq!(a.points().last(), b.points().last());
                for p in a.points().iter().chain(b.points()) {
                    assert!(
                        (a.value_at(p.t_s()).unwrap() - b.value_at(p.t_s()).unwrap()).abs()
                            <= 1e-12
                    );
                }
                for points in a.points().windows(3) {
                    let middle = points[1];
                    let interpolated = points[0].value()
                        + (points[2].value() - points[0].value())
                            * ((middle.t_s() - points[0].t_s())
                                / (points[2].t_s() - points[0].t_s()));
                    if (middle.value() - interpolated).abs() > 1e-12 {
                        assert!(
                            b.points().iter().any(|p| *p == middle),
                            "original source corner moved"
                        );
                    }
                }
            }
            for level in 0..3 {
                assert_eq!(process::replay_charge_override::get(), None);
                assert_eq!(
                    crate::cell_current::deck::replay_guard_override::get(),
                    None
                );
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                if edf {
                    changed += 1;
                    // The legacy charge hook persists for the thread. Isolate
                    // it so every production render above stays unoverridden.
                    let expected = std::thread::scope(|scope| {
                        scope
                            .spawn(|| {
                                process::replay_charge_override::enable(charge_c);
                                let _guard =
                                    crate::cell_current::deck::replay_guard_override::enable(
                                        guard_s,
                                    );
                                render_checked_deck(&inputs, &old, &case, level).unwrap()
                            })
                            .join()
                            .unwrap()
                    });
                    assert_eq!(process::replay_charge_override::get(), None);
                    assert_eq!(
                        crate::cell_current::deck::replay_guard_override::get(),
                        None
                    );
                    assert_eq!(after.bytes(), expected.bytes());
                    assert_ne!(before.bytes(), after.bytes());
                } else {
                    assert_eq!(before.bytes(), after.bytes());
                }
                distinct.insert(after.into_invocation().deck_sha256().as_str().to_owned());
                count += 1;
            }
        }
    }
    assert_eq!((count, changed), (37_044, 48 * 49 * 9));
    assert_eq!(distinct.len(), 13_020);
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

#[test]
fn edf_role_fast_profile_changes_only_flip_flop_controls() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json");
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-role-fast-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] = serde_json::json!(
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_eventcharge2_controlcharge4_v8"
    );
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(process::pooled_calibration(&new) && new.isolated_crossing_timing());
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    for cell in crate::cell_current::Cell::ALL {
        assert_eq!(new.klu_cell(Some(cell)), old.klu_cell(Some(cell)));
        for level in 0..3 {
            assert!(process::calibration_precision_for_cell(&new, level, Some(cell)).is_none());
            assert!(
                process::calibration_precision_for_invocation(&new, level, Some(cell), None)
                    .is_err()
            );
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let mut settings =
                    process::calibration_precision_for_cell(&old, level, Some(cell)).unwrap();
                if cell == crate::cell_current::Cell::Edfxtp1 && kind != CaseKind::Calibration {
                    assert_eq!(settings.0, 2e-22);
                    settings.0 = 4e-22;
                }
                assert_eq!(
                    process::calibration_precision_for_invocation(
                        &new,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(settings)
                );
                assert!(process::calibration_precision_for_invocation(
                    &new,
                    level,
                    None,
                    Some(kind)
                )
                .is_err());
            }
            for kind in [
                CaseKind::HeldOut,
                CaseKind::HeldOutInitialControl,
                CaseKind::HeldOutFinalControl,
            ] {
                assert!(process::calibration_precision_for_invocation(
                    &new,
                    level,
                    Some(cell),
                    Some(kind)
                )
                .is_err());
            }
        }
    }
    let (mut count, mut changed) = (0, 0);
    let mut distinct_decks = std::collections::HashSet::new();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let edf = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell()
                == crate::cell_current::Cell::Edfxtp1;
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let expected = if edf && kind != CaseKind::Calibration {
                    changed += 1;
                    let token = format!("chgtol={:.17e}", 2e-22);
                    assert_eq!(before.text().matches(&token).count(), 1);
                    before
                        .text()
                        .replace(&token, &format!("chgtol={:.17e}", 4e-22))
                } else {
                    before.text().to_owned()
                };
                assert_eq!(expected.as_bytes(), after.bytes());
                distinct_decks.insert(after.into_invocation().deck_sha256().as_str().to_owned());
                count += 1;
            }
        }
    }
    assert_eq!((count, changed), (37_044, 48 * 49 * 6));
    assert_eq!(distinct_decks.len(), 13_020);
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

#[test]
fn clkbuf_precision_fast_profile_changes_only_clock_buffer_charge_and_voltage() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes(MUX_TIMING_FAST_PROFILE);
    let new_bytes = bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json");
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    expected["cell_numerical_policy"] = serde_json::json!(
        "nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge2_v6"
    );
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(process::pooled_calibration(&new) && new.isolated_crossing_timing());
    assert_eq!(
        calibration_run_limits(&inputs, &new).unwrap(),
        calibration_run_limits(&inputs, &old).unwrap()
    );
    for cell in crate::cell_current::Cell::ALL {
        assert_eq!(
            new.klu_cell(Some(cell)),
            cell == crate::cell_current::Cell::Nand2_1
        );
        assert_eq!(
            old.klu_cell(Some(cell)),
            cell == crate::cell_current::Cell::Nand2_1
        );
        for level in 0..3 {
            let mut expected =
                process::calibration_precision_for_cell(&old, level, Some(cell)).unwrap();
            if cell == crate::cell_current::Cell::Clkbuf16 {
                expected.0 = 4e-20;
                expected.1 *= 0.25;
            }
            assert_eq!(
                process::calibration_precision_for_cell(&new, level, Some(cell)),
                Some(expected)
            );
        }
    }
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    let (mut changed, mut count) = (0, 0);
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let clkbuf = inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell()
                == crate::cell_current::Cell::Clkbuf16;
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let expected = if clkbuf {
                    changed += 1;
                    let (_, voltage, _) = process::calibration_precision_for_cell(
                        &old,
                        level,
                        Some(crate::cell_current::Cell::Clkbuf16),
                    )
                    .unwrap();
                    let token = format!("chgtol={:.17e} vntol={:.17e}", 4e-22, voltage);
                    assert_eq!(before.text().matches(&token).count(), 1);
                    before.text().replace(
                        &token,
                        &format!("chgtol={:.17e} vntol={:.17e}", 4e-20, voltage * 0.25),
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(expected.as_bytes(), after.bytes());
                count += 1;
            }
        }
    }
    assert_eq!((count, changed), (37_044, 2 * 49 * 9));
    let mut altered = expected.clone();
    altered["cell_numerical_policy"] =
        serde_json::json!("nand_klu_charge4e20_mux_charge8_edf_charge2_v4");
    assert!(parse_profile(&serde_json::to_vec(&altered).unwrap(), &inputs).is_err());
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(
        NativeAttemptAdmission::try_new_calibration(&inputs, &new, issue, &review, &ready())
            .is_ok()
    );
}

const LONG_PREPARATION_PROFILE: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-long-preparation-diagnostic.json";
const LONG_PREPARATION_PARENT: &str = "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-charge2e20-fast-provisional.json";
const LONG_PREPARATION_CALIBRATION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-long-preparation-provisional.json";
const LONG_PREPARATION_EDF_PRECISION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-long-preparation-edf-precision-provisional.json";

#[test]
fn preparation_precision_changes_only_edf_switching_and_rejects_unbound_profiles() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes(LONG_PREPARATION_CALIBRATION);
    let new_bytes = bytes(LONG_PREPARATION_EDF_PRECISION);
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    assert_eq!(
        value
            .as_object_mut()
            .unwrap()
            .remove("edf_switching_charge_tolerance_c"),
        Some(serde_json::json!(1e-20))
    );
    assert_eq!(
        value,
        serde_json::from_slice::<serde_json::Value>(&old_bytes).unwrap()
    );
    assert!(new.edf_switching_precision() && new.long_preparation_calibration());
    assert_eq!(old.policy_sha256(), new.policy_sha256());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind)
            .unwrap()
            .into_iter()
            .filter(|case| case.id().slew_index() == 0 && case.id().load_index() == 3)
        {
            for level in 0..3 {
                let a = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let b = render_checked_deck(&inputs, &new, &case, level).unwrap();
                let before = std::str::from_utf8(a.bytes()).unwrap();
                let after = std::str::from_utf8(b.bytes()).unwrap();
                if kind == CaseKind::Calibration
                    && inputs
                        .events()
                        .iter()
                        .find(|event| event.id() == case.id().event())
                        .unwrap()
                        .cell()
                        == crate::cell_current::Cell::Edfxtp1
                {
                    assert_eq!(before.matches("chgtol=1.99999999999999989e-20").count(), 1);
                    assert_eq!(
                        after,
                        before.replace(
                            "chgtol=1.99999999999999989e-20",
                            "chgtol=9.99999999999999945e-21"
                        )
                    );
                    changed += 1;
                } else {
                    assert_eq!(a.bytes(), b.bytes());
                }
            }
        }
    }
    assert!(changed > 0);
    for role in [None, Some(CaseKind::HeldOut)] {
        assert!(process::calibration_precision_for_invocation(
            &new,
            0,
            Some(crate::cell_current::Cell::Edfxtp1),
            role
        )
        .is_err());
    }
    assert!(process::calibration_precision_for_invocation(
        &new,
        0,
        None,
        Some(CaseKind::Calibration)
    )
    .is_err());
    let mut altered: serde_json::Value = serde_json::from_slice(&new_bytes).unwrap();
    for charge in [serde_json::json!(2e-20), serde_json::Value::Null] {
        altered["edf_switching_charge_tolerance_c"] = charge;
        assert!(parse_profile(&serde_json::to_vec(&altered).unwrap(), &inputs).is_err());
    }
    assert!(parse_profile(
        &serde_json::to_vec_pretty(
            &serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
        )
        .unwrap(),
        &inputs
    )
    .is_err());
}

#[test]
fn preparation_precision_probe_requires_its_profile_review_and_fixed_inventory() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let new = parse_profile(&bytes(LONG_PREPARATION_EDF_PRECISION), &inputs).unwrap();
    let old = parse_profile(&bytes(LONG_PREPARATION_CALIBRATION), &inputs).unwrap();
    let (issue, review, _) = records(&inputs, &new);
    let (_, old_review, _) = records(&inputs, &old);
    assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
        &inputs,
        &old,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &new,
        issue,
        &review,
        &ready()
    )
    .is_ok());
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = preparation_diagnostic::precision_probe_cases(&inputs, kind).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(
            (
                cases[0].id().event().get(),
                cases[0].id().slew_index(),
                cases[0].id().load_index()
            ),
            (47, 0, 3)
        );
    }
    let limits = inputs
        .phase_limits()
        .calibration()
        .for_preparation_precision_probe();
    assert_eq!(limits.maximum_child_invocations(), 9);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 1800);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_preparation_precision_probe_storage().unwrap();
    budget.poison_after_terminal_failure();
    budget
        .reserve_preparation_precision_probe_publication(&[b"{}".to_vec()], b"{}")
        .unwrap();
    assert!(budget
        .reserve_preparation_precision_probe_publication(&[b"{}".to_vec()], b"{}")
        .is_err());
    assert!(budget.admit_launch().is_err());
}

#[test]
fn preparation_precision_probe_retains_failure_without_qualifying_or_building_model() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(LONG_PREPARATION_EDF_PRECISION), &inputs).unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        "precision-synthetic",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::PrecisionProbe,
    )
    .unwrap();
    assert!(!result.is_complete());
    let directory = root.0.join("precision-synthetic");
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("precision-probe-result.json")).unwrap())
            .unwrap();
    assert_eq!(terminal["outcome"], "PRECISION_PROBE_BLOCKED");
    assert_eq!(terminal["case_count"], 1);
    assert_eq!(terminal["validated_case_count"], 0);
    assert_eq!(terminal["requested_invocation_count"], 9);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        1
    );
    assert!(!directory.join("qualification-result.json").exists());
    assert!(!directory.join("summary.json").exists());
    assert!(!directory.join("candidate-model.json").exists());
}

#[test]
fn long_preparation_calibration_preserves_all_diagnostic_decks_and_review_boundaries() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let diagnostic_bytes = bytes(LONG_PREPARATION_PROFILE);
    let full_bytes = bytes(LONG_PREPARATION_CALIBRATION);
    let diagnostic = parse_profile(&diagnostic_bytes, &inputs).unwrap();
    let full = parse_profile(&full_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&diagnostic_bytes).unwrap();
    expected["calibration_preparation"] = serde_json::json!("fixed_19ns_origin_10ns_guard");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&full_bytes).unwrap()
    );
    assert!(full.long_preparation_calibration() && !full.long_preparation_diagnostic());
    assert_eq!(full.policy_sha256(), diagnostic.policy_sha256());
    assert!(process::pooled_calibration(&full));
    let mut decks = std::collections::BTreeSet::new();
    let mut requests = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            for level in 0..3 {
                let a = render_checked_deck(&inputs, &diagnostic, &case, level).unwrap();
                let b = render_checked_deck(&inputs, &full, &case, level).unwrap();
                assert_eq!(a.bytes(), b.bytes());
                decks.insert(b.into_invocation().deck_sha256().as_str().to_owned());
                requests += 1;
            }
        }
    }
    assert_eq!((requests, decks.len()), (37_044, 13_020));
    let (issue, full_review, _) = records(&inputs, &full);
    let (_, diagnostic_review, _) = records(&inputs, &diagnostic);
    let parent = parse_profile(&bytes(LONG_PREPARATION_PARENT), &inputs).unwrap();
    let (_, parent_review, _) = records(&inputs, &parent);
    for wrong_review in [&diagnostic_review, &parent_review] {
        assert!(NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &full,
            issue.clone(),
            wrong_review,
            &ready()
        )
        .is_err());
    }
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &full,
        issue.clone(),
        &full_review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_preparation_diagnostic(
        &inputs,
        &full,
        issue,
        &full_review,
        &ready()
    )
    .is_err());
    assert!(process::calibration_precision_for_invocation(
        &full,
        0,
        Some(crate::cell_current::Cell::Edfxtp1),
        Some(CaseKind::HeldOut)
    )
    .is_err());
    for field in [
        "calibration_preparation",
        "preparation_guard_s",
        "cell_numerical_policy",
    ] {
        let mut altered = expected.clone();
        altered[field] = serde_json::Value::Null;
        assert!(parse_profile(&serde_json::to_vec(&altered).unwrap(), &inputs).is_err());
    }
    // Even semantically identical JSON must have the reviewed byte identity.
    assert!(parse_profile(&serde_json::to_vec_pretty(&expected).unwrap(), &inputs).is_err());
}

#[test]
fn long_preparation_calibration_reserves_native_and_reused_inventory_within_existing_cap() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let full = parse_profile(&bytes(LONG_PREPARATION_CALIBRATION), &inputs).unwrap();
    let parent = parse_profile(&bytes(LONG_PREPARATION_PARENT), &inputs).unwrap();
    let limits = calibration_run_limits(&inputs, &full).unwrap();
    assert_eq!(
        limits,
        calibration_run_limits(&inputs, &parent)
            .unwrap()
            .for_long_preparation_calibration()
    );
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    assert_eq!(
        limits.raw_byte_cap() as usize,
        full.trace_limits().raw_byte_cap()
    );
    assert_eq!(limits.maximum_child_invocations(), 37_044);
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    for ordinal in 0..37_044 {
        let native = ordinal < 13_020;
        let mut worker = if native {
            budget.fork_calibration_call().unwrap()
        } else {
            budget.fork_calibration_reuse().unwrap()
        };
        if native {
            worker.admit_launch().unwrap();
            worker.record_child_spawn();
        }
        worker
            .reserve_native_diagnostic_streams(
                limits.per_stream_byte_cap(),
                limits.per_stream_byte_cap(),
            )
            .unwrap();
        worker.reserve_artifact(limits.artifact_byte_cap()).unwrap();
        if native {
            worker.release_readiness_staging_after_cleanup().unwrap();
        }
        budget.join_calibration_call(worker).unwrap();
    }
    assert_eq!(budget.launch_count(), 13_020);
    assert!(budget.reserved_artifact_bytes() + 64 * 1024 * 1024 < limits.attempt_byte_cap());
}

#[test]
fn preparation_diagnostic_changes_only_fixed_timing_and_raw_cap() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old_bytes = bytes(LONG_PREPARATION_PARENT);
    let new_bytes = bytes(LONG_PREPARATION_PROFILE);
    let old = parse_profile(&old_bytes, &inputs).unwrap();
    let new = parse_profile(&new_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&old_bytes).unwrap();
    for grid in expected["event_grids"].as_array_mut().unwrap() {
        grid["nominal_event_origin_s"] = serde_json::json!(19e-9);
    }
    expected["preparation_guard_s"] = serde_json::json!(10e-9);
    expected["trace_limits"]["raw_byte_cap"] = serde_json::json!(32 * 1024 * 1024);
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&new_bytes).unwrap()
    );
    assert!(new.long_preparation_diagnostic() && !old.long_preparation_diagnostic());
    assert_eq!(
        new.profile_sha256().as_str(),
        process::LONG_PREPARATION_DIAGNOSTIC_PROFILE_SHA256
    );
    assert_eq!(new.policy_sha256(), old.profile_sha256().as_str());
    assert_eq!(new.event_numerical_budgets(), old.event_numerical_budgets());
    assert_eq!(
        new.control_numerical_budgets(),
        old.control_numerical_budgets()
    );
    assert_eq!(new.settling_limits(), old.settling_limits());
    for cell in crate::cell_current::Cell::ALL {
        assert_eq!(new.klu_cell(Some(cell)), old.klu_cell(Some(cell)));
        for level in 0..3 {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                assert_eq!(
                    process::calibration_precision_for_invocation(
                        &new,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    process::calibration_precision_for_invocation(
                        &old,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap()
                );
                assert_eq!(
                    process::calibration_breakpoint_guard_for_invocation(
                        &new,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    process::calibration_breakpoint_guard_for_invocation(
                        &old,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap()
                );
            }
            assert!(process::calibration_precision_for_invocation(
                &new,
                level,
                Some(cell),
                Some(CaseKind::HeldOut)
            )
            .is_err());
        }
    }
    for field in ["preparation_guard_s", "cell_numerical_policy"] {
        let mut bad = expected.clone();
        bad[field] = serde_json::Value::Null;
        assert!(parse_profile(&serde_json::to_vec(&bad).unwrap(), &inputs).is_err());
    }
    let mut bad = expected;
    bad["trace_limits"]["raw_byte_cap"] = serde_json::json!(64 * 1024 * 1024);
    assert!(parse_profile(&serde_json::to_vec(&bad).unwrap(), &inputs).is_err());
}

#[test]
fn preparation_diagnostic_requires_own_review_and_refuses_full_calibration() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old = parse_profile(&bytes(LONG_PREPARATION_PARENT), &inputs).unwrap();
    let new = parse_profile(&bytes(LONG_PREPARATION_PROFILE), &inputs).unwrap();
    let (_, old_review, _) = records(&inputs, &old);
    let (issue, review, _) = records(&inputs, &new);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &new,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_diagnostic(
        &inputs,
        &old,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_diagnostic(
        &inputs,
        &new,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_diagnostic(
        &inputs,
        &new,
        issue,
        &review,
        &ready()
    )
    .is_ok());
}

#[test]
fn preparation_diagnostic_preserves_preparation_and_translates_measured_sources() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let old = parse_profile(&bytes(LONG_PREPARATION_PARENT), &inputs).unwrap();
    let new = parse_profile(&bytes(LONG_PREPARATION_PROFILE), &inputs).unwrap();
    let mut count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let selected = preparation_diagnostic::selected_cases(&inputs, kind).unwrap();
        assert_eq!(selected.len(), 24);
        for case in selected {
            let old_grid = old.event_grid(case.id().event()).unwrap();
            let new_grid = new.event_grid(case.id().event()).unwrap();
            assert_eq!(old_grid.analysis_window(), new_grid.analysis_window());
            assert_eq!(old_grid.time_grid_s(), new_grid.time_grid_s());
            assert_eq!(
                old_grid.preparation_settling_window(),
                new_grid.preparation_settling_window()
            );
            assert!(
                (new_grid.nominal_event_origin_s() + new_grid.analysis_window().start_s()
                    - new.preparation_guard_s(new_grid)
                    - 1e-9)
                    .abs()
                    < 1e-22
            );
            for level in 0..3 {
                let old_deck = render_checked_deck(&inputs, &old, &case, level).unwrap();
                let new_deck = render_checked_deck(&inputs, &new, &case, level).unwrap();
                assert_eq!(
                    old_deck
                        .text()
                        .lines()
                        .filter(|line| line.starts_with(".options"))
                        .collect::<Vec<_>>(),
                    new_deck
                        .text()
                        .lines()
                        .filter(|line| line.starts_with(".options"))
                        .collect::<Vec<_>>()
                );
                let a = old_deck.into_invocation();
                let b = new_deck.into_invocation();
                for (old_input, new_input) in a
                    .emitted_inputs()
                    .inputs()
                    .iter()
                    .zip(b.emitted_inputs().inputs())
                {
                    assert_eq!(old_input.pin(), new_input.pin());
                    let x = old_input.curve_v();
                    let y = new_input.curve_v();
                    // Every original corner before preparation ends keeps its time;
                    // later waveform values move by exactly the chosen nine ns.
                    for t in x
                        .points()
                        .iter()
                        .map(|p| p.t_s())
                        .chain(y.points().iter().map(|p| p.t_s()))
                    {
                        if t <= 1e-9 {
                            assert!(
                                (x.value_at(t).unwrap() - y.value_at(t).unwrap()).abs() < 1e-10
                            );
                        }
                    }
                    for p in x.points().iter().filter(|p| p.t_s() > 1.1e-9) {
                        assert!(
                            (x.value_at(p.t_s()).unwrap() - y.value_at(p.t_s() + 9e-9).unwrap())
                                .abs()
                                < 1e-8
                        );
                    }
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 216);
    let limits = inputs
        .phase_limits()
        .calibration()
        .for_preparation_diagnostic();
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    assert_eq!(limits.maximum_child_invocations(), 216);
    assert_eq!(limits.attempt_byte_cap(), 16 * 1024 * 1024 * 1024);
    assert_eq!(limits.maximum_samples(), 1_000_000);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(
        inputs.phase_limits().calibration().raw_byte_cap(),
        16 * 1024 * 1024
    );
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_preparation_diagnostic_storage().unwrap();
    budget.poison_after_terminal_failure();
    let reports = vec![b"{}".to_vec(); 24];
    budget
        .reserve_preparation_diagnostic_publication(&reports, b"{}")
        .unwrap();
    assert!(budget
        .reserve_preparation_diagnostic_publication(&reports, b"{}")
        .is_err());
    assert!(budget.admit_launch().is_err());
}

#[test]
fn preparation_diagnostic_keeps_terminal_failure_and_never_constructs_model() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(LONG_PREPARATION_PROFILE), &inputs).unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    // This synthetic driver has no parallel cancellation/fork support; refusal
    // must retain all 24 outcomes without invoking any native process.
    let result = preparation_diagnostic::publish_at_with(
        &inputs,
        &profile,
        &root.0,
        "preparation-synthetic",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
    )
    .unwrap();
    assert!(!result.is_complete());
    assert_eq!((driver.reserved, driver.calls), (1, 0));
    let directory = root.0.join("preparation-synthetic");
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("diagnostic-result.json")).unwrap())
            .unwrap();
    assert_eq!(terminal["outcome"], "DIAGNOSTIC_BLOCKED");
    assert_eq!(terminal["case_count"], 24);
    assert_eq!(terminal["validated_case_count"], 0);
    assert_eq!(terminal["launched_invocation_count"], 0);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        24
    );
    assert!(!directory.join("summary.json").exists());
    assert!(!directory.join("candidate-model.json").exists());
}

#[test]
fn preparation_qualification_requires_exact_profile_review_and_ordered_inventory() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let full = parse_profile(&bytes(LONG_PREPARATION_CALIBRATION), &inputs).unwrap();
    let diagnostic = parse_profile(&bytes(LONG_PREPARATION_PROFILE), &inputs).unwrap();
    let (issue, review, _) = records(&inputs, &full);
    let (_, old_review, _) = records(&inputs, &diagnostic);
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &full,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &full,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &diagnostic,
        issue,
        &old_review,
        &ready()
    )
    .is_err());
    let frozen: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/long-preparation-qualification-conditions.json",
    ))
    .unwrap();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let selected = preparation_diagnostic::qualification_cases(&inputs, kind).unwrap();
        let coordinates: Vec<_> = selected
            .iter()
            .map(|case| {
                (
                    case.id().event().get(),
                    case.id().slew_index(),
                    case.id().load_index(),
                )
            })
            .collect();
        assert_eq!(
            serde_json::to_value(coordinates).unwrap(),
            frozen["conditions"]
        );
    }
}

#[test]
fn preparation_qualification_keeps_all_failures_including_partial_final_window() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(LONG_PREPARATION_CALIBRATION), &inputs).unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        "qualification-synthetic",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Qualification,
    )
    .unwrap();
    assert!(!result.is_complete());
    assert_eq!((driver.reserved, driver.calls), (1, 0));
    let directory = root.0.join("qualification-synthetic");
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("qualification-result.json")).unwrap())
            .unwrap();
    assert_eq!(terminal["outcome"], "QUALIFICATION_BLOCKED");
    assert_eq!(terminal["case_count"], 686);
    assert_eq!(terminal["validated_case_count"], 0);
    assert_eq!(terminal["requested_invocation_count"], 6174);
    assert_eq!(terminal["launched_invocation_count"], 0);
    let mut ordinals = Vec::new();
    for (path, hash) in terminal["case_artifact_sha256"].as_object().unwrap() {
        let data = fs::read(directory.join(path)).unwrap();
        assert_eq!(
            hash.as_str().unwrap(),
            format!("{:x}", DigestSha256::digest(&data))
        );
        let report: serde_json::Value = serde_json::from_slice(&data).unwrap();
        for row in report["invocations"].as_array().unwrap() {
            ordinals.push(row["ordinal"].as_u64().unwrap());
        }
    }
    ordinals.sort_unstable();
    assert_eq!(ordinals, (0..6174).collect::<Vec<_>>());
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        686
    );
    assert!(!directory.join("diagnostic-result.json").exists());
    assert!(!directory.join("summary.json").exists());
    assert!(!directory.join("candidate-model.json").exists());
}

#[test]
fn preparation_qualification_publication_is_bounded_prepaid_and_single_use() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let limits = inputs
        .phase_limits()
        .calibration()
        .for_preparation_qualification();
    assert_eq!(limits.maximum_child_invocations(), 6174);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 21600);
    assert_eq!(limits.attempt_byte_cap(), 256 * 1024 * 1024 * 1024);
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    let reports = vec![b"{}".to_vec(); 686];
    let terminal = vec![b' '; 2 * 1024 * 1024];
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_preparation_qualification_storage().unwrap();
    budget.poison_after_terminal_failure();
    budget
        .reserve_preparation_qualification_publication(&reports, &terminal)
        .unwrap();
    assert!(budget
        .reserve_preparation_qualification_publication(&reports, &terminal)
        .is_err());
    assert!(budget.admit_launch().is_err());
    for (bad_reports, bad_terminal) in [
        (vec![b"{}".to_vec(); 685], vec![]),
        (
            {
                let mut rows = vec![b"{}".to_vec(); 686];
                rows[0] = vec![0; 1024 * 1024 + 1];
                rows
            },
            vec![],
        ),
        (reports, vec![0; 8 * 1024 * 1024 + 1]),
    ] {
        let mut budget = AttemptBudget::try_new(&limits).unwrap();
        budget.enable_preparation_qualification_storage().unwrap();
        assert!(budget
            .reserve_preparation_qualification_publication(&bad_reports, &bad_terminal)
            .is_err());
    }
}

fn five_case_probe_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-five-case-probe.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn five_case_probe_preserves_exact_decks_and_refuses_other_scopes() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = five_case_probe_pair();
    preparation_diagnostic::verify_five_case_probe_decks(&inputs, &profile).unwrap();
    let probe_bytes = bytes("fixtures/cell-current/reference-profile-r2-five-case-probe.json");
    let original = bytes("fixtures/cell-current/reference-profile-r2-bounded-recovery-mux-charge-quarter-clock-125fs.json");
    assert_eq!(
        String::from_utf8(probe_bytes.clone())
            .unwrap()
            .replace(
                "source_point_five_case_probe_arm",
                "source_point_recovery_arm"
            )
            .as_bytes(),
        original
    );
    let diagnostic = parse_profile(&original, &inputs).unwrap();
    let (issue, review, _) = records(&inputs, &profile);
    let (_, wrong_review, _) = records(&inputs, &diagnostic);
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &profile,
        issue.clone(),
        &wrong_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &diagnostic,
        issue.clone(),
        &wrong_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_bounded_recovery(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
        &inputs,
        &profile,
        issue,
        &review,
        &ready()
    )
    .is_err());
    assert!(preparation_diagnostic::five_case_probe_cases(&inputs, CaseKind::HeldOut).is_err());
    assert!(preparation_diagnostic::verify_bounded_recovery_decks(&inputs, &profile).is_err());
    assert!(preparation_diagnostic::verify_five_case_probe_decks(&inputs, &diagnostic).is_err());
    let changed = String::from_utf8(probe_bytes.clone()).unwrap().replace(
        "mux-charge-quarter-clock-125fs",
        "mux-charge-half-clock-62p5fs",
    );
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let mut padded = probe_bytes;
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
}

#[test]
fn five_case_probe_failure_publication_preserves_limits_and_never_qualifies() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = five_case_probe_pair();
    let limits = inputs.phase_limits().calibration().for_five_case_probe();
    assert_eq!(limits.maximum_child_invocations(), 39);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 1800);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_five_case_probe_storage().unwrap();
    budget.poison_after_terminal_failure();
    assert!(budget
        .reserve_five_case_probe_publication(&vec![b"{}".to_vec(); 4], b"{}")
        .is_err());
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        "five-case-synthetic",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::FiveCaseProbe,
    )
    .unwrap();
    assert!(!result.is_complete());
    let dir = root.0.join("five-case-synthetic");
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("five-case-probe-result.json")).unwrap())
            .unwrap();
    assert_eq!(terminal["outcome"], "FIVE_CASE_PROBE_BLOCKED");
    assert_eq!(terminal["case_count"], 5);
    assert_eq!(terminal["requested_invocation_count"], 45);
    assert_eq!(terminal["expected_distinct_decks"], 39);
    assert_eq!(
        terminal["approved_contract_sha256"],
        crate::cell_current::recovery::FIVE_CASE_CONTRACT_SHA256
    );
    assert_eq!(
        terminal["approved_deck_matrix_sha256"],
        crate::cell_current::recovery::FIVE_CASE_MATRIX_SHA256
    );
    for name in [
        "qualification-result.json",
        "summary.json",
        "candidate-model.json",
    ] {
        assert!(!dir.join(name).exists());
    }
}

#[test]
fn five_case_probe_never_retries_a_numerically_failed_duplicate() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = five_case_probe_pair();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission = NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &profile,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let root = Root::new();
    let attempt = evidence::new_attempt_creating_root(&root.0, "five-case-no-retry").unwrap();
    let cases = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]
    .map(|kind| preparation_diagnostic::five_case_probe_cases(&inputs, kind).unwrap());
    let mut requests = Vec::new();
    for index in 0..5 {
        for role in &cases {
            for level in 0..3 {
                requests.push(CalibrationRequest {
                    ordinal: requests.len(),
                    case: &role[index],
                    level,
                });
            }
        }
    }
    let mut driver = QueueFake {
        ordinal: 0,
        cancel: Arc::new(AtomicBool::new(false)),
        active: Arc::new(0.into()),
        peak: Arc::new(0.into()),
        finished: Arc::new(0.into()),
        numerical: None,
    };
    let limits = inputs.phase_limits().calibration().for_five_case_probe();
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_five_case_probe_storage().unwrap();
    budget.enable_pooled_calibration_window(45).unwrap();
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let responses = coordinator.pooled_references(&requests, &mut budget);
    drop(coordinator);
    assert_eq!(responses.len(), 45);
    assert_eq!(budget.launch_count(), 39);
    assert_eq!(budget.spawned_child_count(), 39);
    assert_eq!(driver.finished.load(Ordering::SeqCst), 39);
    assert_eq!(
        responses
            .iter()
            .filter(|r| r.numerical_evidence.is_some())
            .count(),
        39
    );
    assert_eq!(
        responses
            .iter()
            .filter(|r| r.numerical_evidence.is_none())
            .count(),
        6
    );
    assert!(responses.iter().all(|r| r.result.is_err()));
    assert!(budget.is_poisoned());
    assert!(budget.fork_calibration_call().is_err());
}

fn bounded_recovery_profiles() -> Vec<ReferenceProfile> {
    let (inputs, _) = fine_grid_pair();
    [
        "baseline",
        "voltage-half",
        "voltage-half-clock-iterations1000",
        "mux-charge-half-clock-62p5fs",
        "mux-charge-quarter-clock-125fs",
    ]
    .iter()
    .map(|arm| {
        parse_profile(
            &bytes(&format!(
                "fixtures/cell-current/reference-profile-r2-bounded-recovery-{arm}.json"
            )),
            &inputs,
        )
        .unwrap()
    })
    .collect()
}

#[test]
fn bounded_recovery_exact_decks_and_profile_markers_are_frozen() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    for profile in bounded_recovery_profiles() {
        preparation_diagnostic::verify_bounded_recovery_decks(&inputs, &profile).unwrap();
        assert!(!profile.long_preparation_calibration());
        let path = format!(
            "fixtures/cell-current/reference-profile-r2-bounded-recovery-{}.json",
            profile.recovery_arm().unwrap().name()
        );
        let mut value: serde_json::Value = serde_json::from_slice(&bytes(&path)).unwrap();
        let marker = if profile.recovery_arm().unwrap().source_point() {
            "source_point_recovery_arm"
        } else {
            "bounded_recovery_arm"
        };
        value[marker] = serde_json::json!("arbitrary");
        assert!(parse_profile(&serde_json::to_vec(&value).unwrap(), &inputs).is_err());
        value[marker] = serde_json::json!(profile.recovery_arm().unwrap().name());
        assert!(parse_profile(&serde_json::to_vec_pretty(&value).unwrap(), &inputs).is_err());
    }
}

#[test]
fn bounded_recovery_admission_rejects_other_routes_and_wrong_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let baseline = parse_profile(&bytes(LONG_PREPARATION_EDF_PRECISION), &inputs).unwrap();
    let (issue, old_review, _) = records(&inputs, &baseline);
    assert!(NativeAttemptAdmission::try_new_bounded_recovery(
        &inputs,
        &baseline,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    for profile in bounded_recovery_profiles() {
        let (_, review, _) = records(&inputs, &profile);
        assert!(NativeAttemptAdmission::try_new_bounded_recovery(
            &inputs,
            &profile,
            issue.clone(),
            &review,
            &ready()
        )
        .is_ok());
        assert!(NativeAttemptAdmission::try_new_bounded_recovery(
            &inputs,
            &profile,
            issue.clone(),
            &old_review,
            &ready()
        )
        .is_err());
        assert!(NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &profile,
            issue.clone(),
            &review,
            &ready()
        )
        .is_err());
        assert!(NativeAttemptAdmission::try_new_preparation_qualification(
            &inputs,
            &profile,
            issue.clone(),
            &review,
            &ready()
        )
        .is_err());
        assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
            &inputs,
            &profile,
            issue.clone(),
            &review,
            &ready()
        )
        .is_err());
    }
    assert!(preparation_diagnostic::bounded_recovery_cases(&inputs, CaseKind::HeldOut).is_err());
}

#[test]
fn bounded_recovery_observed_options_require_cell_bound_voltage_and_iterations() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    for profile in bounded_recovery_profiles() {
        for cell in [
            crate::cell_current::Cell::Mux2_2,
            crate::cell_current::Cell::Clkbuf16,
        ] {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                for level in 0..3 {
                    let (charge, voltage, truncation) =
                        process::calibration_precision_for_invocation(
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                        .unwrap()
                        .unwrap();
                    let iterations = process::calibration_iteration_limit_for_invocation(
                        &profile,
                        0,
                        Some(cell),
                        Some(kind),
                    )
                    .unwrap()
                    .unwrap();
                    let mut option = super::super::RuntimeOptionDiagnostic {
                        matrix_solver: "sparse",
                        operating_temperature_c: inputs.cells()[0].temperature_c(),
                        model_nominal_temperature_c: 27.0,
                        integration_method: profile.level(level).unwrap().integration_method(),
                        absolute_current_tolerance_a: profile
                            .level(level)
                            .unwrap()
                            .absolute_tolerance_a(),
                        relative_tolerance: profile.level(level).unwrap().relative_tolerance(),
                        charge_tolerance_c: charge,
                        voltage_tolerance_v: voltage,
                        charge_truncation_tolerance: Some(truncation),
                        transient_iteration_limit: iterations,
                        device_bypass: None,
                        maximum_integration_order: 2,
                        trapezoidal_damping: 0.5,
                        stdout_sha256: Sha256::try_new("a".repeat(64), "synthetic stdout").unwrap(),
                        stderr_sha256: Sha256::try_new("b".repeat(64), "synthetic stderr").unwrap(),
                    };
                    option
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                        .unwrap();
                    option.voltage_tolerance_v *= 2.0;
                    assert!(option
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind)
                        )
                        .is_err());
                    option.voltage_tolerance_v = voltage;
                    option.transient_iteration_limit =
                        if iterations == 1000 { 1_000_000 } else { 1000 };
                    assert!(option
                        .verify_bound_options_for_cell(
                            &inputs,
                            &profile,
                            level,
                            Some(cell),
                            Some(kind)
                        )
                        .is_err());
                }
            }
        }
        assert!(
            process::calibration_iteration_limit_for_invocation(&profile, 0, None, None).is_err()
        );
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            0,
            Some(crate::cell_current::Cell::Clkbuf16),
            Some(CaseKind::HeldOut)
        )
        .is_err());
    }
}

#[test]
fn bounded_recovery_storage_and_failure_publication_do_not_qualify() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let limits = inputs.phase_limits().calibration().for_bounded_recovery();
    assert_eq!(limits.maximum_child_invocations(), 36);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 1800);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_bounded_recovery_storage().unwrap();
    budget.enable_pooled_calibration_window(36).unwrap();
    let mut children = Vec::new();
    for _ in 0..30 {
        children.push(budget.fork_calibration_call().unwrap());
    }
    for child in children {
        budget.join_calibration_call(child).unwrap();
    }
    assert!(budget.reserved_artifact_bytes() <= limits.attempt_byte_cap());
    budget.poison_after_terminal_failure();
    budget
        .reserve_bounded_recovery_publication(&vec![b"{}".to_vec(); 4], b"{}")
        .unwrap();
    assert!(budget
        .reserve_bounded_recovery_publication(&vec![b"{}".to_vec(); 4], b"{}")
        .is_err());
    assert!(budget.admit_launch().is_err());
    for profile in bounded_recovery_profiles() {
        let (issue, review, mut resolver) = records(&inputs, &profile);
        let root = Root::new();
        let mut driver = FailureDriver {
            reserved: 0,
            calls: 0,
        };
        let result = preparation_diagnostic::publish_scope_at_with(
            &inputs,
            &profile,
            &root.0,
            "recovery-synthetic",
            &ready(),
            issue,
            review,
            &mut resolver,
            &mut driver,
            preparation_diagnostic::PreparationScope::BoundedRecovery,
        )
        .unwrap();
        assert!(!result.is_complete());
        let dir = root.0.join("recovery-synthetic");
        let terminal: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("recovery-diagnostic-result.json")).unwrap())
                .unwrap();
        assert_eq!(terminal["outcome"], "RECOVERY_DIAGNOSTIC_BLOCKED");
        assert_eq!(terminal["case_count"], 4);
        assert_eq!(terminal["requested_invocation_count"], 36);
        assert_eq!(
            terminal["approved_contract_sha256"],
            profile.recovery_arm().unwrap().contract_sha256()
        );
        assert_eq!(
            terminal["approved_deck_matrix_sha256"],
            profile.recovery_arm().unwrap().matrix_sha256()
        );
        assert_eq!(
            terminal["bounded_recovery_arm"],
            profile.recovery_arm().unwrap().name()
        );
        for name in [
            "qualification-result.json",
            "summary.json",
            "candidate-model.json",
        ] {
            assert!(!dir.join(name).exists());
        }
    }
}

#[test]
fn bounded_recovery_source_point_settings_preserve_other_cells_and_original_gates() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::Cell;
    let (inputs, _) = fine_grid_pair();
    let original = parse_profile(&bytes(LONG_PREPARATION_EDF_PRECISION), &inputs).unwrap();
    for profile in bounded_recovery_profiles()
        .into_iter()
        .filter(|p| p.recovery_arm().unwrap().source_point())
    {
        let arm = profile.recovery_arm().unwrap();
        let (charge, spacing) = match arm {
            crate::cell_current::recovery::RecoveryArm::MuxChargeHalfClock62p5fs => {
                (4e-22, 6.25e-14)
            }
            crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs => {
                (2e-22, 1.25e-13)
            }
            _ => unreachable!(),
        };
        assert_eq!(
            profile.event_numerical_budgets(),
            original.event_numerical_budgets()
        );
        assert_eq!(
            profile.control_numerical_budgets(),
            original.control_numerical_budgets()
        );
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                let precision = |p: &ReferenceProfile, cell| {
                    process::calibration_precision_for_invocation(p, level, Some(cell), Some(kind))
                        .unwrap()
                        .unwrap()
                };
                let guard = |p: &ReferenceProfile, cell| {
                    process::calibration_breakpoint_guard_for_invocation(p, Some(cell), Some(kind))
                        .unwrap()
                };
                let mux = precision(&profile, Cell::Mux2_2);
                let original_mux = precision(&original, Cell::Mux2_2);
                assert_eq!(mux, (charge, original_mux.1, original_mux.2));
                assert_eq!(
                    guard(&profile, Cell::Mux2_2),
                    guard(&original, Cell::Mux2_2)
                );
                let clock = precision(&profile, Cell::Clkbuf16);
                let original_clock = precision(&original, Cell::Clkbuf16);
                assert_eq!(clock, (4e-20, original_clock.1 * 0.5, original_clock.2));
                assert_eq!(guard(&profile, Cell::Clkbuf16), spacing);
                for cell in [Cell::Inv1, Cell::Nand2_1, Cell::Edfxtp1] {
                    assert_eq!(precision(&profile, cell), precision(&original, cell));
                    assert_eq!(guard(&profile, cell), guard(&original, cell));
                }
                for cell in [Cell::Mux2_2, Cell::Clkbuf16] {
                    assert_eq!(
                        process::calibration_iteration_limit_for_invocation(
                            &profile,
                            0,
                            Some(cell),
                            Some(kind)
                        )
                        .unwrap(),
                        Some(1_000_000)
                    );
                }
            }
        }
    }
}

const SOURCE_POINT_CALIBRATION: &str = "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-source-point-provisional.json";

#[test]
fn source_point_qualification_promotion_preserves_decks_and_exact_boundaries() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_promotion(
        SOURCE_POINT_CALIBRATION,
        "mux-charge-half-clock-62p5fs",
        "fixtures/cell-current/source-point-qualification-conditions.json",
    );
}

#[test]
fn source_point_qualification_keeps_all_failure_records_and_resource_caps() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_publication(
        SOURCE_POINT_CALIBRATION,
        preparation_diagnostic::SOURCE_POINT_INVENTORY_SHA256,
        6210,
    );
}

const SOURCE_POINT_QUARTER_CALIBRATION: &str = "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-source-point-quarter-provisional.json";

#[test]
fn source_point_quarter_qualification_never_retries_a_numerically_failed_duplicate() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(SOURCE_POINT_QUARTER_CALIBRATION), &inputs).unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission = NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let root = Root::new();
    let attempt =
        evidence::new_attempt_creating_root(&root.0, "quarter-qualification-no-retry").unwrap();
    let cases = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]
    .map(|kind| preparation_diagnostic::five_case_probe_cases(&inputs, kind).unwrap());
    let mut requests = Vec::new();
    for index in 0..5 {
        for role in &cases {
            for level in 0..3 {
                requests.push(CalibrationRequest {
                    ordinal: requests.len(),
                    case: &role[index],
                    level,
                });
            }
        }
    }
    let mut driver = QueueFake {
        ordinal: 0,
        cancel: Arc::new(AtomicBool::new(false)),
        active: Arc::new(0.into()),
        peak: Arc::new(0.into()),
        finished: Arc::new(0.into()),
        numerical: None,
    };
    let limits = inputs
        .phase_limits()
        .calibration()
        .for_source_point_quarter_qualification();
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_source_point_qualification_storage().unwrap();
    budget.enable_pooled_calibration_window(45).unwrap();
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let responses = coordinator.pooled_references(&requests, &mut budget);
    drop(coordinator);
    assert_eq!(responses.len(), 45);
    assert_eq!(budget.launch_count(), 39);
    assert_eq!(budget.spawned_child_count(), 39);
    assert_eq!(driver.finished.load(Ordering::SeqCst), 39);
    assert_eq!(
        responses
            .iter()
            .filter(|r| r.numerical_evidence.is_some())
            .count(),
        39
    );
    assert_eq!(
        responses
            .iter()
            .filter(|r| r.numerical_evidence.is_none())
            .count(),
        6
    );
    assert!(responses.iter().all(|r| r.result.is_err()));
    assert!(budget.is_poisoned());
    assert!(budget.fork_calibration_call().is_err());
}

#[test]
fn source_point_quarter_qualification_never_retries_a_failed_source_in_a_later_window() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(SOURCE_POINT_QUARTER_CALIBRATION), &inputs).unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission = NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let root = Root::new();
    let attempt =
        evidence::new_attempt_creating_root(&root.0, "quarter-cross-window-no-retry").unwrap();
    let cases = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]
    .map(|kind| {
        preparation_diagnostic::source_point_qualification_cases(&inputs, &profile, kind).unwrap()
    });
    // NAND2 event 3's initial control recurs as event 5's final control.
    // The first window contains only one occurrence of each failed deck.
    assert_eq!(cases[1][17].id().event().get(), 3);
    assert_eq!(cases[2][27].id().event().get(), 5);
    let mut requests = Vec::new();
    for role in &cases[..2] {
        for level in 0..3 {
            requests.push(CalibrationRequest {
                ordinal: requests.len() + 1,
                case: &role[17],
                level,
            });
        }
    }
    let later = [CalibrationRequest {
        ordinal: 7,
        case: &cases[2][27],
        level: 0,
    }];
    let deck_hash = |r: &CalibrationRequest<'_>| {
        render_checked_deck(&inputs, &profile, r.case, r.level)
            .unwrap()
            .into_invocation()
            .deck_sha256()
            .as_str()
            .to_owned()
    };
    assert_eq!(
        requests
            .iter()
            .map(deck_hash)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        6
    );
    assert_eq!(deck_hash(&requests[3]), deck_hash(&later[0]));
    let mut driver = QueueFake {
        ordinal: 0,
        cancel: Arc::new(AtomicBool::new(false)),
        active: Arc::new(0.into()),
        peak: Arc::new(0.into()),
        finished: Arc::new(0.into()),
        numerical: None,
    };
    let limits = inputs
        .phase_limits()
        .calibration()
        .for_source_point_quarter_qualification();
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_source_point_qualification_storage().unwrap();
    budget.enable_pooled_calibration_window(6).unwrap();
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let first = coordinator.pooled_references(&requests, &mut budget);
    assert_eq!(first.len(), 6);
    assert!(first
        .iter()
        .all(|r| r.result.is_err() && r.numerical_evidence.is_some()));
    assert_eq!(budget.launch_count(), 6);
    assert!(budget.is_poisoned());
    let second = coordinator.pooled_references(&later, &mut budget);
    assert!(second
        .iter()
        .all(|r| r.result.is_err() && r.numerical_evidence.is_none()));
    assert_eq!(budget.launch_count(), 6);
    assert_eq!(budget.spawned_child_count(), 6);
    drop(coordinator);
    assert_eq!(driver.finished.load(Ordering::SeqCst), 6);
}

fn check_source_point_promotion(profile_path: &str, arm: &str, inventory_path: &str) {
    let (inputs, _) = fine_grid_pair();
    let promoted_bytes = bytes(profile_path);
    let promoted = parse_profile(&promoted_bytes, &inputs).unwrap();
    let diagnostic_bytes = bytes(&format!(
        "fixtures/cell-current/reference-profile-r2-bounded-recovery-{arm}.json"
    ));
    let diagnostic = parse_profile(&diagnostic_bytes, &inputs).unwrap();
    let mut expected: serde_json::Value = serde_json::from_slice(&diagnostic_bytes).unwrap();
    let marker = expected
        .as_object_mut()
        .unwrap()
        .remove("source_point_recovery_arm")
        .unwrap();
    expected["source_point_calibration_arm"] = marker;
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&promoted_bytes).unwrap(),
        expected
    );
    assert!(promoted.source_point_calibration() && promoted.long_preparation_calibration());
    assert!(promoted.recovery_arm().is_none());
    assert_eq!(
        promoted.source_point_settings(),
        diagnostic.source_point_settings()
    );
    let (issue, review, _) = records(&inputs, &promoted);
    let (_, old_review, _) = records(&inputs, &diagnostic);
    let other_path = if arm == "mux-charge-half-clock-62p5fs" {
        SOURCE_POINT_QUARTER_CALIBRATION
    } else {
        SOURCE_POINT_CALIBRATION
    };
    let other = parse_profile(&bytes(other_path), &inputs).unwrap();
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &other,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());

    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &diagnostic,
        issue.clone(),
        &old_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_bounded_recovery(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
        &inputs,
        &promoted,
        issue,
        &review,
        &ready()
    )
    .is_err());
    let restored = String::from_utf8(promoted_bytes.clone())
        .unwrap()
        .replace("source_point_calibration_arm", "source_point_recovery_arm");
    assert_eq!(restored.as_bytes(), diagnostic_bytes);
    assert!(!parse_profile(restored.as_bytes(), &inputs)
        .unwrap()
        .source_point_calibration());
    for changed in [
        String::from_utf8(promoted_bytes.clone()).unwrap().replace(
            "source_point_calibration_arm",
            "unrecognized_source_point_arm",
        ),
        String::from_utf8(promoted_bytes.clone())
            .unwrap()
            .replace(arm, "unapproved-source-point-arm"),
    ] {
        assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    }
    let frozen: serde_json::Value = serde_json::from_slice(&bytes(inventory_path)).unwrap();
    let mut distinct = std::collections::BTreeSet::new();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let selected =
            preparation_diagnostic::source_point_qualification_cases(&inputs, &promoted, kind)
                .unwrap();
        assert_eq!(selected.len(), 690);
        let actual: Vec<_> = selected
            .iter()
            .map(|case| {
                (
                    case.id().event().get(),
                    case.id().slew_index(),
                    case.id().load_index(),
                )
            })
            .collect();
        assert_eq!(serde_json::to_value(actual).unwrap(), frozen["conditions"]);
        for case in selected {
            for level in 0..3 {
                distinct.insert(
                    render_checked_deck(&inputs, &promoted, &case, level)
                        .unwrap()
                        .bytes()
                        .to_vec(),
                );
                assert_eq!(
                    render_checked_deck(&inputs, &promoted, &case, level)
                        .unwrap()
                        .bytes(),
                    render_checked_deck(&inputs, &diagnostic, &case, level)
                        .unwrap()
                        .bytes()
                );
            }
        }
    }
    assert_eq!(distinct.len(), 2592);
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &diagnostic,
        CaseKind::Calibration
    )
    .is_err());
    let probe = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-five-case-probe.json"),
        &inputs,
    )
    .unwrap();
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &probe,
        CaseKind::Calibration
    )
    .is_err());
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::HeldOut
    )
    .is_err());
}

#[test]
fn source_point_quarter_qualification_promotion_preserves_decks_and_exact_boundaries() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_promotion(
        SOURCE_POINT_QUARTER_CALIBRATION,
        "mux-charge-quarter-clock-125fs",
        "fixtures/cell-current/source-point-quarter-qualification-conditions.json",
    );
}

fn check_source_point_publication(profile_path: &str, inventory_hash: &str, fresh_cap: u64) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(profile_path), &inputs).unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        "quarter-qualification-synthetic",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::SourcePointQualification,
    )
    .unwrap();
    assert!(!result.is_complete());
    assert_eq!((driver.reserved, driver.calls), (1, 0));
    let directory = root.0.join("quarter-qualification-synthetic");
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(directory.join("qualification-result.json")).unwrap())
            .unwrap();
    assert_eq!(terminal["outcome"], "QUALIFICATION_BLOCKED");
    assert_eq!(terminal["case_count"], 690);
    assert_eq!(terminal["requested_invocation_count"], 6210);
    assert_eq!(terminal["launched_invocation_count"], 0);
    assert_eq!(terminal["qualification_inventory_sha256"], inventory_hash);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        690
    );
    let mut ordinals = Vec::new();
    for (path, hash) in terminal["case_artifact_sha256"].as_object().unwrap() {
        let data = fs::read(directory.join(path)).unwrap();
        assert_eq!(
            hash.as_str().unwrap(),
            format!("{:x}", DigestSha256::digest(&data))
        );
        let report: serde_json::Value = serde_json::from_slice(&data).unwrap();
        ordinals.extend(
            report["invocations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["ordinal"].as_u64().unwrap()),
        );
    }
    ordinals.sort_unstable();
    assert_eq!(ordinals, (0..6210).collect::<Vec<_>>());
    assert!(!directory.join("summary.json").exists());
    assert!(!directory.join("candidate-model.json").exists());
    let limits = if fresh_cap == 2592 {
        inputs
            .phase_limits()
            .calibration()
            .for_source_point_quarter_qualification()
    } else {
        inputs
            .phase_limits()
            .calibration()
            .for_source_point_qualification()
    };
    assert_eq!(limits.maximum_child_invocations(), fresh_cap);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 21600);
    assert_eq!(limits.attempt_byte_cap(), 256 * 1024 * 1024 * 1024);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    let reports = vec![b"{}".to_vec(); 690];
    let mut budget = AttemptBudget::try_new(&limits).unwrap();
    budget.enable_source_point_qualification_storage().unwrap();
    budget.poison_after_terminal_failure();
    budget
        .reserve_source_point_qualification_publication(&reports, b"{}")
        .unwrap();
    assert!(budget
        .reserve_source_point_qualification_publication(&reports, b"{}")
        .is_err());
    assert!(budget.admit_launch().is_err());
    for bad_reports in [vec![b"{}".to_vec(); 686], {
        let mut rows = reports.clone();
        rows[0] = vec![0; 1024 * 1024 + 1];
        rows
    }] {
        let mut budget = AttemptBudget::try_new(&limits).unwrap();
        budget.enable_source_point_qualification_storage().unwrap();
        assert!(budget
            .reserve_source_point_qualification_publication(&bad_reports, b"{}")
            .is_err());
    }
}

#[test]
fn source_point_quarter_qualification_keeps_all_failure_records_and_resource_caps() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_publication(
        SOURCE_POINT_QUARTER_CALIBRATION,
        preparation_diagnostic::SOURCE_POINT_QUARTER_INVENTORY_SHA256,
        2592,
    );
}

fn full51_precision_pair(half: bool) -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let name = if half {
        "fixtures/cell-current/reference-profile-r2-full51-precision-voltage-half.json"
    } else {
        "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-source-point-quarter-provisional.json"
    };
    let profile = parse_profile(&bytes(name), &inputs).unwrap();
    (inputs, profile)
}

#[test]
fn full51_precision_exact_decks_tolerances_and_narrow_admission() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, baseline) = full51_precision_pair(false);
    let (_, half) = full51_precision_pair(true);
    for profile in [&baseline, &half] {
        crate::cell_current::full51_precision::verify_decks(&inputs, profile).unwrap();
        let (issue, review, _) = records(&inputs, profile);
        NativeAttemptAdmission::try_new_full51_precision(
            &inputs,
            profile,
            issue.clone(),
            &review,
            &ready(),
        )
        .unwrap();
        assert!(crate::cell_current::full51_precision::cases(&inputs, CaseKind::HeldOut).is_err());
        if profile == &half {
            assert!(NativeAttemptAdmission::try_new_calibration(
                &inputs,
                profile,
                issue.clone(),
                &review,
                &ready()
            )
            .is_err());
            assert!(NativeAttemptAdmission::try_new_source_point_qualification(
                &inputs,
                profile,
                issue.clone(),
                &review,
                &ready()
            )
            .is_err());
            assert!(NativeAttemptAdmission::try_new_preparation_qualification(
                &inputs,
                profile,
                issue.clone(),
                &review,
                &ready()
            )
            .is_err());
            assert!(NativeAttemptAdmission::try_new_preparation_precision_probe(
                &inputs,
                profile,
                issue.clone(),
                &review,
                &ready()
            )
            .is_err());
            assert!(NativeAttemptAdmission::try_new_five_case_probe(
                &inputs,
                profile,
                issue,
                &review,
                &ready()
            )
            .is_err());
        }
    }
    for cell in crate::cell_current::Cell::ALL {
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                let a = process::calibration_precision_for_invocation(
                    &baseline,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                let b = process::calibration_precision_for_invocation(
                    &half,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                assert_eq!(b, (a.0, a.1 * 0.5, a.2));
            }
        }
    }
    let mut padded =
        bytes("fixtures/cell-current/reference-profile-r2-full51-precision-voltage-half.json");
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
    let changed = String::from_utf8(bytes(
        "fixtures/cell-current/reference-profile-r2-full51-precision-voltage-half.json",
    ))
    .unwrap()
    .replace(
        "\"full51_precision_diagnostic_arm\":\"voltage-half\"",
        "\"full51_precision_diagnostic_arm\":\"baseline\"",
    );
    assert!(parse_profile(changed.as_bytes(), &inputs).is_err());
    let (_, wrong) = fine_grid_pair();
    let (issue, review, _) = records(&inputs, &wrong);
    assert!(NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &wrong,
        issue,
        &review,
        &ready()
    )
    .is_err());
}

#[test]
fn full51_precision_failed_publication_keeps_caps_and_fixed_labels() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = full51_precision_pair(true);
    let limits = inputs.phase_limits().calibration().for_full51_precision();
    assert_eq!(limits.maximum_child_invocations(), 45);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 1800);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
    assert_eq!(limits.raw_byte_cap(), 32 * 1024 * 1024);
    let root = Root::new();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        "unapproved-label",
        &ready(),
        issue.clone(),
        review.clone(),
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let label = profile.full51_precision_arm().unwrap().label();
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        label,
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision,
    )
    .unwrap();
    assert!(!result.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(root.0.join(label).join("full51-precision-result.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["outcome"], "FULL51_PRECISION_BLOCKED");
    assert_eq!(terminal["requested_invocation_count"], 45);
    assert_eq!(terminal["case_count"], 5);
    assert_eq!(terminal["expected_distinct_decks"], 45);
    assert_eq!(terminal["resources"]["terminal_byte_cap"], 8 * 1024 * 1024);
    assert!(terminal.get("library").is_none());
}

#[cfg(unix)]
#[test]
fn full51_baseline_reader_requires_all_records_and_refuses_a_symlink() {
    let root = Root::new();
    let label = crate::cell_current::full51_precision::Arm::Baseline.label();
    let attempt = evidence::new_attempt(&root.0, label).unwrap();
    attempt
        .write_new(Path::new("full51-precision-result.json"), b"{}")
        .unwrap();
    let opened = evidence::open_existing_attempt(&root.0, label).unwrap();
    assert!(opened.read_full51_baseline_evidence().is_err());
    attempt
        .write_new(Path::new("full51-baseline-strict-replay.jsonl"), b"{}\n")
        .unwrap();
    attempt
        .write_new(Path::new("full51-baseline-verified.json"), b"{}")
        .unwrap();
    assert_eq!(
        opened.read_full51_baseline_evidence().unwrap(),
        [b"{}".to_vec(), b"{}\n".to_vec(), b"{}".to_vec()]
    );
    let record = root.0.join(label).join("full51-baseline-verified.json");
    fs::remove_file(&record).unwrap();
    std::os::unix::fs::symlink("full51-precision-result.json", &record).unwrap();
    assert!(opened.read_full51_baseline_evidence().is_err());
}

#[test]
fn full51_precision_completes_both_batches_after_numerical_failures() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    for selection in 0..24 {
        let (inputs, profile) = if selection == 23 {
            full51_clock_three_eighth_no_bypass_grid_pair()
        } else if selection == 22 {
            full51_clock_half_no_bypass_grid_pair()
        } else if selection == 21 {
            full51_clock_middle_trapezoidal_grid_pair()
        } else if selection == 20 {
            full51_clock_switching_trapezoidal_grid_pair()
        } else if selection == 19 {
            full51_clock_level_200k_grid_pair()
        } else if selection == 18 {
            full51_clock_level_iteration_grid_pair()
        } else if selection == 17 {
            full51_clock_bypass_750k_grid_pair()
        } else if selection == 16 {
            full51_clock_bypass_500k_grid_pair()
        } else if selection == 15 {
            full51_clock_bypass_200k_grid_pair()
        } else if selection == 14 {
            full51_clock_bypass_iteration_grid_pair()
        } else if selection == 13 {
            full51_clock_no_bypass_grid_pair()
        } else if selection == 12 {
            full51_clock_iteration_grid_pair()
        } else if selection == 11 {
            full51_clock_euler_grid_pair()
        } else if selection == 10 {
            full51_clock_first_order_grid_pair()
        } else if selection == 9 {
            full51_clock_charge_grid_pair()
        } else if selection == 8 {
            full51_clock_quarter_grid_pair()
        } else if selection == 7 {
            full51_clock_balance_pair()
        } else if selection == 6 {
            full51_clock_truncation_pair()
        } else if selection == 5 {
            full51_cell_truncation_pair()
        } else if selection == 4 {
            full51_truncation_pair()
        } else if selection < 2 {
            full51_precision_pair(selection == 1)
        } else {
            full51_relative_pair(selection == 3)
        };
        let (issue, review, mut resolver) = records(&inputs, &profile);
        let admission = NativeAttemptAdmission::try_new_full51_precision(
            &inputs,
            &profile,
            issue.clone(),
            &review,
            &ready(),
        )
        .unwrap();
        assert!(admission.is_full51_precision());
        if selection == 0 {
            let qualification = NativeAttemptAdmission::try_new_source_point_qualification(
                &inputs,
                &profile,
                issue,
                &review,
                &ready(),
            )
            .unwrap();
            assert!(!qualification.is_full51_precision());
        }
        let root = Root::new();
        let attempt =
            evidence::new_attempt_creating_root(&root.0, "full51-numerical-batches").unwrap();
        let cases = [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ]
        .map(|kind| {
            crate::cell_current::full51_precision::cases_for_arm(
                &inputs,
                kind,
                profile.full51_precision_arm().unwrap(),
            )
            .unwrap()
        });
        let mut requests = Vec::new();
        for index in 0..cases[0].len() {
            for role in &cases {
                for level in 0..3 {
                    requests.push(CalibrationRequest {
                        ordinal: requests.len(),
                        case: &role[index],
                        level,
                    });
                }
            }
        }
        let mut driver = QueueFake {
            ordinal: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            active: Arc::new(0.into()),
            peak: Arc::new(0.into()),
            finished: Arc::new(0.into()),
            numerical: None,
        };
        let limits = if selection >= 8 {
            inputs.phase_limits().calibration().for_clock_quarter_grid()
        } else if selection == 7 {
            inputs.phase_limits().calibration().for_clock_balance()
        } else if selection == 6 {
            inputs.phase_limits().calibration().for_clock_truncation()
        } else {
            inputs.phase_limits().calibration().for_full51_precision()
        };
        let mut budget = AttemptBudget::try_new(&limits).unwrap();
        if selection >= 8 {
            budget.enable_clock_quarter_grid_storage().unwrap();
        } else if selection == 7 {
            budget.enable_clock_balance_storage().unwrap();
        } else if selection == 6 {
            budget.enable_clock_truncation_storage().unwrap();
        } else {
            budget.enable_five_case_probe_storage().unwrap();
        }
        budget.enable_pooled_calibration_window(72).unwrap();
        let mut coordinator = NativeCoordinator {
            inputs: &inputs,
            profile: &profile,
            admission: &admission,
            review: &review,
            resolver: &mut resolver,
            driver: &mut driver,
            attempt: &attempt,
            code_identity_failed: false,
            reuse_sources: HashMap::new(),
            failed_sources: HashMap::new(),
            retired: RetiredRaws::default(),
            fail_worker_spawn_at: None,
        };
        let mut returned = 0;
        for batch in requests.chunks(36) {
            let responses = coordinator.reference_batch(batch, &mut budget);
            assert_eq!(responses.len(), batch.len());
            assert!(
                responses.iter().all(|r| r.result.is_err()
                    && r.numerical_evidence.is_some()
                    && r.reused_from.is_none()),
                "selection {selection}: {:?}",
                responses
                    .iter()
                    .filter(|r| r.numerical_evidence.is_none() || r.reused_from.is_some())
                    .take(3)
                    .map(|r| (
                        r.result.as_ref().err().map(ToString::to_string),
                        r.numerical_evidence.is_some(),
                        &r.reused_from
                    ))
                    .collect::<Vec<_>>()
            );
            assert!(!budget.is_poisoned());
            returned += responses.len();
        }
        drop(coordinator);
        let count = match selection {
            8.. => 909,
            7 => 63,
            6 => 54,
            _ => 45,
        };
        assert_eq!(returned, count);
        assert_eq!(budget.launch_count(), count as u64);
        assert_eq!(budget.spawned_child_count(), count as u64);
        assert_eq!(driver.finished.load(Ordering::SeqCst), count);
        assert_eq!(driver.peak.load(Ordering::SeqCst), 4);
    }
}

fn full51_clock_truncation_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(
            "fixtures/cell-current/reference-profile-r2-full51-clock-truncation-three-quarter.json",
        ),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn full51_clock_truncation_exact_six_case_recipe_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_truncation_pair();
    let (_, previous) = full51_cell_truncation_pair();
    let arm = Arm::ClockTruncationThreeQuarter;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 6);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if case.id().event().get() == 34 {
                    changed += 1;
                    before.text().replacen(
                        "trtol=5.00000000000000000e-1",
                        "trtol=7.50000000000000000e-1",
                        1,
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 27);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockTruncation,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 6);
    assert_eq!(terminal["requested_invocation_count"], 54);
    assert_eq!(terminal["expected_distinct_decks"], 48);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        6
    );
    let limits = inputs.phase_limits().calibration().for_clock_truncation();
    assert_eq!(limits.maximum_child_invocations(), 54);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 1800);
    assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
}

fn full51_clock_balance_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(
            "fixtures/cell-current/reference-profile-r2-full51-clock-truncation-five-eighth.json",
        ),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn full51_clock_balance_exact_seven_case_recipe_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_balance_pair();
    let (_, previous) = full51_clock_truncation_pair();
    let arm = Arm::ClockTruncationFiveEighth;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 7);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if case.id().event().get() == 34 {
                    changed += 1;
                    before.text().replacen(
                        "trtol=7.50000000000000000e-1",
                        "trtol=6.25000000000000000e-1",
                        1,
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 36);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockBalance,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 7);
    assert_eq!(terminal["requested_invocation_count"], 63);
    assert_eq!(terminal["expected_distinct_decks"], 57);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        7
    );
    let limits = inputs.phase_limits().calibration().for_clock_balance();
    assert_eq!(limits.maximum_child_invocations(), 63);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 1800);
    assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
}

fn full51_relative_pair(three_quarter: bool) -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(if three_quarter {
            "fixtures/cell-current/reference-profile-r2-full51-relative-three-quarter.json"
        } else {
            "fixtures/cell-current/reference-profile-r2-full51-relative-half.json"
        }),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn full51_relative_exact_decks_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    assert_full51_relative_exact_decks_and_closed_scope(0);
}

#[test]
fn full51_relative_three_quarter_exact_decks_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    assert_full51_relative_exact_decks_and_closed_scope(1);
}

fn full51_truncation_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-truncation-half.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

fn full51_cell_truncation_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-cell-truncation-half.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn full51_cell_truncation_half_exact_decks_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = full51_cell_truncation_pair();
    let (_, previous) = full51_relative_pair(true);
    let matrix: Vec<serde_json::Value> = serde_json::from_slice(&bytes(
        "fixtures/cell-current/full51-cell-truncation-half-deck-matrix.json",
    ))
    .unwrap();
    let mut ordinal = 0;
    let mut changed = 0;
    for index in 0..5 {
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let cases = crate::cell_current::full51_precision::cases(&inputs, kind).unwrap();
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &cases[index], level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &cases[index], level).unwrap();
                let tightened = matches!(cases[index].id().event().get(), 34 | 47 | 71);
                let expected = if tightened {
                    changed += 1;
                    before.text().replacen(
                        "trtol=1.00000000000000000e0",
                        "trtol=5.00000000000000000e-1",
                        1,
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    matrix[ordinal]["source_candidate_deck_sha256"],
                    serde_json::json!(before.clone().into_invocation().deck_sha256().as_str())
                );
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
                ordinal += 1;
            }
        }
    }
    assert_eq!((ordinal, changed), (45, 36));
    assert_full51_relative_exact_decks_and_closed_scope(3);
}

#[test]
fn full51_truncation_half_exact_decks_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    assert_full51_relative_exact_decks_and_closed_scope(2);
    assert!(
        crate::cell_current::full51_precision::verify_retained_truncation_baseline(&[
            b"{}".to_vec(),
            Vec::new(),
            b"{}".to_vec()
        ])
        .is_err()
    );
}

fn assert_full51_relative_exact_decks_and_closed_scope(selection: u8) {
    let three_quarter = selection == 1;
    let truncation = selection == 2;
    let cell_truncation = selection == 3;
    let (inputs, relative) = if cell_truncation {
        full51_cell_truncation_pair()
    } else if truncation {
        full51_truncation_pair()
    } else {
        full51_relative_pair(three_quarter)
    };
    let (_, baseline) = full51_precision_pair(false);
    crate::cell_current::full51_precision::verify_decks(&inputs, &relative).unwrap();
    let (issue, review, _) = records(&inputs, &relative);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &relative,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &relative,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &relative,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_preparation_qualification(
        &inputs,
        &relative,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &relative,
        issue,
        &review,
        &ready()
    )
    .is_err());
    for cell in crate::cell_current::Cell::ALL {
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for level in 0..3 {
                let original = process::calibration_precision_for_invocation(
                    &baseline,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                let actual = process::calibration_precision_for_invocation(
                    &relative,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                assert_eq!(
                    actual,
                    (
                        original.0,
                        original.1,
                        if truncation
                            || (cell_truncation
                                && matches!(
                                    cell,
                                    crate::cell_current::Cell::Clkbuf16
                                        | crate::cell_current::Cell::Edfxtp1
                                ))
                        {
                            0.5
                        } else {
                            original.2
                        }
                    )
                );
            }
        }
    }
    let mut expected: serde_json::Value = serde_json::from_slice(&bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-source-point-quarter-provisional.json")).unwrap();
    expected
        .as_object_mut()
        .unwrap()
        .remove("source_point_calibration_arm");
    let (marker, tolerance, profile_file, matrix_file) = if cell_truncation {
        (
            "cell-truncation-half",
            7.5e-7,
            "fixtures/cell-current/reference-profile-r2-full51-cell-truncation-half.json",
            "fixtures/cell-current/full51-cell-truncation-half-deck-matrix.json",
        )
    } else if truncation {
        (
            "truncation-half",
            7.5e-7,
            "fixtures/cell-current/reference-profile-r2-full51-truncation-half.json",
            "fixtures/cell-current/full51-truncation-half-deck-matrix.json",
        )
    } else if three_quarter {
        (
            "relative-three-quarter",
            7.5e-7,
            "fixtures/cell-current/reference-profile-r2-full51-relative-three-quarter.json",
            "fixtures/cell-current/full51-relative-three-quarter-deck-matrix.json",
        )
    } else {
        (
            "relative-half",
            5e-7,
            "fixtures/cell-current/reference-profile-r2-full51-relative-half.json",
            "fixtures/cell-current/full51-relative-deck-matrix.json",
        )
    };
    expected["full51_precision_diagnostic_arm"] = serde_json::json!(marker);
    for level in expected["levels"].as_array_mut().unwrap() {
        level["relative_tolerance"] = serde_json::json!(tolerance);
    }
    let actual: serde_json::Value = serde_json::from_slice(&bytes(profile_file)).unwrap();
    assert_eq!(actual, expected);
    let matrix: Vec<serde_json::Value> = serde_json::from_slice(&bytes(matrix_file)).unwrap();
    assert_eq!(matrix.len(), 45);
    assert!(matrix
        .iter()
        .all(|row| row[if truncation || cell_truncation {
            "relative_tolerance"
        } else {
            "relative_tolerance_override"
        }] == serde_json::json!(tolerance)));
    if truncation {
        assert!(bytes(profile_file).len() < 4 * 1024 * 1024);
        assert!(matrix
            .iter()
            .all(|row| row["truncation_error_factor"] == serde_json::json!(0.5)));
    }
    if cell_truncation {
        assert!(bytes(profile_file).len() < 4 * 1024 * 1024);
        assert!(matrix.iter().all(|row| row["truncation_error_factor"]
            == serde_json::json!(if matches!(row["event"].as_u64(), Some(34 | 47 | 71)) {
                0.5
            } else {
                1.0
            })));
    }
    if three_quarter {
        let mut changed = bytes(profile_file);
        assert_eq!(
            changed.len(),
            crate::cell_current::full51_precision::RELATIVE_THREE_QUARTER_PROFILE_BYTES
        );
        changed[1] = b' ';
        assert!(parse_profile(&changed, &inputs).is_err());
        assert!(parse_profile(&vec![b' '; 4 * 1024 * 1024 + 1], &inputs).is_err());
    }
    let mut padded = bytes(profile_file);
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
    assert!(
        crate::cell_current::full51_precision::verify_retained_baseline(b"{}", b"", b"{}").is_err()
    );
}

#[test]
#[ignore = "requires closed hash-bound r2-2 baseline; no simulator calls"]
fn full51_relative_retained_baseline_matches_actual_closed_bytes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("native-full51-precision-replacement-build/scratch/cell-current");
    let baseline = evidence::open_existing_attempt(
        &root,
        crate::cell_current::full51_precision::Arm::Baseline.label(),
    )
    .unwrap();
    let [terminal, replay, confirmation] = baseline.read_full51_baseline_evidence().unwrap();
    crate::cell_current::full51_precision::verify_retained_baseline(
        &terminal,
        &replay,
        &confirmation,
    )
    .unwrap();
}

#[test]
#[ignore = "requires the actual closed three-of-five comparison; no simulator calls"]
fn full51_truncation_retained_baseline_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records = evidence::read_full51_truncation_baseline(repository).unwrap();
    crate::cell_current::full51_precision::verify_retained_truncation_baseline(&records).unwrap();
    for index in 0..3 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_retained_truncation_baseline(&changed)
                .is_err()
        );
    }
}

#[cfg(unix)]
#[test]
fn full51_truncation_baseline_reader_requires_original_marker_and_regular_records() {
    let root = Root::new();
    assert!(evidence::read_full51_truncation_baseline(&root.0).is_err());
    let label = crate::cell_current::full51_precision::Arm::RelativeThreeQuarter.label();
    let attempt_root = root
        .0
        .join(".worktrees/native-full51-relative-three-quarter-build/scratch/cell-current");
    fs::create_dir_all(&attempt_root).unwrap();
    let attempt = evidence::new_attempt(&attempt_root, label).unwrap();
    attempt
        .write_new(Path::new("full51-precision-result.json"), b"{}")
        .unwrap();
    let operator = root
        .0
        .join("target/full51-relative-three-quarter-preparation-20261014")
        .join(label);
    fs::create_dir_all(&operator).unwrap();
    fs::write(operator.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_full51_truncation_baseline(&root.0).is_err());
    fs::write(operator.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_full51_truncation_baseline(&root.0).unwrap();
    assert_eq!(records, [b"{}".to_vec(), b"{}\n".to_vec(), b"{}".to_vec()]);
    assert!(
        crate::cell_current::full51_precision::verify_retained_truncation_baseline(&records)
            .is_err()
    );
    fs::remove_file(operator.join("strict-replay-verification.json")).unwrap();
    std::os::unix::fs::symlink(
        "strict-replay.jsonl",
        operator.join("strict-replay-verification.json"),
    )
    .unwrap();
    assert!(evidence::read_full51_truncation_baseline(&root.0).is_err());
}

const CELL_TRUNCATION_CALIBRATION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-cell-truncation-provisional.json";

#[test]
fn cell_truncation_calibration_promotes_exact_recipe_and_preserves_inventory() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, probe) = full51_cell_truncation_pair();
    let promoted = parse_profile(&bytes(CELL_TRUNCATION_CALIBRATION), &inputs).unwrap();
    assert!(promoted.cell_truncation_calibration());
    assert!(promoted.full51_precision_arm().is_none());
    let mut expected: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-full51-cell-truncation-half.json",
    ))
    .unwrap();
    expected
        .as_object_mut()
        .unwrap()
        .remove("full51_precision_diagnostic_arm");
    expected["source_point_calibration_arm"] = serde_json::json!("mux-charge-quarter-clock-125fs");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&bytes(CELL_TRUNCATION_CALIBRATION)).unwrap()
    );
    assert!(bytes(CELL_TRUNCATION_CALIBRATION).len() < 4 * 1024 * 1024);
    let (issue, review, _) = records(&inputs, &promoted);
    NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &promoted,
        issue,
        &review,
        &ready()
    )
    .is_err());
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::HeldOut
    )
    .is_err());
    let mut inventory: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/source-point-quarter-qualification-conditions.json",
    ))
    .unwrap();
    inventory["profile_sha256"] = serde_json::json!(promoted.profile_sha256().as_str());
    assert_eq!(
        inventory,
        serde_json::from_slice::<serde_json::Value>(&bytes(
            "fixtures/cell-current/cell-truncation-qualification-conditions.json",
        ))
        .unwrap()
    );
    let qualification = preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::Calibration,
    )
    .unwrap();
    let coordinates: std::collections::BTreeSet<_> = qualification
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    assert_eq!(coordinates.len(), 690);
    let mut all = std::collections::BTreeSet::new();
    let mut subset = std::collections::BTreeSet::new();
    let mut count = 0;
    let mut subset_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let selected = coordinates.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ));
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &probe, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &promoted, &case, level).unwrap();
                assert_eq!(before.bytes(), after.bytes());
                let hash = after.into_invocation().deck_sha256().as_str().to_owned();
                all.insert(hash.clone());
                count += 1;
                if selected {
                    subset.insert(hash);
                    subset_count += 1;
                }
            }
        }
    }
    assert_eq!(
        (count, all.len(), subset_count, subset.len()),
        (37044, 13020, 6210, 2592)
    );
    let mut padded = bytes(CELL_TRUNCATION_CALIBRATION);
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
}

#[test]
fn cell_truncation_calibration_failure_preserves_caps_and_all_records() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_publication(
        CELL_TRUNCATION_CALIBRATION,
        "bf94cdae1fb291964b68518598d83bf9039d203c77f078950270c3a8226433bc",
        2592,
    );
}

#[cfg(unix)]
#[test]
fn cell_truncation_calibration_prerequisite_reader_refuses_missing_and_symlinked_records() {
    let root = Root::new();
    assert!(evidence::read_cell_truncation_prerequisite(&root.0).is_err());
    let label = "full51-cell-truncation-half-20261014-r2-1";
    let attempt_root = root
        .0
        .join(".worktrees/native-full51-cell-truncation-half-build/scratch/cell-current");
    fs::create_dir_all(&attempt_root).unwrap();
    let attempt = evidence::new_attempt(&attempt_root, label).unwrap();
    attempt
        .write_new(Path::new("full51-precision-result.json"), b"{}")
        .unwrap();
    let operator = root
        .0
        .join("target/full51-cell-truncation-half-preparation-20261014")
        .join(label);
    fs::create_dir_all(&operator).unwrap();
    fs::write(operator.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_cell_truncation_prerequisite(&root.0).is_err());
    fs::write(operator.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_cell_truncation_prerequisite(&root.0).unwrap();
    assert_eq!(records, [b"{}".to_vec(), b"{}\n".to_vec(), b"{}".to_vec()]);
    assert!(
        crate::cell_current::full51_precision::verify_cell_truncation_prerequisite(&records)
            .is_err()
    );
    fs::remove_file(operator.join("strict-replay-verification.json")).unwrap();
    std::os::unix::fs::symlink(
        "strict-replay.jsonl",
        operator.join("strict-replay-verification.json"),
    )
    .unwrap();
    assert!(evidence::read_cell_truncation_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "requires the actual closed five-pass predecessor; no simulator calls"]
fn cell_truncation_calibration_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records = evidence::read_cell_truncation_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_cell_truncation_prerequisite(&records).unwrap();
    for index in 0..3 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_cell_truncation_prerequisite(&changed)
                .is_err()
        );
    }
}

const CLOCK_TRUNCATION_CALIBRATION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clock-truncation-provisional.json";

#[test]
fn clock_truncation_calibration_promotes_exact_recipe_and_preserves_inventory() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, probe) = full51_clock_truncation_pair();
    let promoted = parse_profile(&bytes(CLOCK_TRUNCATION_CALIBRATION), &inputs).unwrap();
    assert!(promoted.clock_truncation_calibration());
    assert!(promoted.full51_precision_arm().is_none());
    let mut expected: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-full51-clock-truncation-three-quarter.json",
    ))
    .unwrap();
    expected
        .as_object_mut()
        .unwrap()
        .remove("full51_precision_diagnostic_arm");
    expected["source_point_calibration_arm"] = serde_json::json!("mux-charge-quarter-clock-125fs");
    expected["calibration_truncation_recipe"] = serde_json::json!("clock-three-quarter-edf-half");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&bytes(CLOCK_TRUNCATION_CALIBRATION)).unwrap()
    );
    assert!(bytes(CLOCK_TRUNCATION_CALIBRATION).len() < 4 * 1024 * 1024);
    let (issue, review, _) = records(&inputs, &promoted);
    NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &promoted,
        issue,
        &review,
        &ready()
    )
    .is_err());
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::HeldOut
    )
    .is_err());
    let mut inventory: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/cell-truncation-qualification-conditions.json",
    ))
    .unwrap();
    inventory["profile_sha256"] = serde_json::json!(promoted.profile_sha256().as_str());
    assert_eq!(
        inventory,
        serde_json::from_slice::<serde_json::Value>(&bytes(
            "fixtures/cell-current/clock-truncation-qualification-conditions.json",
        ))
        .unwrap()
    );
    let qualification = preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::Calibration,
    )
    .unwrap();
    let coordinates: std::collections::BTreeSet<_> = qualification
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    assert_eq!(coordinates.len(), 690);
    assert_eq!(
        crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter
            .coordinates()
            .iter()
            .filter(|coordinate| coordinates.contains(coordinate))
            .count(),
        1
    );
    let mut all = std::collections::BTreeSet::new();
    let mut subset = std::collections::BTreeSet::new();
    let mut count = 0;
    let mut subset_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let selected = coordinates.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ));
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &probe, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &promoted, &case, level).unwrap();
                assert_eq!(before.bytes(), after.bytes());
                let hash = after.into_invocation().deck_sha256().as_str().to_owned();
                all.insert(hash.clone());
                count += 1;
                if selected {
                    subset.insert(hash);
                    subset_count += 1;
                }
            }
        }
    }
    assert_eq!(
        (count, all.len(), subset_count, subset.len()),
        (37044, 13020, 6210, 2592)
    );
    let mut padded = bytes(CLOCK_TRUNCATION_CALIBRATION);
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
}

#[test]
fn clock_truncation_calibration_failure_preserves_caps_and_all_records() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_publication(
        CLOCK_TRUNCATION_CALIBRATION,
        "ce147f68e1d7f085da2a29d0c3a2ef3f44238e48bf04fce0b4355473254ae972",
        2592,
    );
}

#[cfg(unix)]
#[test]
fn clock_truncation_calibration_prerequisite_reader_refuses_missing_and_symlinked_records() {
    let root = Root::new();
    assert!(evidence::read_clock_truncation_calibration_prerequisite(&root.0).is_err());
    let label = "full51-clock-truncation-three-quarter-20261015-r2-1";
    let attempt_root = root
        .0
        .join(".worktrees/native-clock-truncation-three-quarter-build/scratch/cell-current");
    fs::create_dir_all(&attempt_root).unwrap();
    let attempt = evidence::new_attempt(&attempt_root, label).unwrap();
    attempt
        .write_new(Path::new("full51-precision-result.json"), b"{}")
        .unwrap();
    let operator = root
        .0
        .join("target/cell-truncation-clock-three-quarter-preparation-20261015")
        .join(label);
    fs::create_dir_all(&operator).unwrap();
    fs::write(operator.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_clock_truncation_calibration_prerequisite(&root.0).is_err());
    fs::write(operator.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_clock_truncation_calibration_prerequisite(&root.0).unwrap();
    assert_eq!(records, [b"{}".to_vec(), b"{}\n".to_vec(), b"{}".to_vec()]);
    assert!(
        crate::cell_current::full51_precision::verify_clock_truncation_calibration_prerequisite(
            &records
        )
        .is_err()
    );
    fs::remove_file(operator.join("strict-replay-verification.json")).unwrap();
    std::os::unix::fs::symlink(
        "strict-replay.jsonl",
        operator.join("strict-replay-verification.json"),
    )
    .unwrap();
    assert!(evidence::read_clock_truncation_calibration_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "requires the actual closed six-pass predecessor; no simulator calls"]
fn clock_truncation_calibration_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records = evidence::read_clock_truncation_calibration_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_truncation_calibration_prerequisite(
        &records,
    )
    .unwrap();
    for index in 0..3 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_clock_truncation_calibration_prerequisite(&changed)
                .is_err()
        );
    }
}

#[test]
fn clock_truncation_prerequisite_refuses_missing_or_wrong_originals() {
    let root = Root::new();
    assert!(evidence::read_clock_truncation_prerequisite(&root.0).is_err());
    assert!(
        crate::cell_current::full51_precision::verify_clock_truncation_prerequisite(&[
            vec![],
            vec![],
            vec![],
            vec![]
        ])
        .is_err()
    );
}

#[test]
#[ignore = "explicit read-only check of actual closed calibration evidence"]
fn clock_truncation_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let five = evidence::read_cell_truncation_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_cell_truncation_prerequisite(&five).unwrap();
    let records = evidence::read_clock_truncation_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_truncation_prerequisite(&records).unwrap();
    for index in 0..4 {
        let mut wrong = records.clone();
        wrong[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_clock_truncation_prerequisite(&wrong)
                .is_err()
        );
    }
}

#[cfg(unix)]
#[test]
fn clock_balance_prerequisite_reader_requires_all_originals_and_refuses_links() {
    let root = Root::new();
    assert!(evidence::read_clock_balance_prerequisite(&root.0).is_err());
    let label = "clock-truncation-qualification-20261015-r2-1";
    let base = root
        .0
        .join(".worktrees/native-clock-truncation-calibration-build/scratch/cell-current");
    fs::create_dir_all(&base).unwrap();
    let attempt = evidence::new_attempt(&base, label).unwrap();
    attempt
        .write_new(Path::new("qualification-result.json"), b"{}")
        .unwrap();
    let failure = base
        .join(label)
        .join("invocations/calibration/event-34-calibration-slew-2-load-1");
    fs::create_dir_all(&failure).unwrap();
    fs::write(failure.join("level-1.process-failure.json"), b"{}").unwrap();
    let operator = root
        .0
        .join("target/clock-truncation-qualification-preparation-20261015")
        .join(label);
    fs::create_dir_all(&operator).unwrap();
    fs::write(operator.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_clock_balance_prerequisite(&root.0).is_err());
    fs::write(operator.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_clock_balance_prerequisite(&root.0).unwrap();
    assert_eq!(
        records,
        [
            b"{}".to_vec(),
            b"{}".to_vec(),
            b"{}\n".to_vec(),
            b"{}".to_vec()
        ]
    );
    assert!(
        crate::cell_current::full51_precision::verify_clock_balance_prerequisite(&records).is_err()
    );
    fs::remove_file(failure.join("level-1.process-failure.json")).unwrap();
    std::os::unix::fs::symlink(
        operator.join("strict-replay-verification.json"),
        failure.join("level-1.process-failure.json"),
    )
    .unwrap();
    assert!(evidence::read_clock_balance_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "explicit check of genuine closed clock qualification and six-pass evidence; no simulator"]
fn clock_balance_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let completed = evidence::read_clock_truncation_calibration_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_truncation_calibration_prerequisite(
        &completed,
    )
    .unwrap();
    let records = evidence::read_clock_balance_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_balance_prerequisite(&records).unwrap();
    for index in 0..4 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_clock_balance_prerequisite(&changed)
                .is_err()
        );
    }
}

const CLOCK_BALANCE_CALIBRATION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clock-balance-provisional.json";

#[test]
fn clock_balance_calibration_promotes_exact_recipe_and_preserves_inventory() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, probe) = full51_clock_balance_pair();
    let promoted = parse_profile(&bytes(CLOCK_BALANCE_CALIBRATION), &inputs).unwrap();
    assert!(promoted.clock_balance_calibration());
    assert!(promoted.full51_precision_arm().is_none());
    let mut expected: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-full51-clock-truncation-five-eighth.json",
    ))
    .unwrap();
    expected
        .as_object_mut()
        .unwrap()
        .remove("full51_precision_diagnostic_arm");
    expected["source_point_calibration_arm"] = serde_json::json!("mux-charge-quarter-clock-125fs");
    expected["calibration_truncation_recipe"] = serde_json::json!("clock-five-eighth-edf-half");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&bytes(CLOCK_BALANCE_CALIBRATION)).unwrap()
    );
    assert!(bytes(CLOCK_BALANCE_CALIBRATION).len() < 4 * 1024 * 1024);
    let (issue, review, _) = records(&inputs, &promoted);
    NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &promoted,
        issue,
        &review,
        &ready()
    )
    .is_err());
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::HeldOut
    )
    .is_err());
    let mut inventory: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/clock-truncation-qualification-conditions.json",
    ))
    .unwrap();
    inventory["profile_sha256"] = serde_json::json!(promoted.profile_sha256().as_str());
    inventory["recipe_diagnostic_seal_sha256"] =
        serde_json::json!("9f71af2c5732c09d19d813c6506b027004311193f5824cbbfade340efdb8628f");
    assert_eq!(
        inventory,
        serde_json::from_slice::<serde_json::Value>(&bytes(
            "fixtures/cell-current/clock-balance-qualification-conditions.json",
        ))
        .unwrap()
    );
    let qualification = preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::Calibration,
    )
    .unwrap();
    let coordinates: std::collections::BTreeSet<_> = qualification
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    assert_eq!(coordinates.len(), 690);
    assert_eq!(
        crate::cell_current::full51_precision::Arm::ClockTruncationFiveEighth
            .coordinates()
            .iter()
            .filter(|coordinate| coordinates.contains(coordinate))
            .count(),
        2
    );
    let mut all = std::collections::BTreeSet::new();
    let mut subset = std::collections::BTreeSet::new();
    let mut count = 0;
    let mut subset_count = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let selected = coordinates.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ));
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &probe, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &promoted, &case, level).unwrap();
                assert_eq!(before.bytes(), after.bytes());
                let hash = after.into_invocation().deck_sha256().as_str().to_owned();
                all.insert(hash.clone());
                count += 1;
                if selected {
                    subset.insert(hash);
                    subset_count += 1;
                }
            }
        }
    }
    assert_eq!(
        (count, all.len(), subset_count, subset.len()),
        (37044, 13020, 6210, 2592)
    );
    let mut padded = bytes(CLOCK_BALANCE_CALIBRATION);
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
}

#[test]
fn clock_balance_calibration_failure_preserves_caps_and_all_records() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_publication(
        CLOCK_BALANCE_CALIBRATION,
        "65580ad9baebcecc18a0c163cf914c95821ad49b963ea0587e5a0cff9fc7f580",
        2592,
    );
}

#[cfg(unix)]
#[test]
fn clock_balance_calibration_prerequisite_reader_refuses_missing_and_symlinked_records() {
    let root = Root::new();
    assert!(evidence::read_clock_balance_calibration_prerequisite(&root.0).is_err());
    let label = "full51-clock-truncation-five-eighth-20261015-r2-1";
    let attempt_root = root
        .0
        .join(".worktrees/native-clock-five-eighth-diagnostic-build/scratch/cell-current");
    fs::create_dir_all(&attempt_root).unwrap();
    let attempt = evidence::new_attempt(&attempt_root, label).unwrap();
    attempt
        .write_new(Path::new("full51-precision-result.json"), b"{}")
        .unwrap();
    let operator = root
        .0
        .join("target/cell-truncation-clock-five-eighth-preparation-20261015")
        .join(label);
    fs::create_dir_all(&operator).unwrap();
    fs::write(operator.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_clock_balance_calibration_prerequisite(&root.0).is_err());
    fs::write(operator.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_clock_balance_calibration_prerequisite(&root.0).unwrap();
    assert_eq!(records, [b"{}".to_vec(), b"{}\n".to_vec(), b"{}".to_vec()]);
    assert!(
        crate::cell_current::full51_precision::verify_clock_balance_calibration_prerequisite(
            &records
        )
        .is_err()
    );
    fs::remove_file(operator.join("strict-replay-verification.json")).unwrap();
    std::os::unix::fs::symlink(
        "strict-replay.jsonl",
        operator.join("strict-replay-verification.json"),
    )
    .unwrap();
    assert!(evidence::read_clock_balance_calibration_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "requires the actual closed seven-pass predecessor; no simulator calls"]
fn clock_balance_calibration_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records = evidence::read_clock_balance_calibration_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_balance_calibration_prerequisite(&records)
        .unwrap();
    for index in 0..3 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_clock_balance_calibration_prerequisite(
                &changed
            )
            .is_err()
        );
    }
}

fn full51_clock_quarter_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-quarter-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn full51_clock_quarter_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_quarter_grid_pair();
    let (_, previous) = full51_clock_balance_pair();
    let arm = Arm::ClockQuarterGrid;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    assert_eq!(arm.coordinates(), expected);
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35) {
                    changed += 1;
                    before.text().replacen(
                        "trtol=6.25000000000000000e-1",
                        "trtol=2.50000000000000000e-1",
                        1,
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 882);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

#[cfg(unix)]
#[test]
fn clock_quarter_grid_prerequisite_requires_both_failures_and_refuses_links() {
    let root = Root::new();
    assert!(evidence::read_clock_quarter_grid_prerequisite(&root.0).is_err());
    let label = "clock-balance-qualification-20261015-r2-1";
    let base = root
        .0
        .join(".worktrees/native-clock-balance-calibration-build/scratch/cell-current");
    fs::create_dir_all(&base).unwrap();
    let attempt = evidence::new_attempt(&base, label).unwrap();
    attempt
        .write_new(Path::new("qualification-result.json"), b"{}")
        .unwrap();
    let cases = base.join(label).join("diagnostic-cases");
    let failure = base
        .join(label)
        .join("invocations/calibration/event-35-calibration-slew-0-load-2");
    let operator = root
        .0
        .join("target/clock-balance-qualification-preparation-20261015")
        .join(label);
    for directory in [&cases, &failure, &operator] {
        fs::create_dir_all(directory).unwrap();
    }
    fs::write(cases.join("34-1-1.json"), b"{}").unwrap();
    fs::write(failure.join("level-2.process-failure.json"), b"{}").unwrap();
    fs::write(operator.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_clock_quarter_grid_prerequisite(&root.0).is_err());
    fs::write(operator.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_clock_quarter_grid_prerequisite(&root.0).unwrap();
    assert_eq!(
        records,
        [
            b"{}".to_vec(),
            b"{}".to_vec(),
            b"{}".to_vec(),
            b"{}\n".to_vec(),
            b"{}".to_vec()
        ]
    );
    assert!(
        crate::cell_current::full51_precision::verify_clock_quarter_grid_prerequisite(&records)
            .is_err()
    );
    fs::remove_file(cases.join("34-1-1.json")).unwrap();
    std::os::unix::fs::symlink(
        operator.join("strict-replay-verification.json"),
        cases.join("34-1-1.json"),
    )
    .unwrap();
    assert!(evidence::read_clock_quarter_grid_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "requires actual stopped clock-balance records; no native calls"]
fn clock_quarter_grid_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records = evidence::read_clock_quarter_grid_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_quarter_grid_prerequisite(&records)
        .unwrap();
    for index in 0..5 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_clock_quarter_grid_prerequisite(&changed)
                .is_err()
        );
    }
}

fn full51_clock_charge_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-charge-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_charge_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_charge_grid_pair();
    let (_, previous) = full51_clock_quarter_grid_pair();
    let arm = Arm::ClockChargeGrid;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    assert_eq!(arm.coordinates(), expected);
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35) {
                    changed += 1;
                    before.text().replacen(
                        "chgtol=3.99999999999999978e-20",
                        "chgtol=7.99999999999999956e-20",
                        1,
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 882);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

#[cfg(unix)]
#[test]
fn clock_charge_grid_prerequisite_requires_original_records_and_refuses_links() {
    let root = Root::new();
    assert!(evidence::read_clock_charge_grid_prerequisite(&root.0).is_err());
    let label = "full51-clock-quarter-grid-20261015-r2-1";
    let base = root
        .0
        .join(".worktrees/native-clock-quarter-grid-diagnostic-build/scratch/cell-current");
    fs::create_dir_all(&base).unwrap();
    let attempt = evidence::new_attempt(&base, label).unwrap();
    attempt
        .write_new(Path::new("full51-precision-result.json"), b"{}")
        .unwrap();
    let failure = base
        .join(label)
        .join("invocations/calibration/event-34-calibration-slew-1-load-6");
    let replay = root.0.join("target/full51-clock-quarter-grid-archive-preparation-20261015/blocked-result/post-closure-replay");
    fs::create_dir_all(&failure).unwrap();
    fs::create_dir_all(&replay).unwrap();
    fs::write(failure.join("level-1.process-failure.json"), b"{}").unwrap();
    fs::write(replay.join("strict-replay.jsonl"), b"{}\n").unwrap();
    assert!(evidence::read_clock_charge_grid_prerequisite(&root.0).is_err());
    fs::write(replay.join("strict-replay-verification.json"), b"{}").unwrap();
    let records = evidence::read_clock_charge_grid_prerequisite(&root.0).unwrap();
    assert!(
        crate::cell_current::full51_precision::verify_clock_charge_grid_prerequisite(&records)
            .is_err()
    );
    let path = replay.join("strict-replay-verification.json");
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink("strict-replay.jsonl", &path).unwrap();
    assert!(evidence::read_clock_charge_grid_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "requires genuine closed stopped clock grid and partial replay; no native calls"]
fn clock_charge_grid_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records = evidence::read_clock_charge_grid_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_charge_grid_prerequisite(&records).unwrap();
    for index in 0..4 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(
            crate::cell_current::full51_precision::verify_clock_charge_grid_prerequisite(&changed)
                .is_err()
        );
    }
}

fn full51_clock_first_order_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-first-order-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_first_order_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_first_order_grid_pair();
    let (_, previous) = full51_clock_quarter_grid_pair();
    let arm = Arm::ClockFirstOrderGrid;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    assert_eq!(arm.coordinates(), expected);
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35) {
                    changed += 1;
                    before.text().replacen(
                        "\n.option itl4=",
                        "\n.option maxord=1\n.option itl4=",
                        1,
                    )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 882);
    assert!(process::calibration_order_for_invocation(&profile, None, None).is_err());
    assert!(process::calibration_order_for_invocation(
        &profile,
        Some(crate::cell_current::Cell::Clkbuf16),
        Some(CaseKind::HeldOut)
    )
    .is_err());
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

fn full51_clock_euler_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-euler-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_euler_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_euler_grid_pair();
    let (_, previous) = full51_clock_first_order_grid_pair();
    let arm = Arm::ClockEulerGrid;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    assert_eq!(arm.coordinates(), expected);
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35) {
                    changed += 1;
                    before.text().replacen("method=gear", "method=trap", 1)
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 882);
    assert!(process::calibration_order_for_invocation(&profile, None, None).is_err());
    assert!(process::calibration_order_for_invocation(
        &profile,
        Some(crate::cell_current::Cell::Clkbuf16),
        Some(CaseKind::HeldOut)
    )
    .is_err());
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

fn full51_clock_iteration_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-iteration-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_iteration_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_iteration_grid_pair();
    let (_, previous) = full51_clock_quarter_grid_pair();
    let arm = Arm::ClockIterationGrid;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    let priority = [(34, 1, 4), (34, 1, 6), (35, 0, 2), (34, 1, 1)];
    let expected: Vec<_> = priority
        .into_iter()
        .chain(
            expected
                .into_iter()
                .filter(|coordinate| !priority.contains(coordinate)),
        )
        .collect();
    assert_eq!(arm.coordinates(), expected);
    let original: std::collections::BTreeSet<_> = full51_precision::CLOCK_QUARTER_GRID_COORDINATES
        .into_iter()
        .collect();
    assert_eq!(
        arm.coordinates()
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        original
    );
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35) {
                    changed += 1;
                    before.text().replacen("itl4=1000000", "itl4=100000", 1)
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 882);
    assert!(process::calibration_iteration_limit_for_invocation(&profile, 0, None, None).is_err());
    assert!(process::calibration_iteration_limit_for_invocation(
        &profile,
        0,
        Some(crate::cell_current::Cell::Clkbuf16),
        Some(CaseKind::HeldOut)
    )
    .is_err());
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

fn full51_clock_no_bypass_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-no-bypass-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_no_bypass_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    let (inputs, profile) = full51_clock_no_bypass_grid_pair();
    let (_, previous) = full51_clock_quarter_grid_pair();
    let arm = Arm::ClockNoBypassGrid;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    let priority = [(34, 1, 4), (34, 1, 6), (35, 0, 2), (34, 1, 1)];
    let expected: Vec<_> = priority
        .into_iter()
        .chain(
            expected
                .into_iter()
                .filter(|coordinate| !priority.contains(coordinate)),
        )
        .collect();
    assert_eq!(arm.coordinates(), expected);
    let original: std::collections::BTreeSet<_> = full51_precision::CLOCK_QUARTER_GRID_COORDINATES
        .into_iter()
        .collect();
    assert_eq!(
        arm.coordinates()
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        original
    );
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35)
                    && case.id().kind() == CaseKind::Calibration
                {
                    changed += 1;
                    before
                        .text()
                        .replacen(
                            "set altshow\nrun\n",
                            "set altshow\noption bypass=0\nrun\n",
                            1,
                        )
                        .replacen(
                            "\noption\necho POWERSCOPE_NATIVE_COMPATIBILITY",
                            "\noption\necho bypass = $bypass\necho POWERSCOPE_NATIVE_COMPATIBILITY",
                            1,
                        )
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(changed, 294);
    assert!(process::calibration_device_bypass_for_invocation(&profile, None, None).is_err());
    assert!(process::calibration_device_bypass_for_invocation(
        &profile,
        Some(crate::cell_current::Cell::Clkbuf16),
        Some(CaseKind::HeldOut)
    )
    .is_err());
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

fn full51_clock_bypass_iteration_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(
            "fixtures/cell-current/reference-profile-r2-full51-clock-bypass-iteration-grid.json",
        ),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_bypass_iteration_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_bypass_iteration_grid_pair(),
        full51_clock_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockBypassIterationGrid,
        "itl4=1000000",
        "itl4=100000",
        None,
    );
}

#[test]
fn clock_bypass_200k_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_bypass_200k_grid_pair(),
        full51_clock_bypass_iteration_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockBypass200kGrid,
        "itl4=100000",
        "itl4=200000",
        None,
    );
}

#[test]
fn clock_bypass_500k_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_bypass_500k_grid_pair(),
        full51_clock_bypass_200k_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockBypass500kGrid,
        "itl4=200000",
        "itl4=500000",
        None,
    );
}

fn check_clock_bypass_iteration_grid_deck_delta(
    pair: (InputManifest, ReferenceProfile),
    previous: ReferenceProfile,
    arm: crate::cell_current::full51_precision::Arm,
    old_cap: &str,
    new_cap: &str,
    only_level: Option<usize>,
) {
    use crate::cell_current::full51_precision;
    let (inputs, profile) = pair;
    assert_eq!(profile.full51_precision_arm(), Some(arm));
    full51_precision::verify_decks(&inputs, &profile).unwrap();
    let expected: Vec<_> = std::iter::once((13, 0, 1))
        .chain(
            [34, 35]
                .into_iter()
                .flat_map(|e| (0..7).flat_map(move |s| (0..7).map(move |l| (e, s, l)))),
        )
        .chain([(47, 6, 4), (71, 1, 1)])
        .collect();
    let priority = if arm == full51_precision::Arm::ClockSelectiveMidpointGrid {
        let previous = full51_precision::Arm::ClockSelectiveFineGrid.coordinates();
        // Failed first, then 89 unrun conditions, then the 11 validated ones.
        std::iter::once(previous[11])
            .chain(previous[12..].iter().copied())
            .chain(previous[..11].iter().copied())
            .collect()
    } else if arm == full51_precision::Arm::ClockSelectiveFineGrid {
        full51_precision::Arm::ClockSelectiveNoBypassGrid
            .coordinates()
            .to_vec()
    } else if arm == full51_precision::Arm::ClockSelectiveNoBypassGrid {
        let previous = full51_precision::Arm::ClockSplitCoarseNoBypassGrid.coordinates();
        // The failed condition, then all unrun conditions, then the 27 validated ones.
        std::iter::once(previous[26])
            .chain(previous[28..].iter().copied())
            .chain(previous[..26].iter().copied())
            .chain(std::iter::once(previous[27]))
            .collect()
    } else if arm == full51_precision::Arm::ClockSplitCoarseNoBypassGrid {
        vec![
            (34, 3, 1),
            (34, 1, 1),
            (34, 2, 6),
            (34, 1, 4),
            (34, 1, 6),
            (35, 0, 2),
        ]
    } else if arm == full51_precision::Arm::ClockSplitNoBypassGrid {
        vec![(34, 1, 1), (34, 2, 6), (34, 1, 4), (34, 1, 6), (35, 0, 2)]
    } else if arm == full51_precision::Arm::ClockThreeEighthNoBypassGrid {
        vec![(34, 2, 6), (34, 1, 4), (34, 1, 6), (35, 0, 2), (34, 1, 1)]
    } else {
        vec![(34, 1, 4), (34, 1, 6), (35, 0, 2), (34, 1, 1)]
    };
    let expected: Vec<_> = priority
        .iter()
        .copied()
        .chain(
            expected
                .into_iter()
                .filter(|coordinate| !priority.contains(coordinate)),
        )
        .collect();
    assert_eq!(arm.coordinates(), expected);
    let original: std::collections::BTreeSet<_> = full51_precision::CLOCK_QUARTER_GRID_COORDINATES
        .into_iter()
        .collect();
    assert_eq!(
        arm.coordinates()
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        original
    );
    assert!(arm.coordinates().contains(&(34, 1, 1)) && arm.coordinates().contains(&(35, 0, 2)));

    assert!(full51_precision::cases_for_arm(&inputs, CaseKind::HeldOut, arm).is_err());
    let mut changed = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let cases = full51_precision::cases_for_arm(&inputs, kind, arm).unwrap();
        assert_eq!(cases.len(), 101);
        for case in cases {
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &previous, &case, level).unwrap();
                let after = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let expected = if matches!(case.id().event().get(), 34 | 35)
                    && (case.id().kind() == CaseKind::Calibration
                        || matches!(
                            arm,
                            full51_precision::Arm::ClockHalfNoBypassGrid
                                | full51_precision::Arm::ClockThreeEighthNoBypassGrid
                        ))
                    && (arm != full51_precision::Arm::ClockSplitNoBypassGrid
                        || (case.id().event().get() == 34
                            && case.id().slew_index() == 2
                            && case.id().load_index() == 6))
                    && (arm != full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                        || (case.id().event().get() == 34
                            && case.id().slew_index() == 3
                            && case.id().load_index() == 1))
                    && (arm != full51_precision::Arm::ClockSelectiveNoBypassGrid
                        || (case.id().event().get() == 34
                            && case.id().slew_index() == 3
                            && case.id().load_index() == 3))
                    && (arm != full51_precision::Arm::ClockSelectiveFineGrid
                        || (case.id().event().get() == 34
                            && case.id().slew_index() == 3
                            && case.id().load_index() == 3))
                    && (arm != full51_precision::Arm::ClockSelectiveMidpointGrid
                        || (case.id().event().get() == 34
                            && case.id().slew_index() == 5
                            && case.id().load_index() == 1))
                    && only_level.map_or(true, |selected| level == selected)
                    && (arm != full51_precision::Arm::ClockMiddleTrapezoidalGrid || level != 1)
                {
                    changed += 1;
                    let changed = before.text().replacen(old_cap, new_cap, 1);
                    if arm == full51_precision::Arm::ClockSwitchingTrapezoidalGrid {
                        changed.replacen(".option itl4=", ".option maxord=2\n.option itl4=", 1)
                    } else if arm == full51_precision::Arm::ClockSelectiveFineGrid {
                        changed.replacen("option bypass=0\n", "", 1).replacen(
                            "echo bypass = $bypass\n",
                            "",
                            1,
                        )
                    } else {
                        changed
                    }
                } else {
                    before.text().to_owned()
                };
                assert_eq!(after.text(), expected);
                assert_eq!(
                    before.into_invocation().emitted_inputs(),
                    after.into_invocation().emitted_inputs()
                );
            }
        }
    }
    assert_eq!(
        changed,
        if matches!(
            arm,
            full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                | full51_precision::Arm::ClockSelectiveNoBypassGrid
                | full51_precision::Arm::ClockSelectiveFineGrid
                | full51_precision::Arm::ClockSelectiveMidpointGrid
        ) {
            1
        } else if arm == full51_precision::Arm::ClockSplitNoBypassGrid {
            3
        } else if matches!(
            arm,
            full51_precision::Arm::ClockHalfNoBypassGrid
                | full51_precision::Arm::ClockThreeEighthNoBypassGrid
        ) {
            882
        } else if arm == full51_precision::Arm::ClockMiddleTrapezoidalGrid {
            196
        } else if only_level.is_some() {
            98
        } else {
            294
        }
    );
    assert!(process::calibration_device_bypass_for_invocation(&profile, None, None).is_err());
    assert!(process::calibration_device_bypass_for_invocation(
        &profile,
        Some(crate::cell_current::Cell::Clkbuf16),
        Some(CaseKind::HeldOut)
    )
    .is_err());
    let (issue, review, mut resolver) = records(&inputs, &profile);
    NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Full51Precision
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let published = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &profile,
        &root.0,
        arm.label(),
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::ClockQuarterGrid,
    )
    .unwrap();
    assert!(!published.is_complete());
    let terminal: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join(arm.label())
                .join("full51-precision-result.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(terminal["case_count"], 101);
    assert_eq!(terminal["requested_invocation_count"], 909);
    assert_eq!(terminal["expected_distinct_decks"], 363);
    assert_eq!(
        terminal["case_artifact_sha256"].as_object().unwrap().len(),
        101
    );
    let limits = inputs.phase_limits().calibration().for_clock_quarter_grid();
    assert_eq!(limits.maximum_child_invocations(), 909);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 120);
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 7200);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
}

fn full51_clock_bypass_200k_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-200k-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_bypass_200k_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_bypass_200k_grid_pair());
}

fn full51_clock_bypass_500k_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-500k-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_bypass_500k_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_bypass_500k_grid_pair());
}

#[test]
fn clock_bypass_750k_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_bypass_750k_grid_pair(),
        full51_clock_bypass_500k_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockBypass750kGrid,
        "itl4=500000",
        "itl4=750000",
        None,
    );
}

fn full51_clock_bypass_750k_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-bypass-750k-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_bypass_750k_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_bypass_750k_grid_pair());
}

fn full51_clock_level_iteration_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-level-iteration-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_level_iteration_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_level_iteration_grid_pair(),
        full51_clock_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockLevelIterationGrid,
        "itl4=1000000",
        "itl4=100000",
        Some(1),
    );
}

#[test]
fn clock_level_iteration_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_level_iteration_grid_pair());
}

#[test]
fn clock_level_iteration_grid_requires_canonical_level_cell_and_role() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::Cell;
    let (_, profile) = full51_clock_level_iteration_grid_pair();
    for (level, expected) in [1_000_000, 100_000, 1_000_000].into_iter().enumerate() {
        assert_eq!(
            process::calibration_iteration_limit_for_invocation(
                &profile,
                level,
                Some(Cell::Clkbuf16),
                Some(CaseKind::Calibration)
            )
            .unwrap(),
            Some(expected)
        );
        for (cell, kind) in [
            (None, Some(CaseKind::Calibration)),
            (Some(Cell::Clkbuf16), None),
            (Some(Cell::Clkbuf16), Some(CaseKind::HeldOut)),
        ] {
            assert!(process::calibration_iteration_limit_for_invocation(
                &profile, level, cell, kind
            )
            .is_err());
        }
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
    }
}

fn full51_clock_level_200k_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-level-200k-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_level_200k_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_level_200k_grid_pair(),
        full51_clock_level_iteration_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockLevel200kGrid,
        "itl4=100000",
        "itl4=200000",
        Some(1),
    );
}

#[test]
fn clock_level_200k_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_level_200k_grid_pair());
}

#[test]
fn clock_level_200k_grid_requires_canonical_level_cell_and_role() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::Cell;
    let (_, profile) = full51_clock_level_200k_grid_pair();
    for (level, expected) in [1_000_000, 200_000, 1_000_000].into_iter().enumerate() {
        assert_eq!(
            process::calibration_iteration_limit_for_invocation(
                &profile,
                level,
                Some(Cell::Clkbuf16),
                Some(CaseKind::Calibration)
            )
            .unwrap(),
            Some(expected)
        );
        for (cell, kind) in [
            (None, Some(CaseKind::Calibration)),
            (Some(Cell::Clkbuf16), None),
            (Some(Cell::Clkbuf16), Some(CaseKind::HeldOut)),
        ] {
            assert!(process::calibration_iteration_limit_for_invocation(
                &profile, level, cell, kind
            )
            .is_err());
        }
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
    }
}

fn full51_clock_switching_trapezoidal_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes("fixtures/cell-current/reference-profile-r2-full51-clock-switching-trapezoidal-grid.json"), &inputs).unwrap();
    (inputs, profile)
}

#[test]
fn clock_switching_trapezoidal_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_switching_trapezoidal_grid_pair(),
        full51_clock_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockSwitchingTrapezoidalGrid,
        "method=gear",
        "method=trap",
        None,
    );
}

#[test]
fn clock_switching_trapezoidal_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_switching_trapezoidal_grid_pair());
}

#[test]
fn clock_switching_trapezoidal_grid_requires_canonical_method_order_and_context() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{Cell, IntegrationMethod};
    let (_, profile) = full51_clock_switching_trapezoidal_grid_pair();
    for level in 0..3 {
        for cell in [
            Cell::Inv1,
            Cell::Nand2_1,
            Cell::Mux2_2,
            Cell::Clkbuf16,
            Cell::Edfxtp1,
        ] {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let switching = cell == Cell::Clkbuf16 && kind == CaseKind::Calibration;
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if switching {
                        IntegrationMethod::Trapezoidal
                    } else {
                        IntegrationMethod::Gear
                    }
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    if switching { Some(2) } else { None }
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                assert_eq!(
                    process::calibration_device_bypass_for_invocation(
                        &profile,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if switching { Some(false) } else { None }
                );
            }
        }
        for (cell, kind) in [
            (None, Some(CaseKind::Calibration)),
            (Some(Cell::Clkbuf16), None),
            (Some(Cell::Clkbuf16), Some(CaseKind::HeldOut)),
        ] {
            assert!(
                process::calibration_method_for_invocation(&profile, level, cell, kind).is_err()
            );
            assert!(process::calibration_order_for_invocation(&profile, cell, kind).is_err());
            assert!(process::calibration_iteration_limit_for_invocation(
                &profile, level, cell, kind
            )
            .is_err());
            assert!(
                process::calibration_device_bypass_for_invocation(&profile, cell, kind).is_err()
            );
        }
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_method_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
    }
}

fn full51_clock_middle_trapezoidal_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(
            "fixtures/cell-current/reference-profile-r2-full51-clock-middle-trapezoidal-grid.json",
        ),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_middle_trapezoidal_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_middle_trapezoidal_grid_pair(),
        full51_clock_switching_trapezoidal_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockMiddleTrapezoidalGrid,
        "method=trap",
        "method=gear",
        None,
    );
}

#[test]
fn clock_middle_trapezoidal_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_middle_trapezoidal_grid_pair());
}

#[test]
fn clock_middle_trapezoidal_grid_requires_canonical_method_order_and_context() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{Cell, IntegrationMethod};
    let (_, profile) = full51_clock_middle_trapezoidal_grid_pair();
    for level in 0..3 {
        for cell in [
            Cell::Inv1,
            Cell::Nand2_1,
            Cell::Mux2_2,
            Cell::Clkbuf16,
            Cell::Edfxtp1,
        ] {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let switching = cell == Cell::Clkbuf16 && kind == CaseKind::Calibration;
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if switching && level == 1 {
                        IntegrationMethod::Trapezoidal
                    } else {
                        IntegrationMethod::Gear
                    }
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    if switching { Some(2) } else { None }
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                assert_eq!(
                    process::calibration_device_bypass_for_invocation(
                        &profile,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if switching { Some(false) } else { None }
                );
            }
        }
        for (cell, kind) in [
            (None, Some(CaseKind::Calibration)),
            (Some(Cell::Clkbuf16), None),
            (Some(Cell::Clkbuf16), Some(CaseKind::HeldOut)),
        ] {
            assert!(
                process::calibration_method_for_invocation(&profile, level, cell, kind).is_err()
            );
            assert!(process::calibration_order_for_invocation(&profile, cell, kind).is_err());
            assert!(process::calibration_iteration_limit_for_invocation(
                &profile, level, cell, kind
            )
            .is_err());
            assert!(
                process::calibration_device_bypass_for_invocation(&profile, cell, kind).is_err()
            );
        }
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_method_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
    }
}

fn full51_clock_half_no_bypass_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-half-no-bypass-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_half_no_bypass_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_half_no_bypass_grid_pair(),
        full51_clock_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockHalfNoBypassGrid,
        "trtol=2.50000000000000000e-1",
        "trtol=5.00000000000000000e-1",
        None,
    );
}

#[test]
fn clock_half_no_bypass_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_half_no_bypass_grid_pair());
}

#[test]
fn clock_half_no_bypass_grid_requires_canonical_method_order_and_context() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{Cell, IntegrationMethod};
    let (_, profile) = full51_clock_half_no_bypass_grid_pair();
    for level in 0..3 {
        for cell in [
            Cell::Inv1,
            Cell::Nand2_1,
            Cell::Mux2_2,
            Cell::Clkbuf16,
            Cell::Edfxtp1,
        ] {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let switching = cell == Cell::Clkbuf16 && kind == CaseKind::Calibration;
                let precision = process::calibration_precision_for_invocation(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                assert_eq!(
                    precision.2,
                    if matches!(cell, Cell::Clkbuf16 | Cell::Edfxtp1) {
                        0.5
                    } else {
                        1.0
                    }
                );
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    IntegrationMethod::Gear
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    None
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                assert_eq!(
                    process::calibration_device_bypass_for_invocation(
                        &profile,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if switching { Some(false) } else { None }
                );
            }
        }
        for (cell, kind) in [
            (None, Some(CaseKind::Calibration)),
            (Some(Cell::Clkbuf16), None),
            (Some(Cell::Clkbuf16), Some(CaseKind::HeldOut)),
        ] {
            assert!(
                process::calibration_method_for_invocation(&profile, level, cell, kind).is_err()
            );
            assert!(process::calibration_order_for_invocation(&profile, cell, kind).is_err());
            assert!(process::calibration_iteration_limit_for_invocation(
                &profile, level, cell, kind
            )
            .is_err());
            assert!(
                process::calibration_device_bypass_for_invocation(&profile, cell, kind).is_err()
            );
        }
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_method_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
    }
}

fn full51_clock_three_eighth_no_bypass_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-three-eighth-no-bypass-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_three_eighth_no_bypass_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_three_eighth_no_bypass_grid_pair(),
        full51_clock_half_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockThreeEighthNoBypassGrid,
        "trtol=5.00000000000000000e-1",
        "trtol=3.75000000000000000e-1",
        None,
    );
}

#[test]
fn clock_three_eighth_no_bypass_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_three_eighth_no_bypass_grid_pair());
}

#[test]
fn clock_three_eighth_no_bypass_grid_requires_canonical_method_order_and_context() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{Cell, IntegrationMethod};
    let (_, profile) = full51_clock_three_eighth_no_bypass_grid_pair();
    for level in 0..3 {
        for cell in [
            Cell::Inv1,
            Cell::Nand2_1,
            Cell::Mux2_2,
            Cell::Clkbuf16,
            Cell::Edfxtp1,
        ] {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let switching = cell == Cell::Clkbuf16 && kind == CaseKind::Calibration;
                let precision = process::calibration_precision_for_invocation(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                assert_eq!(
                    precision.2,
                    if cell == Cell::Clkbuf16 {
                        0.375
                    } else if cell == Cell::Edfxtp1 {
                        0.5
                    } else {
                        1.0
                    }
                );
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    IntegrationMethod::Gear
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    None
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                assert_eq!(
                    process::calibration_device_bypass_for_invocation(
                        &profile,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    if switching { Some(false) } else { None }
                );
            }
        }
        for (cell, kind) in [
            (None, Some(CaseKind::Calibration)),
            (Some(Cell::Clkbuf16), None),
            (Some(Cell::Clkbuf16), Some(CaseKind::HeldOut)),
        ] {
            assert!(
                process::calibration_method_for_invocation(&profile, level, cell, kind).is_err()
            );
            assert!(process::calibration_order_for_invocation(&profile, cell, kind).is_err());
            assert!(process::calibration_iteration_limit_for_invocation(
                &profile, level, cell, kind
            )
            .is_err());
            assert!(
                process::calibration_device_bypass_for_invocation(&profile, cell, kind).is_err()
            );
        }
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_method_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
        assert!(process::calibration_iteration_limit_for_invocation(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration)
        )
        .is_err());
    }
}

fn full51_clock_split_no_bypass_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-split-no-bypass-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_split_no_bypass_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_split_no_bypass_grid_pair(),
        full51_clock_half_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockSplitNoBypassGrid,
        "trtol=5.00000000000000000e-1",
        "trtol=3.75000000000000000e-1",
        None,
    );
}

#[test]
fn clock_split_no_bypass_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_split_no_bypass_grid_pair());
}

#[test]
fn clock_split_no_bypass_grid_requires_exact_case_role_cell_and_level() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{CaseId, Cell, EventId, IntegrationMethod};
    let (inputs, profile) = full51_clock_split_no_bypass_grid_pair();
    let arm = crate::cell_current::full51_precision::Arm::ClockSplitNoBypassGrid;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in
            crate::cell_current::full51_precision::cases_for_arm(&inputs, kind, arm).unwrap()
        {
            let cell = inputs
                .events()
                .iter()
                .find(|e| e.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let precision = process::calibration_precision_for_case(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                    Some(case.id()),
                )
                .unwrap()
                .unwrap();
                let expected = if case.id().event().get() == 34
                    && case.id().slew_index() == 2
                    && case.id().load_index() == 6
                    && kind == CaseKind::Calibration
                {
                    0.375
                } else if matches!(cell, Cell::Clkbuf16 | Cell::Edfxtp1) {
                    0.5
                } else {
                    1.0
                };
                assert_eq!(precision.2, expected);
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    IntegrationMethod::Gear
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    None
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                for (wrong_cell, wrong_kind, wrong_case) in [
                    (None, Some(kind), Some(case.id())),
                    (Some(cell), None, Some(case.id())),
                    (Some(cell), Some(kind), None),
                    (Some(cell), Some(CaseKind::HeldOut), Some(case.id())),
                ] {
                    assert!(process::calibration_precision_for_case(
                        &profile, level, wrong_cell, wrong_kind, wrong_case
                    )
                    .is_err());
                }
            }
        }
    }
    let target =
        CaseId::try_new(EventId::try_new(34).unwrap(), CaseKind::Calibration, 2, 6).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&target)
    )
    .is_err());
    let outside =
        CaseId::try_new(EventId::try_new(13).unwrap(), CaseKind::Calibration, 1, 1).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&outside)
    )
    .is_err());
    for level in [3, usize::MAX] {
        assert!(process::calibration_precision_for_case(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration),
            Some(&target)
        )
        .is_err());
    }
}

fn full51_clock_split_coarse_no_bypass_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-split-coarse-no-bypass-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_split_coarse_no_bypass_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_split_coarse_no_bypass_grid_pair(),
        full51_clock_split_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockSplitCoarseNoBypassGrid,
        "trtol=5.00000000000000000e-1",
        "trtol=3.75000000000000000e-1",
        Some(0),
    );
}

#[test]
fn clock_split_coarse_no_bypass_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_split_coarse_no_bypass_grid_pair());
}

#[test]
fn clock_split_coarse_no_bypass_grid_requires_exact_case_role_cell_and_level() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{CaseId, Cell, EventId, IntegrationMethod};
    let (inputs, profile) = full51_clock_split_coarse_no_bypass_grid_pair();
    let arm = crate::cell_current::full51_precision::Arm::ClockSplitCoarseNoBypassGrid;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in
            crate::cell_current::full51_precision::cases_for_arm(&inputs, kind, arm).unwrap()
        {
            let cell = inputs
                .events()
                .iter()
                .find(|e| e.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let precision = process::calibration_precision_for_case(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                    Some(case.id()),
                )
                .unwrap()
                .unwrap();
                let expected = if case.id().event().get() == 34
                    && ((case.id().slew_index() == 2 && case.id().load_index() == 6)
                        || (case.id().slew_index() == 3
                            && case.id().load_index() == 1
                            && level == 0))
                    && kind == CaseKind::Calibration
                {
                    0.375
                } else if matches!(cell, Cell::Clkbuf16 | Cell::Edfxtp1) {
                    0.5
                } else {
                    1.0
                };
                assert_eq!(precision.2, expected);
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    IntegrationMethod::Gear
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    None
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                for (wrong_cell, wrong_kind, wrong_case) in [
                    (None, Some(kind), Some(case.id())),
                    (Some(cell), None, Some(case.id())),
                    (Some(cell), Some(kind), None),
                    (Some(cell), Some(CaseKind::HeldOut), Some(case.id())),
                ] {
                    assert!(process::calibration_precision_for_case(
                        &profile, level, wrong_cell, wrong_kind, wrong_case
                    )
                    .is_err());
                }
            }
        }
    }
    let target =
        CaseId::try_new(EventId::try_new(34).unwrap(), CaseKind::Calibration, 2, 6).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&target)
    )
    .is_err());
    let outside =
        CaseId::try_new(EventId::try_new(13).unwrap(), CaseKind::Calibration, 1, 1).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&outside)
    )
    .is_err());
    for level in [3, usize::MAX] {
        assert!(process::calibration_precision_for_case(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration),
            Some(&target)
        )
        .is_err());
    }
}

fn full51_clock_selective_no_bypass_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(
            "fixtures/cell-current/reference-profile-r2-full51-clock-selective-no-bypass-grid.json",
        ),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_selective_no_bypass_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_selective_no_bypass_grid_pair(),
        full51_clock_split_coarse_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockSelectiveNoBypassGrid,
        "trtol=5.00000000000000000e-1",
        "trtol=3.75000000000000000e-1",
        Some(2),
    );
}

#[test]
fn clock_selective_no_bypass_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_selective_no_bypass_grid_pair());
}

#[test]
fn clock_selective_no_bypass_grid_requires_exact_case_role_cell_and_level() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{CaseId, Cell, EventId, IntegrationMethod};
    let (inputs, profile) = full51_clock_selective_no_bypass_grid_pair();
    let arm = crate::cell_current::full51_precision::Arm::ClockSelectiveNoBypassGrid;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in
            crate::cell_current::full51_precision::cases_for_arm(&inputs, kind, arm).unwrap()
        {
            let cell = inputs
                .events()
                .iter()
                .find(|e| e.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let precision = process::calibration_precision_for_case(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                    Some(case.id()),
                )
                .unwrap()
                .unwrap();
                let expected = if case.id().event().get() == 34
                    && ((case.id().slew_index() == 2 && case.id().load_index() == 6)
                        || (case.id().slew_index() == 3
                            && case.id().load_index() == 1
                            && level == 0)
                        || (case.id().slew_index() == 3
                            && case.id().load_index() == 3
                            && level == 2))
                    && kind == CaseKind::Calibration
                {
                    0.375
                } else if matches!(cell, Cell::Clkbuf16 | Cell::Edfxtp1) {
                    0.5
                } else {
                    1.0
                };
                assert_eq!(precision.2, expected);
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    IntegrationMethod::Gear
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    None
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                for (wrong_cell, wrong_kind, wrong_case) in [
                    (None, Some(kind), Some(case.id())),
                    (Some(cell), None, Some(case.id())),
                    (Some(cell), Some(kind), None),
                    (Some(cell), Some(CaseKind::HeldOut), Some(case.id())),
                ] {
                    assert!(process::calibration_precision_for_case(
                        &profile, level, wrong_cell, wrong_kind, wrong_case
                    )
                    .is_err());
                }
            }
        }
    }
    let target =
        CaseId::try_new(EventId::try_new(34).unwrap(), CaseKind::Calibration, 2, 6).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&target)
    )
    .is_err());
    let outside =
        CaseId::try_new(EventId::try_new(13).unwrap(), CaseKind::Calibration, 1, 1).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&outside)
    )
    .is_err());
    for level in [3, usize::MAX] {
        assert!(process::calibration_precision_for_case(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration),
            Some(&target)
        )
        .is_err());
    }
}

fn full51_clock_selective_fine_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-full51-clock-selective-fine-grid.json"),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}

#[test]
fn clock_selective_fine_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_selective_fine_grid_pair(),
        full51_clock_selective_no_bypass_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockSelectiveFineGrid,
        "trtol=3.75000000000000000e-1",
        "trtol=6.25000000000000000e-1",
        Some(2),
    );
}

#[test]
fn clock_selective_fine_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_selective_fine_grid_pair());
}

#[test]
fn clock_selective_fine_grid_requires_exact_case_role_cell_and_level() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_selective_case_context(
        full51_clock_selective_fine_grid_pair(),
        crate::cell_current::full51_precision::Arm::ClockSelectiveFineGrid,
    );
}
fn check_selective_case_context(
    pair: (InputManifest, ReferenceProfile),
    arm: crate::cell_current::full51_precision::Arm,
) {
    use crate::cell_current::{CaseId, Cell, EventId, IntegrationMethod};
    let (inputs, profile) = pair;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in
            crate::cell_current::full51_precision::cases_for_arm(&inputs, kind, arm).unwrap()
        {
            let cell = inputs
                .events()
                .iter()
                .find(|e| e.id() == case.id().event())
                .unwrap()
                .cell();
            for level in 0..3 {
                let precision = process::calibration_precision_for_case(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                    Some(case.id()),
                )
                .unwrap()
                .unwrap();
                let expected = if case.id().event().get() == 34
                    && case.id().slew_index() == 3
                    && case.id().load_index() == 3
                    && level == 2
                    && kind == CaseKind::Calibration
                {
                    0.625
                } else if case.id().event().get() == 34
                    && ((case.id().slew_index() == 2 && case.id().load_index() == 6)
                        || (case.id().slew_index() == 3
                            && case.id().load_index() == 1
                            && level == 0)
                        || (case.id().slew_index() == 3
                            && case.id().load_index() == 3
                            && level == 2)
                        || (arm == crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid && case.id().slew_index() == 5 && case.id().load_index() == 1 && level == 1))
                    && kind == CaseKind::Calibration
                {
                    0.375
                } else if matches!(cell, Cell::Clkbuf16 | Cell::Edfxtp1) {
                    0.5
                } else {
                    1.0
                };
                assert_eq!(precision.2, expected);
                let expected_bypass = (cell == Cell::Clkbuf16
                    && kind == CaseKind::Calibration
                    && !(case.id().event().get() == 34
                        && case.id().slew_index() == 3
                        && case.id().load_index() == 3
                        && level == 2))
                    .then_some(false);
                assert_eq!(
                    process::calibration_device_bypass_for_case(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind),
                        Some(case.id())
                    )
                    .unwrap(),
                    expected_bypass
                );
                assert_eq!(
                    process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    IntegrationMethod::Gear
                );
                assert_eq!(
                    process::calibration_order_for_invocation(&profile, Some(cell), Some(kind))
                        .unwrap(),
                    None
                );
                assert_eq!(
                    process::calibration_iteration_limit_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(kind)
                    )
                    .unwrap(),
                    Some(1_000_000)
                );
                for (wrong_cell, wrong_kind, wrong_case) in [
                    (None, Some(kind), Some(case.id())),
                    (Some(cell), None, Some(case.id())),
                    (Some(cell), Some(kind), None),
                    (Some(cell), Some(CaseKind::HeldOut), Some(case.id())),
                ] {
                    assert!(process::calibration_precision_for_case(
                        &profile, level, wrong_cell, wrong_kind, wrong_case
                    )
                    .is_err());
                    assert!(process::calibration_device_bypass_for_case(
                        &profile, level, wrong_cell, wrong_kind, wrong_case
                    )
                    .is_err());
                }
            }
        }
    }
    let target =
        CaseId::try_new(EventId::try_new(34).unwrap(), CaseKind::Calibration, 2, 6).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&target)
    )
    .is_err());
    let outside =
        CaseId::try_new(EventId::try_new(13).unwrap(), CaseKind::Calibration, 1, 1).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&outside)
    )
    .is_err());
    for level in [3, usize::MAX] {
        assert!(process::calibration_precision_for_case(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration),
            Some(&target)
        )
        .is_err());
    }
}

#[test]
fn clock_selective_fine_grid_exact_retained_finest_deck_and_context_boundary() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_selective_retained_finest_deck(
        full51_clock_selective_fine_grid_pair(),
        crate::cell_current::full51_precision::Arm::ClockSelectiveFineGrid,
    );
}
fn check_selective_retained_finest_deck(
    pair: (InputManifest, ReferenceProfile),
    arm: crate::cell_current::full51_precision::Arm,
) {
    use crate::cell_current::{CaseId, Cell, EventId};
    use sha2::{Digest, Sha256 as DigestSha256};
    let (inputs, profile) = pair;
    let target =
        CaseId::try_new(EventId::try_new(34).unwrap(), CaseKind::Calibration, 3, 3).unwrap();
    let cases =
        crate::cell_current::full51_precision::cases_for_arm(&inputs, CaseKind::Calibration, arm)
            .unwrap();
    let case = cases.iter().find(|case| case.id() == &target).unwrap();
    let deck = render_checked_deck(&inputs, &profile, case, 2).unwrap();
    // The retained D15 passing matrix fixes this exact deck, including omitted frontend commands.
    assert_eq!(
        format!("{:x}", DigestSha256::digest(deck.text().as_bytes())),
        "ce918287beb28e03cac2f05a2132d53df0e840e5a2e7c541701f8e82aee94f1a"
    );
    assert!(process::calibration_device_bypass_for_invocation(
        &profile,
        Some(Cell::Clkbuf16),
        Some(CaseKind::Calibration)
    )
    .is_err());
    for level in [3, usize::MAX] {
        assert!(process::calibration_device_bypass_for_case(
            &profile,
            level,
            Some(Cell::Clkbuf16),
            Some(CaseKind::Calibration),
            Some(&target)
        )
        .is_err());
    }
    let outside =
        CaseId::try_new(EventId::try_new(13).unwrap(), CaseKind::Calibration, 1, 1).unwrap();
    assert!(process::calibration_device_bypass_for_case(
        &profile,
        2,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&outside)
    )
    .is_err());
    assert!(process::calibration_device_bypass_for_case(
        &profile,
        2,
        Some(Cell::Inv1),
        Some(CaseKind::Calibration),
        Some(&target)
    )
    .is_err());
}

fn full51_clock_selective_midpoint_grid_pair() -> (InputManifest, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(
        &bytes(
            "fixtures/cell-current/reference-profile-r2-full51-clock-selective-midpoint-grid.json",
        ),
        &inputs,
    )
    .unwrap();
    (inputs, profile)
}
#[test]
fn clock_selective_midpoint_grid_exact_full_clock_coverage_and_closed_scope() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_bypass_iteration_grid_deck_delta(
        full51_clock_selective_midpoint_grid_pair(),
        full51_clock_selective_fine_grid_pair().1,
        crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid,
        "trtol=5.00000000000000000e-1",
        "trtol=3.75000000000000000e-1",
        Some(1),
    );
}
#[test]
fn clock_selective_midpoint_grid_successful_duplicate_controls_stay_fresh_across_windows() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_clock_grid_fresh_controls(full51_clock_selective_midpoint_grid_pair());
}
#[test]
fn clock_selective_midpoint_grid_requires_exact_case_role_cell_and_level() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_selective_case_context(
        full51_clock_selective_midpoint_grid_pair(),
        crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid,
    );
}
#[test]
fn clock_selective_midpoint_grid_exact_retained_finest_deck_and_context_boundary() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_selective_retained_finest_deck(
        full51_clock_selective_midpoint_grid_pair(),
        crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid,
    );
}

const CLOCK_SELECTIVE_MIDPOINT_CALIBRATION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clock-selective-midpoint-provisional.json";

#[test]
fn clock_selective_midpoint_calibration_exact_recipe_full_grid_and_unchanged_qualification() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::full51_precision::{self, Arm};
    use sha2::{Digest, Sha256 as DigestSha256};
    let (inputs, diagnostic) = full51_clock_selective_midpoint_grid_pair();
    let promoted = parse_profile(&bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION), &inputs).unwrap();
    assert!(promoted.clock_selective_midpoint_calibration());
    assert!(promoted.full51_precision_arm().is_none());
    let mut expected: serde_json::Value = serde_json::from_slice(&bytes(
        "fixtures/cell-current/reference-profile-r2-full51-clock-selective-midpoint-grid.json",
    ))
    .unwrap();
    expected
        .as_object_mut()
        .unwrap()
        .remove("full51_precision_diagnostic_arm");
    expected["source_point_calibration_arm"] = serde_json::json!("mux-charge-quarter-clock-125fs");
    expected["calibration_truncation_recipe"] =
        serde_json::json!("clock-selective-midpoint-edf-half");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION))
            .unwrap()
    );
    assert!(bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION).len() < 4 * 1024 * 1024);
    let mut padded = bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION);
    padded.push(b' ');
    assert!(parse_profile(&padded, &inputs).is_err());
    let (issue, review, _) = records(&inputs, &promoted);
    NativeAttemptAdmission::try_new_calibration(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    NativeAttemptAdmission::try_new_source_point_qualification(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(NativeAttemptAdmission::try_new_full51_precision(
        &inputs,
        &promoted,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_five_case_probe(
        &inputs,
        &promoted,
        issue,
        &review,
        &ready()
    )
    .is_err());
    assert!(preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::HeldOut
    )
    .is_err());
    let qualification = preparation_diagnostic::source_point_qualification_cases(
        &inputs,
        &promoted,
        CaseKind::Calibration,
    )
    .unwrap();
    let ordered: Vec<_> = qualification
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    let inventory_bytes =
        bytes("fixtures/cell-current/clock-balance-qualification-conditions.json");
    assert_eq!(
        format!("{:x}", DigestSha256::digest(&inventory_bytes)),
        preparation_diagnostic::CLOCK_BALANCE_INVENTORY_SHA256
    );
    let inventory: serde_json::Value = serde_json::from_slice(&inventory_bytes).unwrap();
    assert_eq!(
        serde_json::to_value(&ordered).unwrap(),
        inventory["conditions"]
    );
    let new_inventory_bytes =
        bytes("fixtures/cell-current/clock-selective-midpoint-qualification-conditions.json");
    assert_eq!(
        format!("{:x}", DigestSha256::digest(&new_inventory_bytes)),
        preparation_diagnostic::CLOCK_SELECTIVE_MIDPOINT_INVENTORY_SHA256
    );
    let new_inventory: serde_json::Value = serde_json::from_slice(&new_inventory_bytes).unwrap();
    assert_eq!(
        serde_json::to_vec(&new_inventory["conditions"]).unwrap(),
        serde_json::to_vec(&inventory["conditions"]).unwrap()
    );
    assert_eq!(
        new_inventory["profile_sha256"],
        promoted.profile_sha256().as_str()
    );
    assert_eq!(
        new_inventory["parent_qualification_inventory_sha256"],
        preparation_diagnostic::CLOCK_BALANCE_INVENTORY_SHA256
    );
    assert_eq!(
        new_inventory["recipe_diagnostic_seal_sha256"],
        "f28af5bcaf999bff1c3cceee87c9db66692ebaada683a4d812ca0df05810ab69"
    );
    assert_eq!(
        new_inventory["added_conditions"],
        inventory["added_conditions"]
    );
    let selected: std::collections::BTreeSet<_> = ordered.into_iter().collect();
    assert_eq!(selected.len(), 690);
    let diagnostic_coordinates = Arm::ClockSelectiveMidpointGrid.coordinates();
    assert_eq!(
        diagnostic_coordinates
            .iter()
            .filter(|coord| selected.contains(coord))
            .count(),
        16
    );
    let mut all = std::collections::BTreeSet::new();
    let mut subset = std::collections::BTreeSet::new();
    let (mut requests, mut qualification_requests, mut matched_diagnostic) = (0, 0, 0);
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for case in events::cases(&inputs, kind).unwrap() {
            let coordinate = (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            );
            for level in 0..3 {
                let deck = render_checked_deck(&inputs, &promoted, &case, level).unwrap();
                assert!(!deck.text().contains("maxord="));
                assert!(deck.text().contains("itl4=1000000"));
                if diagnostic_coordinates.contains(&coordinate) {
                    let original = render_checked_deck(&inputs, &diagnostic, &case, level).unwrap();
                    assert_eq!(deck.bytes(), original.bytes());
                    matched_diagnostic += 1;
                }
                if coordinate == (34, 3, 3) && kind == CaseKind::Calibration && level == 2 {
                    assert_eq!(
                        format!("{:x}", DigestSha256::digest(deck.bytes())),
                        "ce918287beb28e03cac2f05a2132d53df0e840e5a2e7c541701f8e82aee94f1a"
                    );
                }
                let hash = deck.into_invocation().deck_sha256().as_str().to_owned();
                all.insert(hash.clone());
                requests += 1;
                if selected.contains(&coordinate) {
                    subset.insert(hash);
                    qualification_requests += 1;
                }
            }
        }
    }
    assert_eq!(
        (
            requests,
            all.len(),
            qualification_requests,
            subset.len(),
            matched_diagnostic
        ),
        (37044, 13020, 6210, 2592, 909)
    );
    // The diagnostic remains restricted even though production admits the full canonical grid.
    assert!(full51_precision::cases_for_arm(
        &inputs,
        CaseKind::HeldOut,
        Arm::ClockSelectiveMidpointGrid
    )
    .is_err());
}

#[test]
fn clock_selective_midpoint_calibration_requires_full_canonical_case_role_cell_and_level() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::{CaseId, Cell, EventId};
    let (inputs, diagnostic) = full51_clock_selective_midpoint_grid_pair();
    let profile = parse_profile(&bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION), &inputs).unwrap();
    let empty_repository = Root::new();
    let unreserved = empty_repository.0.join("scratch/cell-current");
    assert!(verify_cell_truncation_prerequisite(&unreserved, &profile).is_err());
    assert!(!unreserved.exists());
    // This canonical nonclock coordinate is outside the fixed diagnostic's 101 cases.
    let case = CaseId::try_new(EventId::try_new(0).unwrap(), CaseKind::Calibration, 1, 1).unwrap();
    assert!(process::calibration_precision_for_case(
        &diagnostic,
        0,
        Some(Cell::Inv1),
        Some(case.kind()),
        Some(&case)
    )
    .is_err());
    assert_eq!(
        process::calibration_precision_for_case(
            &profile,
            0,
            Some(Cell::Inv1),
            Some(case.kind()),
            Some(&case)
        )
        .unwrap()
        .unwrap()
        .2,
        1.0
    );
    assert_eq!(
        process::calibration_device_bypass_for_case(
            &profile,
            0,
            Some(Cell::Inv1),
            Some(case.kind()),
            Some(&case)
        )
        .unwrap(),
        None
    );
    assert!(process::calibration_device_bypass_for_invocation(
        &profile,
        Some(Cell::Inv1),
        Some(case.kind())
    )
    .is_err());
    for (cell, kind, context) in [
        (None, Some(case.kind()), Some(&case)),
        (Some(Cell::Inv1), None, Some(&case)),
        (Some(Cell::Inv1), Some(case.kind()), None),
        (Some(Cell::Clkbuf16), Some(case.kind()), Some(&case)),
        (
            Some(Cell::Inv1),
            Some(CaseKind::CalibrationFinalControl),
            Some(&case),
        ),
        (Some(Cell::Inv1), Some(CaseKind::HeldOut), Some(&case)),
    ] {
        assert!(process::calibration_precision_for_case(&profile, 0, cell, kind, context).is_err());
        assert!(
            process::calibration_device_bypass_for_case(&profile, 0, cell, kind, context).is_err()
        );
    }
    for level in [3, usize::MAX] {
        assert!(process::calibration_precision_for_case(
            &profile,
            level,
            Some(Cell::Inv1),
            Some(case.kind()),
            Some(&case)
        )
        .is_err());
        assert!(process::calibration_device_bypass_for_case(
            &profile,
            level,
            Some(Cell::Inv1),
            Some(case.kind()),
            Some(&case)
        )
        .is_err());
    }
    let heldout = CaseId::try_new(EventId::try_new(0).unwrap(), CaseKind::HeldOut, 1, 1).unwrap();
    assert!(process::calibration_precision_for_case(
        &profile,
        0,
        Some(Cell::Inv1),
        Some(heldout.kind()),
        Some(&heldout)
    )
    .is_err());
}

#[test]
fn clock_selective_midpoint_calibration_failure_preserves_qualification_caps_and_records() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    check_source_point_publication(
        CLOCK_SELECTIVE_MIDPOINT_CALIBRATION,
        preparation_diagnostic::CLOCK_SELECTIVE_MIDPOINT_INVENTORY_SHA256,
        2592,
    );
}

#[cfg(unix)]
#[test]
fn clock_selective_midpoint_calibration_prerequisite_reader_requires_all_seven_no_follow_records() {
    use crate::cell_current::full51_precision::{
        verify_clock_selective_midpoint_calibration_prerequisite,
        CLOCK_SELECTIVE_MIDPOINT_PREREQUISITE_RECORDS,
    };
    let root = Root::new();
    assert!(evidence::read_clock_selective_midpoint_calibration_prerequisite(&root.0).is_err());
    let attempt_root = root.0.join(
        ".worktrees/native-clock-selective-midpoint-grid-diagnostic-build/scratch/cell-current",
    );
    fs::create_dir_all(&attempt_root).unwrap();
    let _attempt = evidence::new_attempt(
        &attempt_root,
        "full51-clock-selective-midpoint-grid-20261015-r2-1",
    )
    .unwrap();
    for (index, (path, _, _)) in CLOCK_SELECTIVE_MIDPOINT_PREREQUISITE_RECORDS
        .iter()
        .enumerate()
    {
        let file = root.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        if index == 6 {
            assert!(
                evidence::read_clock_selective_midpoint_calibration_prerequisite(&root.0).is_err()
            );
        }
        fs::write(file, b"{}").unwrap();
    }
    let records =
        evidence::read_clock_selective_midpoint_calibration_prerequisite(&root.0).unwrap();
    assert!(verify_clock_selective_midpoint_calibration_prerequisite(&records).is_err());
    for (path, _, _) in CLOCK_SELECTIVE_MIDPOINT_PREREQUISITE_RECORDS {
        let file = root.0.join(path);
        fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink("missing", &file).unwrap();
        assert!(evidence::read_clock_selective_midpoint_calibration_prerequisite(&root.0).is_err());
        fs::remove_file(&file).unwrap();
        fs::write(&file, b"{}").unwrap();
    }
    let parent = root.0.join(
        "target/full51-clock-selective-midpoint-grid-archive-preparation-20261015/complete-result",
    );
    fs::rename(&parent, parent.with_extension("kept")).unwrap();
    std::os::unix::fs::symlink(parent.with_extension("kept"), &parent).unwrap();
    assert!(evidence::read_clock_selective_midpoint_calibration_prerequisite(&root.0).is_err());
}

#[test]
#[ignore = "requires the genuine sealed D37 101-pass records; no simulator calls"]
fn clock_selective_midpoint_calibration_prerequisite_matches_actual_closed_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let records =
        evidence::read_clock_selective_midpoint_calibration_prerequisite(repository).unwrap();
    crate::cell_current::full51_precision::verify_clock_selective_midpoint_calibration_prerequisite(&records).unwrap();
    for index in 0..7 {
        let mut changed = records.clone();
        changed[index].push(b' ');
        assert!(crate::cell_current::full51_precision::verify_clock_selective_midpoint_calibration_prerequisite(&changed).is_err());
    }
}

const NAND_BASELINE_CALIBRATION: &str =
    "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json";

#[test]
fn nand_baseline_preserves_qualification_and_all_nand_decks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::Cell;
    let (inputs, _) = fine_grid_pair();
    let restored = parse_profile(&bytes(NAND_BASELINE_CALIBRATION), &inputs).unwrap();
    let midpoint = parse_profile(&bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION), &inputs).unwrap();
    let earlier = parse_profile(&bytes(SOURCE_POINT_QUARTER_CALIBRATION), &inputs).unwrap();
    let mut expected: serde_json::Value =
        serde_json::from_slice(&bytes(CLOCK_SELECTIVE_MIDPOINT_CALIBRATION)).unwrap();
    expected["calibration_truncation_recipe"] =
        serde_json::json!("nand-baseline-clock-selective-midpoint-edf-half");
    assert_eq!(
        expected,
        serde_json::from_slice::<serde_json::Value>(&bytes(NAND_BASELINE_CALIBRATION)).unwrap()
    );
    let mut changed = bytes(NAND_BASELINE_CALIBRATION);
    changed.push(b' ');
    assert!(parse_profile(&changed, &inputs).is_err());
    assert!(
        restored.nand_baseline_calibration() && restored.clock_selective_midpoint_calibration()
    );
    assert!(!midpoint.nand_baseline_calibration());
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let old =
            preparation_diagnostic::source_point_qualification_cases(&inputs, &midpoint, kind)
                .unwrap();
        let new =
            preparation_diagnostic::source_point_qualification_cases(&inputs, &restored, kind)
                .unwrap();
        assert_eq!(
            old.iter().map(|c| c.id()).collect::<Vec<_>>(),
            new.iter().map(|c| c.id()).collect::<Vec<_>>()
        );
        assert_eq!(new.len(), 690);
        for case in events::cases(&inputs, kind).unwrap() {
            let is_nand = (2..10).contains(&case.id().event().get());
            if !is_nand && (case.id().slew_index(), case.id().load_index()) != (2, 4) {
                continue;
            }
            for level in 0..3 {
                let actual = crate::cell_current::deck::render_checked_deck(
                    &inputs, &restored, &case, level,
                )
                .unwrap();
                let parent = if is_nand { &earlier } else { &midpoint };
                let expected =
                    crate::cell_current::deck::render_checked_deck(&inputs, parent, &case, level)
                        .unwrap();
                assert_eq!(
                    actual.bytes(),
                    expected.bytes(),
                    "{:?} level{level}",
                    case.id()
                );
                if is_nand {
                    assert_eq!(
                        process::calibration_relative_tolerance_for_invocation(
                            &restored,
                            level,
                            Some(Cell::Nand2_1),
                            Some(kind)
                        )
                        .unwrap(),
                        1e-6
                    );
                }
            }
        }
    }
    preparation_diagnostic::verify_nand_baseline_probe_decks(&inputs, &restored).unwrap();
    assert!(preparation_diagnostic::verify_nand_baseline_probe_decks(&inputs, &midpoint).is_err());
    assert!(preparation_diagnostic::nand_baseline_probe_cases(&inputs, CaseKind::HeldOut).is_err());
    for (cell, kind, level) in [
        (None, Some(CaseKind::Calibration), 0),
        (Some(Cell::Nand2_1), None, 0),
        (Some(Cell::Nand2_1), Some(CaseKind::HeldOut), 0),
        (Some(Cell::Nand2_1), Some(CaseKind::Calibration), 3),
    ] {
        assert!(process::calibration_relative_tolerance_for_invocation(
            &restored, level, cell, kind
        )
        .is_err());
    }
}

#[test]
fn nand_baseline_probe_keeps_fixed_label_caps_and_failure_evidence() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _) = fine_grid_pair();
    let profile = parse_profile(&bytes(NAND_BASELINE_CALIBRATION), &inputs).unwrap();
    let scope = preparation_diagnostic::PreparationScope::NandBaselineProbe;
    for label in ["nand-wrong", "nand-baseline-probe-20261016-r2-1"] {
        let (issue, review, mut resolver) = records(&inputs, &profile);
        let root = Root::new();
        let mut driver = FailureDriver {
            reserved: 0,
            calls: 0,
        };
        let result = preparation_diagnostic::publish_scope_at_with(
            &inputs,
            &profile,
            &root.0,
            label,
            &ready(),
            issue,
            review,
            &mut resolver,
            &mut driver,
            scope,
        );
        if label == "nand-wrong" {
            assert!(result.is_err());
            assert_eq!(driver.reserved, 0);
            assert_eq!(driver.calls, 0);
            assert!(!root.0.join(label).exists());
            continue;
        }
        assert!(!result.unwrap().is_complete());
        let dir = root.0.join(label);
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("nand-baseline-probe-result.json")).unwrap())
                .unwrap();
        assert_eq!(value["outcome"], "NAND_BASELINE_PROBE_BLOCKED");
        assert_eq!(value["case_count"], 1);
        assert_eq!(value["requested_invocation_count"], 9);
        assert_eq!(value["validated_case_count"], 0);
        for name in [
            "qualification-result.json",
            "summary.json",
            "candidate-model.json",
        ] {
            assert!(!dir.join(name).exists());
        }
    }
    check_source_point_publication(
        NAND_BASELINE_CALIBRATION,
        "ed241b80f19c2bb301641d0aa878731ec419a5e0b1dcfb3b21d994d44fcbaec5",
        2592,
    );
}

fn uneven_grid_pilot_pair() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
    let (inputs, _) = fine_grid_pair();
    let base = parse_profile(
        &bytes("fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &inputs,
    )
    .unwrap();
    let pilot =
        crate::cell_current::pilot::parse(crate::cell_current::pilot::POLICY_BYTES, &inputs, &base)
            .unwrap();
    (inputs, base, pilot)
}

#[test]
fn uneven_grid_pilot_is_admitted_only_with_its_derived_profile_and_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, base, pilot) = uneven_grid_pilot_pair();
    let (issue, review, _) = records(&inputs, &pilot);
    let (_, base_review, _) = records(&inputs, &base);
    assert!(NativeAttemptAdmission::try_new_pilot(
        &inputs,
        &pilot,
        issue.clone(),
        &review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_pilot(
        &inputs,
        &pilot,
        issue.clone(),
        &base_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_pilot(
        &inputs,
        &base,
        issue.clone(),
        &base_review,
        &ready()
    )
    .is_err());
    // No other route admits the pilot profile.
    for admitted in [
        NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &pilot,
            issue.clone(),
            &review,
            &ready(),
        )
        .is_ok(),
        NativeAttemptAdmission::try_new_five_case_probe(
            &inputs,
            &pilot,
            issue.clone(),
            &review,
            &ready(),
        )
        .is_ok(),
        NativeAttemptAdmission::try_new_preparation_qualification(
            &inputs,
            &pilot,
            issue.clone(),
            &review,
            &ready(),
        )
        .is_ok(),
        NativeAttemptAdmission::try_new_full51_precision(
            &inputs,
            &pilot,
            issue.clone(),
            &review,
            &ready(),
        )
        .is_ok(),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            !admitted.1,
            "route {} admitted the pilot profile",
            admitted.0
        );
    }
}

#[test]
fn uneven_grid_pilot_failure_is_blocked_and_never_a_model() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, pilot) = uneven_grid_pilot_pair();
    let limits = inputs.phase_limits().calibration().for_pilot();
    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 12 * 3600);
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 600);
    assert_eq!(limits.attempt_byte_cap(), 64 * 1024 * 1024 * 1024);
    let (issue, review, mut resolver) = records(&inputs, &pilot);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    // The fixed label is required before any reservation.
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &pilot,
        &root.0,
        "pilot-other-label",
        &ready(),
        issue.clone(),
        review.clone(),
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Pilot,
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &pilot,
        &root.0,
        preparation_diagnostic::PILOT_LABEL,
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Pilot,
    )
    .unwrap();
    assert!(!result.is_complete() && !result.is_finished_with_failures());
    let dir = root.0.join(preparation_diagnostic::PILOT_LABEL);
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("pilot-result.json")).unwrap()).unwrap();
    assert_eq!(terminal["outcome"], "PILOT_BLOCKED");
    assert_eq!(terminal["resources"]["child_wall_timeout_s"], 600);
    assert_eq!(terminal["resources"]["maximum_samples"], 1_000_000);
    assert_eq!(terminal["case_count"], 145);
    assert_eq!(terminal["requested_invocation_count"], 1305);
    assert_eq!(terminal["expected_distinct_decks"], 795);
    assert_eq!(terminal["resources"]["raw_byte_cap"], 48 * 1024 * 1024);
    assert_eq!(
        terminal["approved_contract_sha256"],
        preparation_diagnostic::PILOT_CONTRACT_SHA256
    );
    for name in [
        "qualification-result.json",
        "summary.json",
        "candidate-model.json",
    ] {
        assert!(!dir.join(name).exists());
    }
}

/// Every native child is launched, counted and returns the driver's recorded
/// failure: a contained timeout at even ordinals, a recognized solver abort at
/// odd ones, or an unrecorded crash at `fatal_ordinal`. No simulator runs.
struct PilotTimeoutFake {
    ordinal: usize,
    fatal_ordinal: Option<usize>,
    cancel: Arc<AtomicBool>,
    launched: Arc<std::sync::Mutex<Vec<(usize, String)>>>,
    numerical: Option<serde_json::Value>,
}
impl NativeCalibrationDriver for PilotTimeoutFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        Some(self.cancel.clone())
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        self.numerical.take()
    }
    fn fork_call(&mut self, ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        Ok(Box::new(Self {
            ordinal,
            fatal_ordinal: self.fatal_ordinal,
            cancel: self.cancel.clone(),
            launched: self.launched.clone(),
            numerical: None,
        }))
    }
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        admission: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        _: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        assert!(admission.is_pilot());
        budget.admit_launch()?;
        budget.record_child_spawn();
        let deck = render_checked_deck(inputs, profile, case, key.level() as usize)?
            .into_invocation()
            .deck_sha256()
            .as_str()
            .to_owned();
        self.launched
            .lock()
            .unwrap()
            .push((self.ordinal, deck.clone()));
        if Some(self.ordinal) == self.fatal_ordinal {
            return Err(Error::Process("synthetic unrecognized crash".into()));
        }
        budget.reserve_native_diagnostic_streams(0, 0)?;
        budget.reserve_artifact(20)?;
        budget.release_readiness_staging_after_cleanup()?;
        let kind = if self.ordinal % 2 == 0 {
            "child_timeout"
        } else {
            "solver_abort"
        };
        self.numerical = Some(serde_json::json!({"kind": kind, "deck_sha256": deck}));
        Err(Error::Process(
            "R2 checked native child failed and was recorded".into(),
        ))
    }
}

fn settling_probe_pair() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
    let (inputs, base, pilot) = uneven_grid_pilot_pair();
    let probe = crate::cell_current::pilot::parse_settling_probe(
        crate::cell_current::pilot::PROBE_POLICY_BYTES,
        &inputs,
        &base,
    )
    .unwrap();
    let _ = pilot;
    (inputs, base, probe)
}

#[test]
fn settling_probe_is_admitted_only_with_its_derived_profile_and_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, base, probe) = settling_probe_pair();
    let (_, _, pilot) = uneven_grid_pilot_pair();
    let (issue, review, _) = records(&inputs, &probe);
    let (_, pilot_review, _) = records(&inputs, &pilot);
    let admission = NativeAttemptAdmission::try_new_settling_probe(
        &inputs,
        &probe,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(admission.is_pilot());
    for refused in [
        NativeAttemptAdmission::try_new_settling_probe(
            &inputs,
            &probe,
            issue.clone(),
            &pilot_review,
            &ready(),
        )
        .is_ok(),
        NativeAttemptAdmission::try_new_settling_probe(
            &inputs,
            &pilot,
            issue.clone(),
            &pilot_review,
            &ready(),
        )
        .is_ok(),
        NativeAttemptAdmission::try_new_pilot(&inputs, &probe, issue.clone(), &review, &ready())
            .is_ok(),
        NativeAttemptAdmission::try_new_calibration(
            &inputs,
            &probe,
            issue.clone(),
            &review,
            &ready(),
        )
        .is_ok(),
    ] {
        assert!(!refused);
    }
    let _ = base;
}

#[test]
fn settling_probe_failure_is_blocked_and_never_a_model() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, probe) = settling_probe_pair();
    let (issue, review, mut resolver) = records(&inputs, &probe);
    let root = Root::new();
    let mut driver = FailureDriver {
        reserved: 0,
        calls: 0,
    };
    assert!(preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &probe,
        &root.0,
        preparation_diagnostic::PILOT_LABEL,
        &ready(),
        issue.clone(),
        review.clone(),
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::SettlingProbe,
    )
    .is_err());
    assert_eq!(driver.reserved, 0);
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &probe,
        &root.0,
        preparation_diagnostic::SETTLING_PROBE_LABEL,
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::SettlingProbe,
    )
    .unwrap();
    assert!(!result.is_complete() && !result.is_finished_with_failures());
    let dir = root.0.join(preparation_diagnostic::SETTLING_PROBE_LABEL);
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("settling-probe-result.json")).unwrap()).unwrap();
    assert_eq!(terminal["outcome"], "PROBE_BLOCKED");
    assert_eq!(terminal["case_count"], 72);
    assert_eq!(terminal["requested_invocation_count"], 648);
    assert_eq!(terminal["expected_distinct_decks"], 288);
    assert_eq!(terminal["resources"]["raw_byte_cap"], 64 * 1024 * 1024);
    assert_eq!(terminal["resources"]["maximum_samples"], 1_500_000);
    assert_eq!(terminal["resources"]["child_wall_timeout_s"], 1800);
    assert_eq!(
        terminal["approved_contract_sha256"],
        preparation_diagnostic::SETTLING_PROBE_CONTRACT_SHA256
    );
    for name in ["pilot-result.json", "summary.json", "candidate-model.json"] {
        assert!(!dir.join(name).exists());
    }
}

#[test]
fn settling_probe_records_failures_and_never_reruns_a_failed_deck() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, probe) = settling_probe_pair();
    let (issue, review, mut resolver) = records(&inputs, &probe);
    let root = Root::new();
    let launched = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut driver = PilotTimeoutFake {
        ordinal: 0,
        fatal_ordinal: None,
        cancel: Arc::new(AtomicBool::new(false)),
        launched: launched.clone(),
        numerical: None,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &probe,
        &root.0,
        preparation_diagnostic::SETTLING_PROBE_LABEL,
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::SettlingProbe,
    )
    .unwrap();
    assert!(!result.is_complete() && result.is_finished_with_failures());
    let launched = launched.lock().unwrap().clone();
    let decks: std::collections::HashSet<_> = launched.iter().map(|(_, d)| d.clone()).collect();
    assert_eq!(
        launched.len(),
        preparation_diagnostic::SETTLING_PROBE_DISTINCT_DECKS
    );
    assert_eq!(decks.len(), launched.len());
    let dir = root.0.join(preparation_diagnostic::SETTLING_PROBE_LABEL);
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("settling-probe-result.json")).unwrap()).unwrap();
    assert_eq!(terminal["outcome"], "PROBE_FINISHED_WITH_FAILURES");
    assert_eq!(terminal["launched_invocation_count"], 288);
    let mut states = std::collections::BTreeMap::<String, usize>::new();
    for entry in fs::read_dir(dir.join("diagnostic-cases")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let report: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for row in report["invocations"].as_array().unwrap() {
            *states
                .entry(row["state"].as_str().unwrap().to_owned())
                .or_default() += 1;
        }
    }
    let native = states.get("timed_out").copied().unwrap_or(0)
        + states.get("solver_aborted").copied().unwrap_or(0);
    assert_eq!(native, 288, "{states:?}");
    assert_eq!(states.get("not_rerun_failed_deck").copied(), Some(360));
}

#[test]
fn uneven_grid_pilot_records_timeouts_and_never_reruns_a_failed_deck() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, pilot) = uneven_grid_pilot_pair();
    let (issue, review, mut resolver) = records(&inputs, &pilot);
    let root = Root::new();
    let launched = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut driver = PilotTimeoutFake {
        ordinal: 0,
        fatal_ordinal: None,
        cancel: Arc::new(AtomicBool::new(false)),
        launched: launched.clone(),
        numerical: None,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &pilot,
        &root.0,
        preparation_diagnostic::PILOT_LABEL,
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Pilot,
    )
    .unwrap();
    assert!(!result.is_complete() && result.is_finished_with_failures());
    // Each distinct deck launched exactly once.
    let launched = launched.lock().unwrap().clone();
    let decks: HashMap<_, _> = launched
        .iter()
        .map(|(ordinal, deck)| (deck.clone(), *ordinal))
        .collect();
    assert_eq!(launched.len(), preparation_diagnostic::PILOT_DISTINCT_DECKS);
    assert_eq!(decks.len(), launched.len());

    let dir = root.0.join(preparation_diagnostic::PILOT_LABEL);
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("pilot-result.json")).unwrap()).unwrap();
    assert_eq!(terminal["outcome"], "PILOT_FINISHED_WITH_FAILURES");
    assert_eq!(terminal["launched_invocation_count"], 795);
    assert_eq!(terminal["returned_invocation_count"], 0);
    assert_eq!(terminal["validated_case_count"], 0);
    assert_eq!(terminal["resources"]["child_wall_timeout_s"], 600);
    let mut timed_out = 0;
    let mut aborted = 0;
    let mut not_rerun = 0;
    let mut across_windows = 0;
    let mut cases = 0;
    for entry in fs::read_dir(dir.join("diagnostic-cases")).unwrap() {
        let path = entry.unwrap().path();
        // Skip the evidence writer's retained temporary names.
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        cases += 1;
        let report: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for row in report["invocations"].as_array().unwrap() {
            let ordinal = row["ordinal"].as_u64().unwrap() as usize;
            match row["state"].as_str().unwrap() {
                state @ ("timed_out" | "solver_aborted") => {
                    let even = ordinal % 2 == 0;
                    assert_eq!(state == "timed_out", even);
                    timed_out += usize::from(even);
                    aborted += usize::from(!even);
                    let deck = row["numerical_evidence"]["deck_sha256"].as_str().unwrap();
                    assert_eq!(decks[deck], ordinal);
                    assert!(row["numerical_evidence"]["per_call_code_identity"].is_object());
                }
                "not_rerun_failed_deck" => {
                    not_rerun += 1;
                    let evidence = &row["numerical_evidence"];
                    let source = evidence["failed_source_ordinal"].as_u64().unwrap() as usize;
                    assert_eq!(decks[evidence["deck_sha256"].as_str().unwrap()], source);
                    assert!(source < ordinal);
                    // Windows hold eight conditions of nine requests.
                    across_windows += usize::from(source / 72 != ordinal / 72);
                }
                other => panic!("unexpected pilot row state {other}"),
            }
        }
    }
    assert_eq!((cases, timed_out + aborted, not_rerun), (145, 795, 510));
    assert!(timed_out > 0 && aborted > 0);
    assert!(
        across_windows > 0,
        "a later window must not relaunch a failed deck"
    );
}

#[test]
fn uneven_grid_pilot_stops_on_an_unrecorded_failure_and_reports_it() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, pilot) = uneven_grid_pilot_pair();
    let (issue, review, mut resolver) = records(&inputs, &pilot);
    let root = Root::new();
    // As in r2-2: the first window's switching request at ordinal 45 crashes
    // after earlier conditions deferred their duplicate controls.
    let mut driver = PilotTimeoutFake {
        ordinal: 0,
        fatal_ordinal: Some(45),
        cancel: Arc::new(AtomicBool::new(false)),
        launched: Arc::new(std::sync::Mutex::new(Vec::new())),
        numerical: None,
    };
    let result = preparation_diagnostic::publish_scope_at_with(
        &inputs,
        &pilot,
        &root.0,
        preparation_diagnostic::PILOT_LABEL,
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        preparation_diagnostic::PreparationScope::Pilot,
    )
    .unwrap();
    assert!(!result.is_complete() && !result.is_finished_with_failures());
    assert_eq!(
        result.failure_detail(),
        Some("process error: synthetic unrecognized crash")
    );
    let dir = root.0.join(preparation_diagnostic::PILOT_LABEL);
    let terminal: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("pilot-result.json")).unwrap()).unwrap();
    assert_eq!(terminal["outcome"], "PILOT_BLOCKED");
    // Cancelled duplicates at lower ordinals still carry their own detail.
    let first: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("diagnostic-cases/01-1-0.json")).unwrap())
            .unwrap();
    assert!(first["invocations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("not dispatched"))));
}

/// Reports the pilot invocation's exact settings and returns settled synthetic
/// control output through the production trace reader. No simulator runs.
struct PilotFake;
impl NativeCalibrationDriver for PilotFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        budget.admit_launch()?;
        budget.record_child_spawn();
        let stdout = synthetic_settings_stdout(inputs, profile, key, case)?;
        let streams = retain_r2_diagnostic_streams(attempt, key, &stdout, b"", budget)?;
        let direct = validate_retained_r2_diagnostics(
            inputs, profile, key, &stdout, b"", &streams, attempt, budget,
        )?;
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
            inputs,
            profile,
            key.level(),
            direct.clone(),
        )?;
        let rendered = render_checked_deck(inputs, profile, case, key.level() as usize)?;
        let context = RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            inputs,
            profile,
            effective.clone(),
        )?;
        let raw = synthetic_pooled_clock_control_raw(&context, profile)?;
        let trace = parse_retained_r2_trace(&raw, case, profile, &context, key, attempt, budget)?;
        let proof = R2NativeInvocationProof::from_checked_components(
            key.clone(),
            StagedNativeSourceIndex::from_r2_manifest(inputs)?,
            context.deck_sha256().clone(),
            trace.provenance().raw_sha256().clone(),
            trace
                .provenance()
                .parsed_raw_component_sha256()
                .unwrap()
                .clone(),
            direct,
            effective,
            trace
                .provenance()
                .native_maximum_step_observation()
                .unwrap()
                .clone(),
            None,
        )?;
        Ok((proof, trace))
    }
}

#[test]
fn uneven_grid_pilot_call_publishes_its_invocation_proof() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, pilot) = uneven_grid_pilot_pair();
    let (issue, review, mut resolver) = records(&inputs, &pilot);
    let admission =
        NativeAttemptAdmission::try_new_pilot(&inputs, &pilot, issue, &review, &ready()).unwrap();
    let root = Root::new();
    let attempt = evidence::new_attempt(&root.0, "pilot-proof").unwrap();
    let mut driver = PilotFake;
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &pilot,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        fail_worker_spawn_at: None,
    };
    let case = events::cases(&inputs, CaseKind::PilotFinalControl)
        .unwrap()
        .into_iter()
        .find(|c| c.id().event().get() == 1 && c.id().slew_index() == 0 && c.id().load_index() == 0)
        .unwrap();
    let mut budget =
        AttemptBudget::try_new(&inputs.phase_limits().calibration().for_pilot()).unwrap();
    budget.enable_pilot_storage().unwrap();
    coordinator.reference(&case, 0, &mut budget).unwrap();
    assert_eq!(budget.launch_count(), 1);
    let path = root.0.join(
        "pilot-proof/invocations/calibration/event-01-pilot_final_control-slew-0-load-0/level-0.json",
    );
    assert!(path.is_file());
}

#[test]
fn no_existing_route_admits_the_uneven_grid_profile() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (base_inputs, base, _) = uneven_grid_pilot_pair();
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let uneven = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    let (issue, review, _) = records(&inputs, &uneven);
    // The same base profile and review shape are admitted on its own inputs,
    // so each refusal below comes from the uneven-grid guard.
    let (base_issue, base_review, _) = records(&base_inputs, &base);
    assert!(NativeAttemptAdmission::try_new_calibration(
        &base_inputs,
        &base,
        base_issue,
        &base_review,
        &ready()
    )
    .is_ok());
    let routes: [(&str, Result<NativeAttemptAdmission>); 12] = [
        (
            "calibration",
            NativeAttemptAdmission::try_new_calibration(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "reviewed",
            NativeAttemptAdmission::try_new_reviewed(&inputs, &uneven, issue.clone(), &review),
        ),
        (
            "unreviewed",
            NativeAttemptAdmission::try_new(&inputs, &uneven, issue.clone()),
        ),
        (
            "preparation qualification",
            NativeAttemptAdmission::try_new_preparation_qualification(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "source-point qualification",
            NativeAttemptAdmission::try_new_source_point_qualification(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "preparation diagnostic",
            NativeAttemptAdmission::try_new_preparation_diagnostic(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "preparation precision probe",
            NativeAttemptAdmission::try_new_preparation_precision_probe(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "bounded recovery",
            NativeAttemptAdmission::try_new_bounded_recovery(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "five-case probe",
            NativeAttemptAdmission::try_new_five_case_probe(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "full51 precision",
            NativeAttemptAdmission::try_new_full51_precision(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "pilot",
            NativeAttemptAdmission::try_new_pilot(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
        (
            "settling probe",
            NativeAttemptAdmission::try_new_settling_probe(
                &inputs,
                &uneven,
                issue.clone(),
                &review,
                &ready(),
            ),
        ),
    ];
    for (route, admission) in routes {
        assert!(
            admission.is_err(),
            "route {route} admitted the uneven-grid profile"
        );
    }
    let refusal =
        NativeAttemptAdmission::try_new_calibration(&inputs, &uneven, issue, &review, &ready())
            .unwrap_err()
            .to_string();
    assert!(refusal.contains("uneven-grid calibration is admitted only by its own route"));
}

fn uneven_calibration_pair() -> (
    InputManifest,
    InputManifest,
    ReferenceProfile,
    ReferenceProfile,
) {
    let (base_inputs, base, _) = uneven_grid_pilot_pair();
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let uneven = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    (inputs, base_inputs, base, uneven)
}

#[test]
fn uneven_calibration_is_admitted_only_with_its_exact_profile_inputs_and_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, base_inputs, base, uneven) = uneven_calibration_pair();
    let (issue, review, _) = records(&inputs, &uneven);
    let admission = NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &uneven,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(admission.is_uneven_calibration() && admission.records_failures());
    assert!(!admission.is_pilot());
    let (base_issue, base_review, _) = records(&base_inputs, &base);
    let (_, _, pilot) = uneven_grid_pilot_pair();
    let (_, pilot_review, _) = records(&base_inputs, &pilot);
    for refused in [
        NativeAttemptAdmission::try_new_uneven_calibration(
            &base_inputs,
            &base,
            base_issue.clone(),
            &base_review,
            &ready(),
        ),
        NativeAttemptAdmission::try_new_uneven_calibration(
            &base_inputs,
            &pilot,
            base_issue.clone(),
            &pilot_review,
            &ready(),
        ),
        NativeAttemptAdmission::try_new_uneven_calibration(
            &inputs,
            &uneven,
            issue.clone(),
            &base_review,
            &ready(),
        ),
    ] {
        assert!(refused.is_err());
    }
    // The ordinary calibration budget keeps its raw caps; this one keeps the
    // manifest's: 600 s per call, 48 MiB raw, 256 KiB streams and records.
    let limits = inputs.phase_limits().calibration();
    assert_eq!(limits.per_child_wall_timeout().as_secs(), 600);
    assert_eq!(
        limits.total_attempt_wall_timeout().as_secs(),
        10 * 24 * 3600
    );
    assert_eq!(limits.raw_byte_cap(), 48 * 1024 * 1024);
    assert_eq!(limits.per_stream_byte_cap(), 256 * 1024);
    assert_eq!(limits.artifact_byte_cap(), 256 * 1024);
    assert_eq!(limits.attempt_byte_cap(), 512 * 1024 * 1024 * 1024);
}

struct RetireFake {
    prefix: PathBuf,
}
impl NativeCalibrationDriver for RetireFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn output_prefix(&self) -> Option<PathBuf> {
        Some(self.prefix.clone())
    }
    fn invoke(
        &mut self,
        _: &InputManifest,
        _: &ReferenceProfile,
        _: &NativeAttemptAdmission,
        _: &InvocationKey,
        _: &Case,
        _: &mut AttemptBudget,
        _: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        unreachable!("retirement launches nothing")
    }
}

/// One validated uneven condition's nine records and retained sources, with
/// a budget that launched its nine native children.
struct RetireSetup {
    root: Root,
    prefix: PathBuf,
    records: Vec<CalibrationInvocationRecord>,
    sources: HashMap<String, R2ReusableNativeOutput>,
    budget: AttemptBudget,
}

fn retire_setup(inputs: &InputManifest) -> RetireSetup {
    let keys = events::invocation_inventory_for_grid(
        InvocationPhase::Calibration,
        inputs.calibration_grid(),
    )
    .unwrap()
    .keys()[..9]
        .to_vec();
    retire_setup_with_keys(inputs, keys)
}

fn retire_setup_with_keys(inputs: &InputManifest, keys: Vec<InvocationKey>) -> RetireSetup {
    use sha2::Digest;
    let root = Root::new();
    let prefix = root.0.join("runs").join("uneven-test");
    fs::create_dir_all(&prefix).unwrap();
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    budget.enable_raw_deletion().unwrap();
    let mut records = Vec::new();
    let mut sources = HashMap::new();
    for (ordinal, key) in keys.into_iter().enumerate() {
        let mut worker = budget.fork_calibration_call().unwrap();
        worker.admit_launch().unwrap();
        worker.record_child_spawn();
        worker.release_readiness_staging_after_cleanup().unwrap();
        budget.join_calibration_call(worker).unwrap();
        let run_dir = prefix.join(format!("call-{ordinal:04}"));
        fs::create_dir(&run_dir).unwrap();
        let raw = format!("synthetic raw {ordinal}\n").repeat(100);
        fs::write(run_dir.join("trace.raw"), &raw).unwrap();
        let raw_sha256 = Sha256::try_new(
            format!("{:x}", sha2::Sha256::digest(raw.as_bytes())),
            "synthetic raw",
        )
        .unwrap();
        let deck_sha256 = Sha256::try_new(
            format!(
                "{:x}",
                sha2::Sha256::digest(format!("deck {ordinal}").as_bytes())
            ),
            "synthetic deck",
        )
        .unwrap();
        sources.insert(
            deck_sha256.as_str().to_owned(),
            R2ReusableNativeOutput {
                native_process_wall_elapsed_ns: None,
                source_key: key.clone(),
                source_call_ordinal: ordinal,
                run_dir,
                deck_sha256: deck_sha256.clone(),
                raw_sha256: raw_sha256.clone(),
                staged_tree_index: StagedNativeSourceIndex::from_r2_manifest(inputs).unwrap(),
                stdout: Vec::new().into(),
                stderr: Vec::new().into(),
            },
        );
        records.push(CalibrationInvocationRecord {
            key,
            state: CalibrationInvocationState::Returned {
                raw_sha256,
                deck_sha256,
                reused_from_ordinal: None,
            },
        });
    }
    RetireSetup {
        root,
        prefix,
        records,
        sources,
        budget,
    }
}

// Retirement moves raws with macOS's exclusive rename.
#[cfg(target_os = "macos")]
#[test]
fn validated_switching_raws_are_recorded_then_deleted_and_control_raws_stay() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, _, uneven) = uneven_calibration_pair();
    let (issue, review, mut resolver) = records(&inputs, &uneven);
    let admission = NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &uneven,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let RetireSetup {
        root,
        prefix,
        records: rows,
        sources,
        mut budget,
    } = retire_setup(&inputs);
    let attempt = evidence::new_attempt_creating_root(&root.0, "uneven-retire").unwrap();
    let mut driver = RetireFake {
        prefix: prefix.clone(),
    };
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &uneven,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: sources,
        failed_sources: HashMap::new(),
        retired: RetiredRaws {
            anchor: Some(evidence::NativeRawRetirement::open(&prefix).unwrap()),
            ..RetiredRaws::default()
        },
        fail_worker_spawn_at: None,
    };
    let before = budget.reserved_artifact_bytes();
    coordinator
        .retire_switching_raws(0, &rows, &mut budget)
        .unwrap();
    for ordinal in 0..9 {
        let raw = prefix.join(format!("call-{ordinal:04}/trace.raw"));
        assert_eq!(raw.exists(), ordinal >= 3, "call {ordinal}");
    }
    assert_eq!(
        fs::read_dir(prefix.join("retired-raws")).unwrap().count(),
        0
    );
    let removals: Vec<serde_json::Value> = (0..3)
        .map(|ordinal| {
            serde_json::from_slice(
                &fs::read(
                    root.0
                        .join("uneven-retire")
                        .join(format!("raw-removals/call-{ordinal:06}.json")),
                )
                .unwrap(),
            )
            .unwrap()
        })
        .collect();
    for (ordinal, removal) in removals.iter().enumerate() {
        let CalibrationInvocationState::Returned { raw_sha256, .. } = &rows[ordinal].state else {
            unreachable!()
        };
        assert_eq!(removal["ordinal"], ordinal);
        assert_eq!(
            removal["path"],
            format!("uneven-test/call-{ordinal:04}/trace.raw")
        );
        assert_eq!(
            removal["byte_len"],
            format!("synthetic raw {ordinal}\n").len() * 100
        );
        assert_eq!(removal["sha256"], raw_sha256.as_str());
    }
    assert_eq!(coordinator.retired.records, removals);
    assert_eq!(coordinator.retired.decks.len(), 3);
    assert_eq!(coordinator.reuse_sources.len(), 6);
    assert_eq!(budget.deleted_raw_count(), 3);
    let records_bytes: u64 = removals
        .iter()
        .map(|removal| serde_json::to_vec(removal).unwrap().len() as u64)
        .sum();
    assert_eq!(
        budget.reserved_artifact_bytes(),
        before + records_bytes - 3 * 48 * 1024 * 1024
    );
    // Retiring the same condition again finds no retained source.
    assert!(coordinator
        .retire_switching_raws(0, &rows, &mut budget)
        .is_err());
}

#[test]
fn a_changed_raw_or_an_unwritable_removal_record_keeps_the_raw() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, _, uneven) = uneven_calibration_pair();
    let (issue, review, mut resolver) = records(&inputs, &uneven);
    let admission = NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &uneven,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    for fault in 0..4 {
        let RetireSetup {
            root,
            prefix,
            records: rows,
            sources,
            mut budget,
        } = retire_setup(&inputs);
        let attempt = evidence::new_attempt_creating_root(&root.0, "uneven-retire").unwrap();
        let raw = prefix.join("call-0000/trace.raw");
        match fault {
            // The file no longer has its recorded hash.
            0 => fs::write(&raw, b"changed").unwrap(),
            // The removal record cannot be written: the path is taken.
            1 => attempt
                .write_new(Path::new("raw-removals/call-000000.json"), b"{}")
                .unwrap(),
            // The raw is a symlink.
            2 => {
                let target = prefix.join("elsewhere.raw");
                fs::rename(&raw, &target).unwrap();
                std::os::unix::fs::symlink(&target, &raw).unwrap();
            }
            // Its run directory is a symlink to an identical copy.
            _ => {
                let run_dir = prefix.join("call-0000");
                let moved = prefix.join("moved-call");
                fs::rename(&run_dir, &moved).unwrap();
                std::os::unix::fs::symlink(&moved, &run_dir).unwrap();
            }
        }
        let mut driver = RetireFake {
            prefix: prefix.clone(),
        };
        let mut coordinator = NativeCoordinator {
            inputs: &inputs,
            profile: &uneven,
            admission: &admission,
            review: &review,
            resolver: &mut resolver,
            driver: &mut driver,
            attempt: &attempt,
            code_identity_failed: false,
            reuse_sources: sources,
            failed_sources: HashMap::new(),
            retired: RetiredRaws {
                anchor: Some(evidence::NativeRawRetirement::open(&prefix).unwrap()),
                ..RetiredRaws::default()
            },
            fail_worker_spawn_at: None,
        };
        assert!(coordinator
            .retire_switching_raws(0, &rows, &mut budget)
            .is_err());
        assert!(fs::symlink_metadata(&raw).is_ok(), "fault {fault}");
        assert_eq!(budget.deleted_raw_count(), 0);
        assert!(coordinator.retired.decks.is_empty());
        if fault != 1 {
            assert!(!root
                .0
                .join("uneven-retire/raw-removals/call-000000.json")
                .exists());
        }
    }
}

#[test]
fn raw_deletion_accounting_is_enabled_once_and_never_releases_unlaunched_raws() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, _, _) = uneven_calibration_pair();
    let limits = inputs.phase_limits().calibration();
    // Needs calibration storage, before dispatch, once.
    let mut budget = AttemptBudget::try_new(limits).unwrap();
    assert!(budget.enable_raw_deletion().is_err());
    let mut budget = AttemptBudget::try_new(limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    // Nothing is released or reserved before deletion is enabled.
    let mut disabled = AttemptBudget::try_new(limits).unwrap();
    disabled
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    assert!(disabled.reserve_retirement_artifact(10).is_err());
    budget.enable_raw_deletion().unwrap();
    assert!(budget.enable_raw_deletion().is_err());
    let mut budget = AttemptBudget::try_new(limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    budget.enable_raw_deletion().unwrap();
    // No launched child: nothing to release.
    assert!(budget.release_deleted_raw().is_err());
    assert!(budget.is_poisoned());

    let mut budget = AttemptBudget::try_new(limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    budget.enable_raw_deletion().unwrap();
    let mut worker = budget.fork_calibration_call().unwrap();
    worker.admit_launch().unwrap();
    worker.record_child_spawn();
    worker.release_readiness_staging_after_cleanup().unwrap();
    // Not while a call is outstanding, and never above the record cap.
    assert!(AttemptBudget::try_new(limits)
        .unwrap()
        .release_deleted_raw()
        .is_err());
    budget.join_calibration_call(worker).unwrap();
    assert!(budget.reserve_retirement_artifact(256 * 1024 + 1).is_err());
    let mut budget_ok = AttemptBudget::try_new(limits).unwrap();
    budget_ok
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget_ok.enable_pooled_calibration_window(72).unwrap();
    budget_ok.enable_raw_deletion().unwrap();
    let mut worker = budget_ok.fork_calibration_call().unwrap();
    worker.admit_launch().unwrap();
    worker.record_child_spawn();
    worker.release_readiness_staging_after_cleanup().unwrap();
    budget_ok.join_calibration_call(worker).unwrap();
    let retained = budget_ok.reserved_artifact_bytes();
    budget_ok.reserve_retirement_artifact(1000).unwrap();
    budget_ok.release_deleted_raw().unwrap();
    assert_eq!(
        budget_ok.reserved_artifact_bytes(),
        retained + 1000 - 48 * 1024 * 1024
    );
    // One launched child releases one raw at most.
    assert!(budget_ok.release_deleted_raw().is_err());
}

#[test]
fn a_request_for_a_retired_switching_deck_is_a_hard_stop() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, profile) = inputs();
    let cases = shared_final_controls(&inputs);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission =
        NativeAttemptAdmission::try_new_calibration(&inputs, &profile, issue, &review, &ready())
            .unwrap();
    let root = Root::new();
    let attempt = evidence::new_attempt_creating_root(&root.0, "retired-deck").unwrap();
    let runs = root.0.join("runs");
    fs::create_dir(&runs).unwrap();
    let mut driver = PooledFake {
        ordinal: 0,
        runs,
        fault: PooledFault::None,
        cancel: Arc::new(AtomicBool::new(false)),
        launched: Arc::new(std::sync::Mutex::new(Vec::new())),
        reusable: None,
        numerical: None,
    };
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_pooled_calibration_window(72).unwrap();
    let requests: Vec<_> = cases
        .iter()
        .enumerate()
        .map(|(ordinal, case)| CalibrationRequest {
            ordinal,
            case,
            level: 0,
        })
        .collect();
    let deck = render_checked_deck(&inputs, &profile, &cases[1], 0)
        .unwrap()
        .into_invocation()
        .deck_sha256()
        .as_str()
        .to_owned();
    let mut retired = RetiredRaws::default();
    retired.decks.insert(deck);
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired,
        fail_worker_spawn_at: None,
    };
    let responses = coordinator.pooled_references(&requests, &mut budget);
    drop(coordinator);
    assert!(responses.iter().all(|response| response.result.is_err()));
    assert!(responses.iter().any(|response| response
        .result
        .as_ref()
        .err()
        .is_some_and(|error| error.to_string().contains("deleted switching raw"))));
    assert!(driver.launched.lock().unwrap().is_empty());
}

/// Every launched child times out or aborts and is recorded (or, without
/// `recorded`, fails with an unrecorded hard stop).
struct UnevenTimeoutFake {
    ordinal: usize,
    prefix: PathBuf,
    cancel: Arc<AtomicBool>,
    launched: Arc<std::sync::Mutex<Vec<(usize, String)>>>,
    numerical: Option<serde_json::Value>,
    recorded: bool,
}
impl NativeCalibrationDriver for UnevenTimeoutFake {
    fn reserve_output_prefix(&mut self, _: &str) -> Result<()> {
        fs::create_dir(&self.prefix).unwrap();
        Ok(())
    }
    fn output_prefix(&self) -> Option<PathBuf> {
        Some(self.prefix.clone())
    }
    fn cancellation_flag(&self) -> Option<Arc<AtomicBool>> {
        Some(self.cancel.clone())
    }
    fn take_numerical_failure(&mut self) -> Option<serde_json::Value> {
        self.numerical.take()
    }
    fn fork_call(&mut self, ordinal: usize) -> Result<Box<dyn NativeCalibrationDriver + Send>> {
        Ok(Box::new(Self {
            ordinal,
            prefix: self.prefix.clone(),
            cancel: self.cancel.clone(),
            launched: self.launched.clone(),
            numerical: None,
            recorded: self.recorded,
        }))
    }
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        admission: &NativeAttemptAdmission,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        _: &evidence::Attempt,
    ) -> Result<(R2NativeInvocationProof, Trace)> {
        assert!(admission.is_uneven_calibration());
        budget.admit_launch()?;
        budget.record_child_spawn();
        let deck = render_checked_deck(inputs, profile, case, key.level() as usize)?
            .into_invocation()
            .deck_sha256()
            .as_str()
            .to_owned();
        self.launched
            .lock()
            .unwrap()
            .push((self.ordinal, deck.clone()));
        budget.reserve_native_diagnostic_streams(0, 0)?;
        budget.reserve_artifact(20)?;
        budget.release_readiness_staging_after_cleanup()?;
        let kind = if self.ordinal % 2 == 0 {
            "child_timeout"
        } else {
            "solver_abort"
        };
        if self.recorded {
            self.numerical = Some(serde_json::json!({"kind": kind, "deck_sha256": deck}));
        }
        Err(Error::Process(
            "R2 checked native child failed and was recorded".into(),
        ))
    }
}

#[test]
#[ignore = "runs the uneven-grid pooled route until mass failure stops it (about 6 minutes in release)"]
fn uneven_calibration_mass_failure_stops_at_the_storage_cap_without_relaunching() {
    // Each failed native call keeps its worst-case raw reservation, so a run
    // in which every call fails stops at the 512 GiB cap, blocked. A real run
    // reserves about 216 GiB with no failures and stops after about 2,100
    // invalid conditions (uneven_reservations_leave_room_for_about_2100_invalid_conditions).
    let (inputs, _, _, uneven) = uneven_calibration_pair();
    let (issue, review, mut resolver) = records(&inputs, &uneven);
    let root = Root::new();
    let launched = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut driver = UnevenTimeoutFake {
        ordinal: 0,
        prefix: root.0.join("uneven-all-failed-native"),
        cancel: Arc::new(AtomicBool::new(false)),
        launched: launched.clone(),
        numerical: None,
        recorded: true,
    };
    let result = publish_mode_at_with(
        &inputs,
        &uneven,
        &root.0,
        "uneven-all-failed",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver,
        CalibrationMode::Uneven,
    )
    .unwrap();
    assert!(!result.is_candidate() && !result.is_finished_with_failures());
    assert_eq!(
        result.failure_detail(),
        Some("process error: native attempt artifacts exceed their aggregate byte cap")
    );
    let launched = launched.lock().unwrap().clone();
    let decks: HashSet<_> = launched.iter().map(|(_, deck)| deck.clone()).collect();
    assert_eq!(
        decks.len(),
        launched.len(),
        "each distinct deck launched once"
    );
    let limit = 512 * 1024 * 1024 * 1024_u64;
    assert!((launched.len() as u64) * 48 * 1024 * 1024 > limit * 9 / 10);
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(root.0.join("uneven-all-failed/summary.json")).unwrap())
            .unwrap();
    assert_eq!(summary["outcome"], "blocked");
    assert_eq!(summary["native_evidence"]["deleted_raw_count"], 0);
    let manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(
            root.0
                .join("uneven-all-failed-native/raw-removal-manifest.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["removed_count"], 0);
}

// Retirement moves raws with macOS's exclusive rename.
#[cfg(target_os = "macos")]
#[test]
fn a_saved_row_that_does_not_read_back_keeps_every_raw() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, _, uneven) = uneven_calibration_pair();
    let (issue, review, mut resolver) = records(&inputs, &uneven);
    let admission = NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &uneven,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let case = events::cases(&inputs, CaseKind::Calibration).unwrap()[0].clone();
    let (row, expected) = crate::cell_current::model::test_saved_row(&inputs, &uneven, &case);
    for corrupt in [false, true] {
        let RetireSetup {
            root,
            prefix,
            records: rows,
            sources,
            mut budget,
        } = retire_setup(&inputs);
        let attempt = evidence::new_attempt_creating_root(&root.0, "uneven-row").unwrap();
        if corrupt {
            attempt.corrupt_next_artifact_after_link();
        }
        let mut driver = RetireFake {
            prefix: prefix.clone(),
        };
        let mut coordinator = NativeCoordinator {
            inputs: &inputs,
            profile: &uneven,
            admission: &admission,
            review: &review,
            resolver: &mut resolver,
            driver: &mut driver,
            attempt: &attempt,
            code_identity_failed: false,
            reuse_sources: sources,
            failed_sources: HashMap::new(),
            retired: RetiredRaws {
                anchor: Some(evidence::NativeRawRetirement::open(&prefix).unwrap()),
                ..RetiredRaws::default()
            },
            fail_worker_spawn_at: None,
        };
        let result = coordinator.retire_condition(0, &row, &expected, &rows, &mut budget);
        assert_eq!(result.is_ok(), !corrupt);
        for ordinal in 0..3 {
            assert_eq!(
                prefix.join(format!("call-{ordinal:04}/trace.raw")).exists(),
                corrupt,
                "corrupt {corrupt} call {ordinal}"
            );
        }
        if !corrupt {
            assert_eq!(
                fs::read(root.0.join("uneven-row/rows/condition-00000.bin")).unwrap(),
                row
            );
        }
        // A row that does not encode the validated one is refused before writing.
        let other_case = events::cases(&inputs, CaseKind::Calibration).unwrap()[1].clone();
        let (_, other) = crate::cell_current::model::test_saved_row(&inputs, &uneven, &other_case);
        assert!(coordinator
            .retire_condition(1, &row, &other, &rows, &mut budget)
            .is_err());
    }
}

// A precision-check rung saves its row and keeps every raw output.
#[cfg(target_os = "macos")]
#[test]
fn a_precision_check_rung_saves_the_row_and_keeps_every_raw() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, uneven, policy) =
        uneven_rerun_policy(crate::cell_current::uneven_rerun::PRECISION_CHECK_POLICY_BYTES);
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    assert!(profile.uneven_rerun().unwrap().rung.retain_raws);
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission =
        NativeAttemptAdmission::try_new_uneven_rerun(&inputs, &profile, issue, &review, &ready())
            .unwrap();
    let case = events::cases(&inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .find(|case| {
            let id = case.id();
            (id.event().get(), id.slew_index(), id.load_index()) == (0, 3, 4)
        })
        .unwrap();
    let (row, expected) = crate::cell_current::model::test_saved_row(&inputs, &profile, &case);
    let RetireSetup {
        root,
        prefix,
        records: rows,
        sources,
        mut budget,
    } = retire_setup(&inputs);
    let attempt = evidence::new_attempt_creating_root(&root.0, "precision-row").unwrap();
    let mut driver = RetireFake {
        prefix: prefix.clone(),
    };
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: sources,
        failed_sources: HashMap::new(),
        retired: RetiredRaws {
            anchor: Some(evidence::NativeRawRetirement::open(&prefix).unwrap()),
            ..RetiredRaws::default()
        },
        fail_worker_spawn_at: None,
    };
    coordinator
        .retire_condition(0, &row, &expected, &rows, &mut budget)
        .unwrap();
    for ordinal in 0..3 {
        assert!(prefix.join(format!("call-{ordinal:04}/trace.raw")).exists());
    }
    assert!(coordinator.retired.records.is_empty());
    assert_eq!(
        fs::read(root.0.join("precision-row/rows/condition-00000.bin")).unwrap(),
        row
    );
}

// An interior-probe rung is admitted like a rerun and retires its pilot-kind
// switching raws after saving the row. No other admission takes its profile.
#[cfg(target_os = "macos")]
#[test]
fn an_interior_probe_rung_saves_the_row_then_removes_its_switching_raws() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, uneven, policy) =
        uneven_rerun_policy(crate::cell_current::uneven_rerun::INTERIOR_PROBE_POLICY_BYTES);
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission = NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(admission.is_uneven_calibration());
    assert!(NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &profile,
        issue,
        &review,
        &ready(),
    )
    .is_err());
    let case = events::interior_probe_cases(&inputs, CaseKind::Pilot)
        .unwrap()
        .swap_remove(0);
    let (row, expected) = crate::cell_current::model::test_saved_row(&inputs, &profile, &case);
    let keys = events::interior_probe_invocation_keys(&inputs).unwrap()[..9].to_vec();
    let RetireSetup {
        root,
        prefix,
        records: rows,
        sources,
        mut budget,
    } = retire_setup_with_keys(&inputs, keys);
    let attempt = evidence::new_attempt_creating_root(&root.0, "probe-row").unwrap();
    let mut driver = RetireFake {
        prefix: prefix.clone(),
    };
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: sources,
        failed_sources: HashMap::new(),
        retired: RetiredRaws {
            anchor: Some(evidence::NativeRawRetirement::open(&prefix).unwrap()),
            ..RetiredRaws::default()
        },
        fail_worker_spawn_at: None,
    };
    coordinator
        .retire_condition(0, &row, &expected, &rows, &mut budget)
        .unwrap();
    for ordinal in 0..3 {
        assert!(!prefix.join(format!("call-{ordinal:04}/trace.raw")).exists());
    }
    for ordinal in 3..9 {
        assert!(prefix.join(format!("call-{ordinal:04}/trace.raw")).exists());
    }
    assert_eq!(coordinator.retired.records.len(), 3);
    assert_eq!(
        fs::read(root.0.join("probe-row/rows/condition-00000.bin")).unwrap(),
        row
    );
}

// The refined probe's rung is admitted like a rerun on the refined inputs
// and retires its pilot-kind switching raws after saving the row.
#[cfg(target_os = "macos")]
#[test]
fn a_refined_probe_rung_saves_the_row_then_removes_its_switching_raws() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::uneven_rerun::{parse, REFINED_PROBE_POLICY_BYTES};
    let (inputs, _, _, refined) = refined_calibration_pair();
    let policy = parse(REFINED_PROBE_POLICY_BYTES, &inputs, &refined).unwrap();
    let profile = policy
        .rung_profile(&refined, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let (issue, review, mut resolver) = records(&inputs, &profile);
    let admission = NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &profile,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(admission.is_uneven_calibration() && admission.records_failures());
    assert!(NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &profile,
        issue,
        &review,
        &ready(),
    )
    .is_err());
    let case = events::refined_probe_cases(&inputs, CaseKind::Pilot)
        .unwrap()
        .swap_remove(0);
    let (row, expected) = crate::cell_current::model::test_saved_row(&inputs, &profile, &case);
    let keys = events::off_grid_invocation_keys(&inputs).unwrap()[..9].to_vec();
    let RetireSetup {
        root,
        prefix,
        records: rows,
        sources,
        mut budget,
    } = retire_setup_with_keys(&inputs, keys);
    let attempt = evidence::new_attempt_creating_root(&root.0, "refined-probe-row").unwrap();
    let mut driver = RetireFake {
        prefix: prefix.clone(),
    };
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &profile,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: sources,
        failed_sources: HashMap::new(),
        retired: RetiredRaws {
            anchor: Some(evidence::NativeRawRetirement::open(&prefix).unwrap()),
            ..RetiredRaws::default()
        },
        fail_worker_spawn_at: None,
    };
    coordinator
        .retire_condition(0, &row, &expected, &rows, &mut budget)
        .unwrap();
    for ordinal in 0..3 {
        assert!(!prefix.join(format!("call-{ordinal:04}/trace.raw")).exists());
    }
    for ordinal in 3..9 {
        assert!(prefix.join(format!("call-{ordinal:04}/trace.raw")).exists());
    }
    assert_eq!(coordinator.retired.records.len(), 3);
    assert_eq!(
        fs::read(root.0.join("refined-probe-row/rows/condition-00000.bin")).unwrap(),
        row
    );
}

fn raw_hash(bytes: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(bytes))
}

// Retirement moves raws with macOS's exclusive rename.
#[cfg(target_os = "macos")]
#[test]
fn anchored_retirement_never_removes_a_file_swapped_in_after_inspection() {
    let root = Root::new();
    let prefix = root.0.join("runs").join("label");
    let call = prefix.join("call-0000");
    fs::create_dir_all(&call).unwrap();
    let raw = call.join("trace.raw");
    let original = b"checked raw bytes".to_vec();
    let replacement = b"unrelated file".to_vec();

    // The leaf is replaced after inspection: the replacement is moved aside
    // and kept, never removed.
    fs::write(&raw, &original).unwrap();
    let anchor = evidence::NativeRawRetirement::open(&prefix).unwrap();
    let checked = anchor
        .inspect("call-0000", &raw_hash(&original), 1024)
        .unwrap();
    assert_eq!(checked.byte_len(), original.len() as u64);
    fs::remove_file(&raw).unwrap();
    fs::write(&raw, &replacement).unwrap();
    assert!(anchor
        .retire("call-0000", &checked, "call-000000.raw")
        .is_err());
    assert_eq!(
        fs::read(prefix.join("retired-raws/call-000000.raw")).unwrap(),
        replacement
    );

    // The call directory is replaced by a link after inspection: nothing moves.
    let root = Root::new();
    let prefix = root.0.join("runs").join("label");
    let call = prefix.join("call-0000");
    fs::create_dir_all(&call).unwrap();
    fs::write(call.join("trace.raw"), &original).unwrap();
    let decoy = root.0.join("decoy");
    fs::create_dir(&decoy).unwrap();
    fs::write(decoy.join("trace.raw"), &original).unwrap();
    let anchor = evidence::NativeRawRetirement::open(&prefix).unwrap();
    let checked = anchor
        .inspect("call-0000", &raw_hash(&original), 1024)
        .unwrap();
    fs::rename(&call, prefix.join("moved-call")).unwrap();
    std::os::unix::fs::symlink(&decoy, &call).unwrap();
    assert!(anchor
        .retire("call-0000", &checked, "call-000000.raw")
        .is_err());
    assert_eq!(fs::read(decoy.join("trace.raw")).unwrap(), original);
    assert_eq!(
        fs::read(prefix.join("moved-call/trace.raw")).unwrap(),
        original
    );

    // An ancestor of the prefix is replaced after anchoring: the anchor still
    // reaches the original directory, and the decoy at the old path stays.
    let root = Root::new();
    let runs = root.0.join("runs");
    let prefix = runs.join("label");
    fs::create_dir_all(prefix.join("call-0000")).unwrap();
    fs::write(prefix.join("call-0000/trace.raw"), &original).unwrap();
    let anchor = evidence::NativeRawRetirement::open(&prefix).unwrap();
    fs::rename(&runs, root.0.join("runs-moved")).unwrap();
    let decoy_prefix = root.0.join("decoy-runs/label/call-0000");
    fs::create_dir_all(&decoy_prefix).unwrap();
    fs::write(decoy_prefix.join("trace.raw"), &original).unwrap();
    std::os::unix::fs::symlink(root.0.join("decoy-runs"), &runs).unwrap();
    let checked = anchor
        .inspect("call-0000", &raw_hash(&original), 1024)
        .unwrap();
    anchor
        .retire("call-0000", &checked, "call-000000.raw")
        .unwrap();
    assert!(!root.0.join("runs-moved/label/call-0000/trace.raw").exists());
    assert_eq!(fs::read(decoy_prefix.join("trace.raw")).unwrap(), original);

    // A retired name is never replaced, and only plain call-* names resolve.
    let root = Root::new();
    let prefix = root.0.join("runs").join("label");
    fs::create_dir_all(prefix.join("call-0000")).unwrap();
    fs::write(prefix.join("call-0000/trace.raw"), &original).unwrap();
    let anchor = evidence::NativeRawRetirement::open(&prefix).unwrap();
    fs::write(prefix.join("retired-raws/call-000000.raw"), b"earlier").unwrap();
    let checked = anchor
        .inspect("call-0000", &raw_hash(&original), 1024)
        .unwrap();
    assert!(anchor
        .retire("call-0000", &checked, "call-000000.raw")
        .is_err());
    assert_eq!(
        fs::read(prefix.join("call-0000/trace.raw")).unwrap(),
        original
    );
    assert!(anchor
        .inspect("../label/call-0000", &raw_hash(&original), 1024)
        .is_err());
    assert!(anchor.inspect("other", &raw_hash(&original), 1024).is_err());
    assert!(anchor
        .inspect("call-0000", &raw_hash(b"other"), 1024)
        .is_err());
    assert!(anchor
        .inspect("call-0000", &raw_hash(&original), 4)
        .is_err());
    // A second anchor cannot reuse the exclusive retirement directory.
    assert!(evidence::NativeRawRetirement::open(&prefix).is_err());

    // The removal list is created once and reads back exactly.
    anchor.publish_manifest(b"{\"removed\":[]}").unwrap();
    assert_eq!(
        fs::read(prefix.join("raw-removal-manifest.json")).unwrap(),
        b"{\"removed\":[]}"
    );
    assert!(anchor.publish_manifest(b"{}").is_err());
}

#[test]
fn the_removal_list_credit_is_prepaid_and_usable_after_a_hard_stop() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, _, _) = uneven_calibration_pair();
    let limits = inputs.phase_limits().calibration();
    let mut budget = AttemptBudget::try_new(limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    let before = budget.reserved_artifact_bytes();
    budget.enable_raw_deletion().unwrap();
    assert_eq!(budget.reserved_artifact_bytes(), before + 32 * 1024 * 1024);
    budget.poison_after_terminal_failure();
    assert!(budget
        .claim_removal_manifest_credit(32 * 1024 * 1024 + 1)
        .is_err());
    let mut budget = AttemptBudget::try_new(limits).unwrap();
    budget
        .enable_calibration_storage(inputs.calibration_grid())
        .unwrap();
    budget.enable_raw_deletion().unwrap();
    budget.poison_after_terminal_failure();
    budget
        .claim_removal_manifest_credit(10 * 1024 * 1024)
        .unwrap();
    // Once only.
    assert!(budget.claim_removal_manifest_credit(1).is_err());
}

/// Replay the uneven run's reservations through the real budget, condition by
/// condition: the 1,194 shared control decks launch once, the other 67,314
/// control requests reuse them, and each validated condition retires its
/// three switching raws. `invalid` conditions keep theirs. Counts come from
/// the rendered deck matrix (uneven_grid_deck_matrix).
fn replay_uneven_reservations(invalid: &dyn Fn(usize) -> bool) -> Result<AttemptBudget> {
    let (inputs, _, _, _) = uneven_calibration_pair();
    replay_reservations(&inputs, 1_194, 11_418, invalid)
}

/// The same replay for `conditions` run conditions sharing `controls`
/// control decks on `inputs`' grid.
fn replay_reservations(
    inputs: &InputManifest,
    controls: usize,
    conditions: usize,
    invalid: &dyn Fn(usize) -> bool,
) -> Result<AttemptBudget> {
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    budget.enable_calibration_storage(inputs.calibration_grid())?;
    budget.enable_pooled_calibration_window(72)?;
    budget.enable_raw_deletion()?;
    let native = |budget: &mut AttemptBudget| -> Result<()> {
        let mut worker = budget.fork_calibration_call()?;
        worker.admit_launch()?;
        worker.record_child_spawn();
        worker.release_readiness_staging_after_cleanup()?;
        budget.join_calibration_call(worker)
    };
    for _ in 0..controls {
        native(&mut budget)?;
    }
    let mut reuses = 6 * conditions - controls;
    for condition in 0..conditions {
        for _ in 0..3 {
            native(&mut budget)?;
        }
        for _ in 0..6.min(reuses) {
            let worker = budget.fork_calibration_reuse()?;
            budget.join_calibration_call(worker)?;
            reuses -= 1;
        }
        if !invalid(condition) {
            budget.reserve_retirement_artifact(180_000)?;
            for _ in 0..3 {
                budget.reserve_retirement_artifact(300)?;
                budget.release_deleted_raw()?;
            }
        }
    }
    assert_eq!(reuses, 0);
    Ok(budget)
}

#[test]
fn uneven_reservations_leave_room_for_about_2100_invalid_conditions() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    const GIB: u64 = 1024 * 1024 * 1024;
    let clean = replay_uneven_reservations(&|_| false).unwrap();
    let reserved = clean.reserved_artifact_bytes();
    println!("no-failure reservations: {reserved} bytes");
    assert!(
        (200 * GIB..230 * GIB).contains(&reserved),
        "{} GiB",
        reserved / GIB
    );
    // Scattered single failures: each invalid condition keeps all three of
    // its switching raws (144 MiB of reservations).
    let spread = |count: usize| move |condition: usize| condition % 5 == 0 && condition / 5 < count;
    assert!(replay_uneven_reservations(&spread(2_000)).is_ok());
    assert!(replay_uneven_reservations(&spread(2_250)).is_err());
    // A failed shared control deck invalidates every condition using it, at
    // most 77 conditions, about 11 GiB.
    assert!(replay_uneven_reservations(&|condition| condition < 77 * 25).is_ok());
}

// The refined grid's new-node run: 2,292 control decks and 20,454 conditions
// (refined_new_node_deck_counts). Its larger caps leave less room: the run
// stops, blocked, after about 750 scattered invalid conditions (3.7%).
#[test]
fn refined_reservations_leave_room_for_about_750_invalid_conditions() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    const GIB: u64 = 1024 * 1024 * 1024;
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let replay =
        |invalid: &dyn Fn(usize) -> bool| replay_reservations(&inputs, 2_292, 20_454, invalid);
    let reserved = replay(&|_| false).unwrap().reserved_artifact_bytes();
    println!("no-failure reservations: {reserved} bytes");
    assert!(
        (400 * GIB..415 * GIB).contains(&reserved),
        "{} GiB",
        reserved / GIB
    );
    let spread = |count: usize| move |condition: usize| condition % 5 == 0 && condition / 5 < count;
    assert!(replay(&spread(700)).is_ok());
    assert!(replay(&spread(800)).is_err());
}

// The refined probe (docs/development/uneven-grid-refined-probe.md): 2,175
// control decks and 1,690 conditions. Its reservations stay far inside the
// 512 GiB budget, even if every condition were invalid.
#[test]
fn refined_probe_reservations_stay_inside_the_budget() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    const GIB: u64 = 1024 * 1024 * 1024;
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let replay =
        |invalid: &dyn Fn(usize) -> bool| replay_reservations(&inputs, 2_175, 1_690, invalid);
    let clean = replay(&|_| false).unwrap().reserved_artifact_bytes();
    let all_invalid = replay(&|_| true).unwrap().reserved_artifact_bytes();
    println!("no-failure reservations: {clean} bytes; all invalid: {all_invalid} bytes");
    assert!(
        (160 * GIB..170 * GIB).contains(&clean),
        "{} GiB",
        clean / GIB
    );
    assert!(all_invalid < 405 * GIB, "{} GiB", all_invalid / GIB);
}

// Retirement moves raws with macOS's exclusive rename.
#[cfg(target_os = "macos")]
#[test]
fn a_removal_whose_directory_sync_fails_is_still_listed_and_stops_the_run() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let (inputs, _, _, uneven) = uneven_calibration_pair();
    let (issue, review, mut resolver) = records(&inputs, &uneven);
    let admission = NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &uneven,
        issue,
        &review,
        &ready(),
    )
    .unwrap();
    let RetireSetup {
        root,
        prefix,
        records: rows,
        sources,
        mut budget,
    } = retire_setup(&inputs);
    let attempt = evidence::new_attempt_creating_root(&root.0, "uneven-sync").unwrap();
    let anchor = evidence::NativeRawRetirement::open(&prefix).unwrap();
    anchor.fail_next_sync_after_unlink();
    let mut driver = RetireFake {
        prefix: prefix.clone(),
    };
    let mut coordinator = NativeCoordinator {
        inputs: &inputs,
        profile: &uneven,
        admission: &admission,
        review: &review,
        resolver: &mut resolver,
        driver: &mut driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: sources,
        failed_sources: HashMap::new(),
        retired: RetiredRaws {
            anchor: Some(anchor),
            ..RetiredRaws::default()
        },
        fail_worker_spawn_at: None,
    };
    let error = coordinator
        .retire_switching_raws(0, &rows, &mut budget)
        .unwrap_err();
    assert!(error.to_string().contains("directory sync failure"));
    // The first raw is gone and listed; nothing after it was touched.
    assert!(!prefix.join("call-0000/trace.raw").exists());
    assert!(prefix.join("call-0001/trace.raw").exists());
    assert_eq!(coordinator.retired.records.len(), 1);
    assert_eq!(coordinator.retired.records[0]["ordinal"], 0);
    assert_eq!(coordinator.retired.records[0]["removal_sync_failed"], true);
    // Its reservation is kept, conservatively.
    assert_eq!(budget.deleted_raw_count(), 0);
}

fn uneven_rerun_fixture() -> (
    InputManifest,
    ReferenceProfile,
    crate::cell_current::uneven_rerun::RerunPolicy,
) {
    uneven_rerun_policy(crate::cell_current::uneven_rerun::POLICY_BYTES)
}

fn uneven_rerun_policy(
    bytes: &[u8],
) -> (
    InputManifest,
    ReferenceProfile,
    crate::cell_current::uneven_rerun::RerunPolicy,
) {
    let (inputs, _, _, uneven) = uneven_calibration_pair();
    let policy = crate::cell_current::uneven_rerun::parse(bytes, &inputs, &uneven).unwrap();
    (inputs, uneven, policy)
}

#[test]
fn uneven_rerun_is_admitted_only_with_its_exact_profile_and_review() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::uneven_rerun::RUNGS;
    let (inputs, uneven, policy) = uneven_rerun_fixture();
    let all = policy.conditions().to_vec();
    let first = policy.rung_profile(&uneven, RUNGS[0], all.clone()).unwrap();
    let (issue, review, _) = records(&inputs, &first);
    // One review binds every rung: they share the policy identity.
    for rung in RUNGS {
        let profile = policy
            .rung_profile(&uneven, rung, all[..5].to_vec())
            .unwrap();
        let admission = NativeAttemptAdmission::try_new_uneven_rerun(
            &inputs,
            &profile,
            issue.clone(),
            &review,
            &ready(),
        )
        .unwrap();
        assert!(admission.is_uneven_calibration() && admission.records_failures());
        assert!(!admission.is_pilot());
    }
    let (uneven_issue, uneven_review, _) = records(&inputs, &uneven);
    // The rerun admission refuses the calibration profile and a review of
    // another identity; no other admission accepts a rerun profile.
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &uneven,
        uneven_issue,
        &uneven_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &first,
        issue.clone(),
        &uneven_review,
        &ready()
    )
    .is_err());
    assert!(NativeAttemptAdmission::try_new_uneven_calibration(
        &inputs,
        &first,
        issue.clone(),
        &review,
        &ready()
    )
    .is_err());
    let refusal =
        NativeAttemptAdmission::try_new_calibration(&inputs, &first, issue, &review, &ready())
            .unwrap_err()
            .to_string();
    assert!(refusal.contains("uneven-grid calibration is admitted only by its own route"));
    // The corner-step policy is admitted under its own identity and review;
    // the ladder's review does not bind it.
    let (_, _, corner) =
        uneven_rerun_policy(crate::cell_current::uneven_rerun::CORNER_STEP_POLICY_BYTES);
    let profile = corner
        .rung_profile(&uneven, corner.rungs()[0], corner.conditions().to_vec())
        .unwrap();
    assert!(profile.corner_step_ends() && !first.corner_step_ends());
    let (corner_issue, corner_review, _) = records(&inputs, &profile);
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &profile,
        corner_issue.clone(),
        &corner_review,
        &ready()
    )
    .is_ok());
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &profile,
        corner_issue,
        &review,
        &ready()
    )
    .is_err());
}

#[test]
fn the_refined_new_node_rung_is_admitted_only_on_the_refined_inputs() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::uneven_rerun::{parse, REFINED_NODE_POLICY_BYTES};
    let (uneven_inputs, base_inputs, base, uneven) = uneven_calibration_pair();
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let refined = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::REFINED_POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    let policy = parse(REFINED_NODE_POLICY_BYTES, &inputs, &refined).unwrap();
    let rung = policy
        .rung_profile(&refined, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let (issue, review, _) = records(&inputs, &rung);
    let admission = NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &rung,
        issue.clone(),
        &review,
        &ready(),
    )
    .unwrap();
    assert!(admission.is_uneven_calibration() && admission.records_failures());
    assert!(!admission.is_pilot());
    // Only the rung, only on its inputs and only through the rerun admission.
    let (other_issue, other_review, _) = records(&uneven_inputs, &rung);
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &uneven_inputs,
        &rung,
        other_issue,
        &other_review,
        &ready()
    )
    .is_err());
    let (refined_issue, refined_review, _) = records(&inputs, &refined);
    for profile in [&refined, &rung] {
        let (issue, review) = if profile == &refined {
            (refined_issue.clone(), &refined_review)
        } else {
            (issue.clone(), &review)
        };
        assert!(NativeAttemptAdmission::try_new_uneven_calibration(
            &inputs,
            profile,
            issue.clone(),
            review,
            &ready()
        )
        .is_err());
        let refusal =
            NativeAttemptAdmission::try_new_calibration(&inputs, profile, issue, review, &ready())
                .unwrap_err()
                .to_string();
        assert!(
            refusal.contains("admitted only by its own route"),
            "{refusal}"
        );
    }
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &refined,
        refined_issue,
        &refined_review,
        &ready()
    )
    .is_err());
    // An uneven-grid rung is not admitted on the refined inputs.
    let (_, _, ladder) = uneven_rerun_fixture();
    let first = ladder
        .rung_profile(&uneven, ladder.rungs()[0], ladder.conditions().to_vec())
        .unwrap();
    let (ladder_issue, ladder_review, _) = records(&inputs, &first);
    assert!(NativeAttemptAdmission::try_new_uneven_rerun(
        &inputs,
        &first,
        ladder_issue,
        &ladder_review,
        &ready()
    )
    .is_err());
    // The refined ladder's rungs are admitted on the refined inputs only.
    let refined_ladder = parse(
        crate::cell_current::uneven_rerun::REFINED_LADDER_POLICY_BYTES,
        &inputs,
        &refined,
    )
    .unwrap();
    for &step in refined_ladder.rungs() {
        let profile = refined_ladder
            .rung_profile(&refined, step, refined_ladder.conditions().to_vec())
            .unwrap();
        let (issue, review, _) = records(&inputs, &profile);
        let admission = NativeAttemptAdmission::try_new_uneven_rerun(
            &inputs,
            &profile,
            issue,
            &review,
            &ready(),
        )
        .unwrap();
        assert!(admission.is_uneven_calibration() && admission.records_failures());
        let (issue, review, _) = records(&uneven_inputs, &profile);
        assert!(NativeAttemptAdmission::try_new_uneven_rerun(
            &uneven_inputs,
            &profile,
            issue,
            &review,
            &ready()
        )
        .is_err());
    }
}

type Launches = Vec<Vec<(usize, String)>>;

fn rerun_with_fake(root: &Root, recorded: bool) -> (Result<RerunPublication>, Launches) {
    rerun_policy_with_fake(
        root,
        recorded,
        crate::cell_current::uneven_rerun::POLICY_BYTES,
    )
}

fn rerun_policy_with_fake(
    root: &Root,
    recorded: bool,
    bytes: &[u8],
) -> (Result<RerunPublication>, Launches) {
    let (inputs, uneven, policy) = uneven_rerun_policy(bytes);
    rerun_parsed_with_fake(root, recorded, &inputs, &uneven, &policy)
}

/// A parsed rerun policy on its inputs, every rung driven by the fake.
fn rerun_parsed_with_fake(
    root: &Root,
    recorded: bool,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
    policy: &crate::cell_current::uneven_rerun::RerunPolicy,
) -> (Result<RerunPublication>, Launches) {
    let first = policy
        .rung_profile(uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let (issue, review, mut resolver) = records(inputs, &first);
    let launches: Vec<Arc<std::sync::Mutex<Vec<(usize, String)>>>> = (0..policy.rungs().len())
        .map(|_| Arc::new(std::sync::Mutex::new(Vec::new())))
        .collect();
    let mut next = 0;
    let mut driver_for_rung = || -> Box<dyn NativeCalibrationDriver> {
        let launched = launches[next].clone();
        let prefix = root.0.join(format!("rerun-native-{next}"));
        next += 1;
        Box::new(UnevenTimeoutFake {
            ordinal: 0,
            prefix,
            cancel: Arc::new(AtomicBool::new(false)),
            launched,
            numerical: None,
            recorded,
        })
    };
    let result = rerun_at_with(
        inputs,
        uneven,
        policy,
        &root.0,
        "uneven-rerun",
        &ready(),
        issue,
        review,
        &mut resolver,
        &mut driver_for_rung,
    );
    let launched = launches
        .iter()
        .map(|launched| launched.lock().unwrap().clone())
        .collect();
    (result, launched)
}

#[test]
fn rerun_rungs_run_in_order_over_the_conditions_no_earlier_rung_validated() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = Root::new();
    let (result, launched) = rerun_with_fake(&root, true);
    let result = result.unwrap();
    // Every call fails and is recorded, so each rung finishes with every
    // listed condition still invalid and the next rung runs all of them.
    assert!(result.is_finished_with_failures() && !result.is_complete());
    assert_eq!(result.remaining_conditions().len(), 28);
    let labels: Vec<_> = result
        .rungs()
        .iter()
        .map(|rung| rung.attempt_label())
        .collect();
    assert_eq!(
        labels,
        ["uneven-rerun-a", "uneven-rerun-b", "uneven-rerun-c"]
    );
    let mut previous = serde_json::Value::Null;
    for (rung, publication) in ["a", "b", "c"].into_iter().zip(result.rungs()) {
        assert!(publication.is_finished_with_failures() && !publication.is_rerun_complete());
        let summary: serde_json::Value = serde_json::from_slice(
            &fs::read(
                root.0
                    .join(publication.attempt_label())
                    .join("summary.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(summary["outcome"], "finished_with_failures");
        assert_eq!(summary["cases"].as_array().unwrap().len(), 28);
        assert_eq!(summary["invocations"].as_array().unwrap().len(), 252);
        let record = &summary["native_evidence"]["failed_point_rerun"];
        assert_eq!(record["rung"], rung);
        assert_eq!(record["conditions"].as_array().unwrap().len(), 28);
        assert_eq!(
            record["source_summary_sha256"],
            "a4ca9acf23db7af067fa59b466f3a8b0dbde02e6c009d096cfe80a6d618d5e94"
        );
        assert_eq!(record["previous_rung_summary_sha256"], previous);
        previous = serde_json::json!(publication.summary_sha256());
    }
    // Rungs relaunch the shared static controls with unchanged decks, and
    // every switching deck is new.
    let decks: Vec<HashSet<String>> = launched
        .iter()
        .map(|calls| calls.iter().map(|(_, deck)| deck.clone()).collect())
        .collect();
    assert!(decks.iter().all(|rung| !rung.is_empty()));
    let shared: HashSet<_> = decks[0].intersection(&decks[1]).cloned().collect();
    assert_eq!(shared, decks[1].intersection(&decks[2]).cloned().collect());
    assert_eq!(shared, decks[0].intersection(&decks[2]).cloned().collect());
    assert_eq!(decks[0].len() - shared.len(), 28 * 3);
}

#[test]
fn a_rerun_rung_that_does_not_finish_stops_the_rerun() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = Root::new();
    let (result, launched) = rerun_with_fake(&root, false);
    let result = result.unwrap();
    assert!(!result.is_complete() && !result.is_finished_with_failures());
    assert_eq!(result.rungs().len(), 1);
    // The stopped rung left points unrun, so every listed point stays outstanding.
    assert_eq!(result.remaining_conditions().len(), 28);
    let rung = &result.rungs()[0];
    assert!(!rung.is_finished_with_failures() && !rung.is_rerun_complete());
    assert!(!launched[0].is_empty() && launched[1].is_empty() && launched[2].is_empty());
    assert!(!root.0.join("uneven-rerun-b").exists());
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(root.0.join("uneven-rerun-a/summary.json")).unwrap())
            .unwrap();
    assert_eq!(summary["outcome"], "blocked");
}

#[test]
fn the_corner_step_rerun_runs_one_rung_with_the_calibration_decks() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = Root::new();
    let bytes = crate::cell_current::uneven_rerun::CORNER_STEP_POLICY_BYTES;
    let (result, launched) = rerun_policy_with_fake(&root, true, bytes);
    let result = result.unwrap();
    assert!(result.is_finished_with_failures());
    assert_eq!(
        result.remaining_conditions(),
        [(7, 0, 5), (7, 1, 4), (7, 2, 2)]
    );
    let labels: Vec<_> = result.rungs().iter().map(|r| r.attempt_label()).collect();
    assert_eq!(labels, ["uneven-rerun-d"]);
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(root.0.join("uneven-rerun-d/summary.json")).unwrap())
            .unwrap();
    assert_eq!(summary["cases"].as_array().unwrap().len(), 3);
    assert_eq!(summary["invocations"].as_array().unwrap().len(), 27);
    let record = &summary["native_evidence"]["failed_point_rerun"];
    assert_eq!(record["rung"], "d");
    assert_eq!(
        record["source_attempt_label"],
        "uneven-rerun-20261028-r2-1-c"
    );
    assert_eq!(
        record["source_summary_sha256"],
        "117a4bc21636f2f8006eb47d5df53df4ae9451c0b02ded7a1961ba348d9f0612"
    );
    assert_eq!(
        record["previous_rung_summary_sha256"],
        serde_json::Value::Null
    );
    // Every call renders exactly the full calibration's deck.
    let (inputs, uneven, policy) = uneven_rerun_policy(bytes);
    let mut expected = HashSet::new();
    for &(event, slew, load) in policy.conditions() {
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = crate::cell_current::events::cases(&inputs, kind)
                .unwrap()
                .into_iter()
                .find(|case| {
                    (
                        case.id().event().get(),
                        case.id().slew_index(),
                        case.id().load_index(),
                    ) == (event, slew, load)
                })
                .unwrap();
            for level in 0..3 {
                expected.insert(
                    render_checked_deck(&inputs, &uneven, &case, level)
                        .unwrap()
                        .into_invocation()
                        .deck_sha256()
                        .as_str()
                        .to_owned(),
                );
            }
        }
    }
    let decks: HashSet<String> = launched[0].iter().map(|(_, deck)| deck.clone()).collect();
    assert_eq!(decks, expected);
}

/// The refined-grid inputs, the fine-grid base and the refined calibration profile.
fn refined_calibration_pair() -> (
    InputManifest,
    InputManifest,
    ReferenceProfile,
    ReferenceProfile,
) {
    let (_, base_inputs, base, _) = uneven_calibration_pair();
    let inputs = load_inputs(
        &bytes("fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"),
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate"),
    )
    .unwrap();
    let refined = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::REFINED_POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    (inputs, base_inputs, base, refined)
}

#[test]
fn the_refined_ladder_runs_its_three_rungs_on_the_refined_inputs() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::uneven_rerun::{parse, REFINED_LADDER_POLICY_BYTES};
    let root = Root::new();
    let (inputs, _, _, refined) = refined_calibration_pair();
    let ladder = parse(REFINED_LADDER_POLICY_BYTES, &inputs, &refined).unwrap();
    let (result, launched) = rerun_parsed_with_fake(&root, true, &inputs, &refined, &ladder);
    let result = result.unwrap();
    // Every call fails and is recorded, so each rung runs all 50 conditions.
    assert!(result.is_finished_with_failures() && !result.is_complete());
    assert_eq!(result.remaining_conditions(), ladder.conditions());
    let labels: Vec<_> = result.rungs().iter().map(|r| r.attempt_label()).collect();
    assert_eq!(
        labels,
        ["uneven-rerun-a", "uneven-rerun-b", "uneven-rerun-c"]
    );
    let mut previous = serde_json::Value::Null;
    for (rung, publication) in ["a", "b", "c"].into_iter().zip(result.rungs()) {
        let summary: serde_json::Value = serde_json::from_slice(
            &fs::read(
                root.0
                    .join(publication.attempt_label())
                    .join("summary.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(summary["outcome"], "finished_with_failures");
        assert_eq!(
            summary["input_manifest_sha256"],
            inputs.original_bytes_sha256().as_str()
        );
        assert_eq!(summary["profile_sha256"], ladder.identity().as_str());
        assert_eq!(summary["cases"].as_array().unwrap().len(), 50);
        assert_eq!(summary["invocations"].as_array().unwrap().len(), 450);
        let record = &summary["native_evidence"]["failed_point_rerun"];
        assert_eq!(record["rung"], rung);
        assert_eq!(record["conditions"].as_array().unwrap().len(), 50);
        assert_eq!(
            record["source_attempt_label"],
            "uneven-refined-calibration-20261103-r2-1-n"
        );
        assert_eq!(
            record["source_summary_sha256"],
            "2bcf8bd4a56cc9be4bba689dcc13ae14220aae8db6a5f2424afd1a217215d820"
        );
        assert_eq!(record["previous_rung_summary_sha256"], previous);
        previous = serde_json::json!(publication.summary_sha256());
    }
    // The rungs share the static control decks; every switching deck is new.
    let decks: Vec<HashSet<String>> = launched
        .iter()
        .map(|calls| calls.iter().map(|(_, deck)| deck.clone()).collect())
        .collect();
    let shared: HashSet<_> = decks[0].intersection(&decks[1]).cloned().collect();
    assert_eq!(shared, decks[1].intersection(&decks[2]).cloned().collect());
    assert_eq!(shared, decks[0].intersection(&decks[2]).cloned().collect());
    for rung in &decks {
        assert_eq!(rung.len() - shared.len(), 50 * 3);
    }
}

#[test]
fn each_rerun_route_refuses_another_grid_policy_or_source_before_any_record() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use crate::cell_current::uneven_rerun::{
        POLICY_BYTES, REFINED_LADDER_POLICY_BYTES, REFINED_NODE_POLICY_BYTES,
        REFINED_PROBE_POLICY_BYTES,
    };
    let (refined_inputs, base_inputs, base, _) = refined_calibration_pair();
    let (uneven_inputs, _, _, _) = uneven_calibration_pair();
    let missing = Path::new("/nonexistent/powerscope-refined-ladder-source.json");
    let source = |inputs: &InputManifest, policy: &[u8]| {
        publish_native_uneven_rerun(
            inputs,
            &base_inputs,
            &base,
            policy,
            "label",
            b"{}",
            b"{}",
            b"{}",
            missing,
        )
        .unwrap_err()
        .to_string()
    };
    let no_source = |inputs: &InputManifest, policy: &[u8]| {
        publish_native_refined_calibration(
            inputs,
            &base_inputs,
            &base,
            policy,
            "label",
            b"{}",
            b"{}",
            b"{}",
        )
        .unwrap_err()
        .to_string()
    };
    let mismatch = "identity or recipe mismatch";
    for (refusal, expected) in [
        // The refined ladder needs its source, on the refined inputs only.
        (
            source(&refined_inputs, REFINED_LADDER_POLICY_BYTES),
            "summary is unreadable",
        ),
        (
            no_source(&refined_inputs, REFINED_LADDER_POLICY_BYTES),
            "without a source summary",
        ),
        (
            source(&uneven_inputs, REFINED_LADDER_POLICY_BYTES),
            mismatch,
        ),
        // So does the refined probe.
        (
            source(&refined_inputs, REFINED_PROBE_POLICY_BYTES),
            "summary is unreadable",
        ),
        (
            no_source(&refined_inputs, REFINED_PROBE_POLICY_BYTES),
            "without a source summary",
        ),
        (source(&uneven_inputs, REFINED_PROBE_POLICY_BYTES), mismatch),
        // The new-node policy takes no source, on the refined inputs only.
        (
            source(&refined_inputs, REFINED_NODE_POLICY_BYTES),
            "refined grid's new nodes",
        ),
        (
            no_source(&uneven_inputs, REFINED_NODE_POLICY_BYTES),
            mismatch,
        ),
        // The uneven grid's ladder stays on its own inputs, with a source.
        (source(&refined_inputs, POLICY_BYTES), mismatch),
        (
            no_source(&uneven_inputs, POLICY_BYTES),
            "without a source summary",
        ),
    ] {
        assert!(refusal.contains(expected), "{refusal}");
    }
}
