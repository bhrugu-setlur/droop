//! Synthetic software checks only. No simulator, authority store or held-out
//! reference files are opened by these tests.
use super::*;
use crate::cell_current::{
    events, evidence, metrics,
    process::{self, AttemptBudget},
    types::*,
    workflow::acceptance_driver::*,
    *,
};
use coordinator::{run, Guard};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, OnceLock,
    },
};

struct Root(PathBuf);
impl Root {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "droop-native-acceptance-software-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(fs::canonicalize(p).unwrap())
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn fixture() -> &'static (InputManifest, ReferenceProfile) {
    static F: OnceLock<(InputManifest, ReferenceProfile)> = OnceLock::new();
    F.get_or_init(||{
        let inputs=parse_inputs(include_bytes!("../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json")).unwrap();
        let base=parse_profile(include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),&inputs).unwrap();
        let profile=crate::cell_current::acceptance_reference::parse_full54(crate::cell_current::acceptance_reference::FULL54_POLICY_BYTES,&inputs,&base).unwrap();
        (inputs,profile)
    })
}
fn synthetic_trace(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
) -> Trace {
    synthetic_pulse(inputs, profile, case, level, 2e-7)
}
/// A held-out event pulse of `pulse` amperes; controls stay quiet.
fn synthetic_pulse(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
    pulse: f64,
) -> Trace {
    let w = profile
        .event_grid(case.id().event())
        .unwrap()
        .analysis_window();
    let width = (w.end_s() * 0.5).min(0.5e-9);
    let amplitude = if case.id().kind() == CaseKind::HeldOut {
        pulse
    } else {
        0.0
    };
    let points = [
        (w.start_s(), 0.0),
        (0.0, 0.0),
        (10e-12, amplitude),
        (width, amplitude),
        (width + 10e-12, 0.0),
        (w.end_s(), 0.0),
    ];
    let cell = inputs
        .events()
        .iter()
        .find(|e| e.id() == case.id().event())
        .unwrap()
        .cell();
    let declared = profile.level(level).unwrap();
    let direct = DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
        inputs.cells()[0].temperature_c(),
        Process::Typical,
        inputs
            .native_input_recipe()
            .unwrap()
            .model_selection_id()
            .to_owned(),
        inputs.ngspice().compatibility_settings().to_vec(),
        process::calibration_method_for_invocation(
            profile,
            level,
            Some(cell),
            Some(case.id().kind()),
        )
        .unwrap(),
        process::calibration_relative_tolerance_for_invocation(
            profile,
            level,
            Some(cell),
            Some(case.id().kind()),
        )
        .unwrap(),
        declared.absolute_tolerance_a(),
        content_digest(b"synthetic stdout"),
        content_digest(b"synthetic stderr"),
    )
    .unwrap()
    .with_verified_invocation_context(Some(cell), Some(case.id().kind()));
    let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
        inputs,
        profile,
        level as u8,
        direct,
    )
    .unwrap();
    let deck =
        crate::cell_current::deck::render_checked_deck(inputs, profile, case, level).unwrap();
    let context =
        RunContext::from_canonical_invocation(deck.into_invocation(), inputs, profile, effective)
            .unwrap();
    let emitted = context.emitted_inputs().clone();
    let output = metrics::tests::expected_output_for_case(case, &points);
    metrics::tests::trace_for_case_with_context(
        case,
        context,
        &points,
        Endpoints::try_new(0.0, 0.0).unwrap(),
        output,
        emitted,
    )
}
fn predictions() -> preparation::PreparedPredictions {
    let (inputs, profile) = fixture();
    predictions_for(inputs, profile)
}
fn predictions_for(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> preparation::PreparedPredictions {
    let mut predictions = Vec::new();
    let mut encoded = Vec::new();
    for case in events::cases(inputs, CaseKind::HeldOut).unwrap() {
        let trace = synthetic_trace(inputs, profile, &case, 2);
        predictions.push(
            Prediction::try_new(
                case.id().clone(),
                inputs.original_bytes_sha256().clone(),
                profile.profile_sha256().clone(),
                content_digest(b"software model"),
                content_digest(b"software source"),
                trace.supply_current_a().clone(),
                trace.endpoints(),
            )
            .unwrap(),
        );
        encoded
            .push(serde_json::to_vec(&json!({"software_only":true,"case_id":case.id()})).unwrap());
    }
    preparation::PreparedPredictions {
        predictions,
        encoded,
        index: b"{\"software_only\":true}".to_vec(),
        deck_index_sha256: content_digest(b"synthetic decks"),
        report: json!({}),
    }
}
struct Check {
    consumed: AtomicUsize,
    fail: AtomicBool,
    // Like the live guard, a cancelled attempt fails every later boundary.
    cancel: Arc<AtomicBool>,
}
impl RequestCheck for Check {
    fn verify(&self, _: usize, _: &InvocationKey) -> Result<String> {
        self.boundary()?;
        Ok("1".repeat(40))
    }
}
impl Guard for Check {
    fn boundary(&self) -> Result<()> {
        if self.fail.load(Ordering::SeqCst) {
            Err(Error::approval("synthetic identity changed"))
        } else if self.cancel.load(Ordering::SeqCst) {
            Err(Error::Process("synthetic acceptance interrupted".into()))
        } else {
            Ok(())
        }
    }
    fn consume_catalogue(&self) -> Result<()> {
        if self.consumed.fetch_add(1, Ordering::SeqCst) != 0 {
            Err(Error::approval("synthetic catalogue already consumed"))
        } else {
            Ok(())
        }
    }
}
#[derive(Default)]
struct State {
    seen: Mutex<std::collections::BTreeSet<usize>>,
    active: AtomicUsize,
    maximum: AtomicUsize,
    cancel: Arc<AtomicBool>,
    mode: usize,
    attempt_path: PathBuf,
}
struct Fake {
    ordinal: usize,
    state: Arc<State>,
    recorded: Option<Value>,
}
impl AcceptanceDriver for Fake {
    fn reserve(&mut self, _: &str) -> Result<()> {
        Ok(())
    }
    fn fork(&self, ordinal: usize) -> Result<Box<dyn AcceptanceDriver>> {
        Ok(Box::new(Self {
            ordinal,
            state: Arc::clone(&self.state),
            recorded: None,
        }))
    }
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
        check: &dyn RequestCheck,
    ) -> Result<Trace> {
        assert!(attempt
            .calibration_artifact_bindings()?
            .contains_key("predictions/case-0335.json"));
        assert!(self.state.seen.lock().unwrap().insert(self.ordinal));
        check.verify(case_index(self.ordinal), key)?;
        budget.admit_launch()?;
        budget.record_child_spawn();
        let active = self.state.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.state.maximum.fetch_max(active, Ordering::SeqCst);
        std::thread::yield_now();
        self.state.active.fetch_sub(1, Ordering::SeqCst);
        if matches!(self.state.mode, 1 | 5) && self.ordinal == 7 {
            return Err(Error::Process("synthetic child failed".into()));
        }
        if self.state.mode == 5 && (4..7).contains(&self.ordinal) {
            // Siblings in ordinal 7's batch return only after its failure has
            // cancelled them, so handle order alone would list them first.
            let started = std::time::Instant::now();
            while !self.state.cancel.load(Ordering::SeqCst) {
                assert!(started.elapsed() < std::time::Duration::from_secs(60));
                std::thread::yield_now();
            }
        }
        if self.state.mode == 2 && self.ordinal == 7 {
            panic!("synthetic worker panic");
        }
        if self.state.mode == 3 && self.ordinal == 7 {
            fs::write(
                self.state.attempt_path.join("predictions/case-0000.json"),
                b"altered",
            )
            .unwrap();
        }
        check.verify(case_index(self.ordinal), key)?;
        budget.release_readiness_staging_after_cleanup()?;
        let level = key.level() as usize;
        // Uneven-plan modes: (ordinals that crash with a recorded failure,
        // ordinals whose event pulse fails precision at level 0).
        let rung = self.ordinal.checked_sub(MAIN_CALLS).map(|o| o / 1008);
        let (crash, imprecise): (Vec<usize>, Vec<usize>) = match self.state.mode {
            20 | 27 => (vec![9], vec![]),
            21 => (vec![12], vec![]),
            22 => (vec![], vec![18, retry_ordinal(0, 2, 0)]),
            23 => (vec![3], vec![]),
            24 => (vec![9, 18], vec![]),
            // Forty conditions' level-0 event calls crash.
            28 => ((0..40).map(|i| i * 9).collect(), vec![]),
            _ => (vec![], vec![]),
        };
        if self.state.mode == 25 {
            // Every call crashes with a realistic record and retained artifacts.
            let base = PathBuf::from(format!(
                "invocations/acceptance/event-{:02}-{}-slew-{}-load-{}/level-{}.json",
                key.event().get(),
                match key.kind() {
                    CaseKind::HeldOut => "held_out",
                    CaseKind::HeldOutInitialControl => "held_out_initial_control",
                    _ => "held_out_final_control",
                },
                key.slew_index(),
                key.load_index(),
                key.level()
            ));
            for extension in ["stdout.txt", "stderr.txt", "process-failure.json"] {
                attempt.write_new(
                    &base.with_extension(extension),
                    b"synthetic failure artifact",
                )?;
            }
            self.recorded = Some(json!({
                "kind": "solver_abort", "exit_code": 1,
                "deck_sha256": "0".repeat(64), "raw_sha256": null,
                "staged_tree_index": StagedNativeSourceIndex::from_r2_manifest(inputs)?,
                "elapsed_s": 1.2, "required_sigkill": false,
                "process_failure_artifact": base.with_extension("process-failure.json"),
                "code_identity": {"before": "0".repeat(40), "after": "0".repeat(40)},
            }));
            return Err(Error::Process(
                "R2 checked native child exited unsuccessfully".into(),
            ));
        }
        if self.state.mode == 27 && rung.is_some() && case_index(self.ordinal) == 1 {
            return Ok(synthetic_pulse(inputs, profile, case, level, 1e-3));
        }
        if crash.contains(&self.ordinal) {
            self.recorded = Some(json!({"kind":"solver_abort","ordinal":self.ordinal}));
            return Err(Error::Process("synthetic solver abort".into()));
        }
        if imprecise.contains(&self.ordinal) {
            assert_eq!(level, 0);
            return Ok(synthetic_pulse(inputs, profile, case, level, 3e-7));
        }
        assert!(
            rung.is_none()
                || profile.acceptance_retry().map(|r| r.id) == Some(['a', 'b', 'c'][rung.unwrap()])
        );
        Ok(synthetic_trace(inputs, profile, case, level))
    }
    fn take_recorded_failure(&mut self) -> Option<Value> {
        self.recorded.take()
    }
    fn cancellation(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.state.cancel)
    }
    fn close(&self) -> Result<NativeClosure> {
        if self.state.mode == 4 {
            Err(Error::Evidence("synthetic raw changed".into()))
        } else {
            Ok(NativeClosure {
                files: Vec::new(),
                directories: Vec::new(),
            })
        }
    }
}
fn exercise(mode: usize) -> (Result<(i32, Value)>, Arc<State>) {
    let root = Root::new();
    let attempt = evidence::new_attempt(&root.0, "software-only").unwrap();
    let (inputs, profile) = fixture();
    let mut budget =
        AttemptBudget::try_new(&inputs.phase_limits().acceptance().for_proposed_acceptance())
            .unwrap();
    budget.enable_proposed_acceptance_storage().unwrap();
    let state = Arc::new(State {
        mode,
        attempt_path: root.0.join("software-only"),
        ..State::default()
    });
    let mut driver = Fake {
        ordinal: 0,
        state: Arc::clone(&state),
        recorded: None,
    };
    let guard = Check {
        consumed: AtomicUsize::new(0),
        fail: AtomicBool::new(false),
        cancel: Arc::clone(&state.cancel),
    };
    let result = run(
        inputs,
        profile,
        predictions(),
        &attempt,
        budget,
        &mut driver,
        &guard,
        json!({"software_only":true}),
        None,
    );
    assert_eq!(guard.consumed.load(Ordering::SeqCst), 1);
    assert_eq!(state.active.load(Ordering::SeqCst), 0);
    assert!(state.maximum.load(Ordering::SeqCst) <= 4);
    (
        result.map(|(exit, bytes)| (exit, serde_json::from_slice(&bytes).unwrap())),
        state,
    )
}
#[test]
fn all_saved_predictions_precede_every_fresh_synthetic_request_and_pass_all_cases() {
    let (result, state) = exercise(0);
    let (exit, summary) = result.unwrap();
    assert_eq!(
        exit,
        0,
        "failure={} returned={} spawned={} invalid={} first_invalid={}",
        summary["terminal_failure"],
        summary["returned_requests"],
        summary["spawned_native_children"],
        summary["invalid_conditions"],
        summary["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["outcome"] != "pass")
            .unwrap_or(&Value::Null)
    );
    assert_eq!(summary["returned_requests"], 3024);
    assert_eq!(summary["spawned_native_children"], 3024);
    assert_eq!(state.seen.lock().unwrap().len(), 3024);
    assert_eq!(summary["cases"].as_array().unwrap().len(), 336);
    assert_eq!(summary["accepted_library_updated"], false);
}
#[test]
fn child_failure_panic_and_raw_closure_failure_cannot_pass_or_retry() {
    for mode in [1, 2, 4] {
        let (result, _) = exercise(mode);
        let (exit, summary) = result.unwrap();
        assert_eq!(exit, 2);
        assert_eq!(summary["outcome"], "invalid");
        assert_eq!(summary["invocations"].as_array().unwrap().len(), 3024);
    }
    assert!(exercise(3).0.is_err());
}
#[test]
fn first_stopping_error_survives_later_cancellation_rejections() {
    for (mode, reason, error) in [
        (1, "checked_native_request_failed", "synthetic child failed"),
        (
            2,
            "checked_native_request_failed",
            "acceptance worker panicked",
        ),
        (4, "native_tree_closure_failed", "synthetic raw changed"),
    ] {
        let (result, _) = exercise(mode);
        let summary = result.unwrap().1;
        let failures = summary["failures"].as_array().unwrap();
        assert_eq!(summary["terminal_failure"], reason, "mode {mode}");
        assert_eq!(failures[0]["reason"], reason, "mode {mode}");
        let first = failures[0]["error"].as_str().unwrap();
        assert!(first.contains(error), "mode {mode}: {first}");
        if mode != 4 {
            assert!(first.starts_with("ordinal 7: "), "mode {mode}: {first}");
            let failed = &summary["invocations"][7];
            assert_eq!(failed["state"], "failed");
            assert!(failed["error"].as_str().unwrap().contains(error));
            // The cancellation-driven guard rejection is kept, but only
            // after the original cause.
            let last = failures.last().unwrap();
            assert_eq!(last["reason"], "terminal_deadline_or_identity_changed");
            assert!(last["error"]
                .as_str()
                .unwrap()
                .contains("synthetic acceptance interrupted"));
        }
    }
    let summary = exercise(0).0.unwrap().1;
    assert_eq!(summary["terminal_failure"], Value::Null);
    assert_eq!(summary["failures"], json!([]));
}
#[test]
fn sibling_cancellations_sort_after_their_concurrent_cause() {
    let summary = exercise(5).0.unwrap().1;
    let failures = summary["failures"].as_array().unwrap();
    let errors: Vec<&str> = failures
        .iter()
        .map(|failure| failure["error"].as_str().unwrap())
        .collect();
    assert!(errors[0].starts_with("ordinal 7: "), "{errors:?}");
    assert!(errors[0].contains("synthetic child failed"), "{errors:?}");
    for ordinal in 4..7 {
        let at = errors
            .iter()
            .position(|e| e.starts_with(&format!("ordinal {ordinal}: ")))
            .unwrap_or_else(|| panic!("ordinal {ordinal} missing: {errors:?}"));
        assert!(at > 0);
        assert!(errors[at].contains("synthetic acceptance interrupted"));
        assert_eq!(summary["invocations"][ordinal]["state"], "failed");
    }
}

fn uneven_fixture() -> &'static (InputManifest, ReferenceProfile) {
    static F: OnceLock<(InputManifest, ReferenceProfile)> = OnceLock::new();
    F.get_or_init(|| {
        let (base_inputs, _) = fixture();
        let base = parse_profile(include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"), base_inputs).unwrap();
        let inputs = parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
        ))
        .unwrap()
        .with_held_out_set(HeldOutSet::UnevenCellCentres)
        .unwrap();
        let calibration = crate::cell_current::uneven_grid::parse(
            crate::cell_current::uneven_grid::POLICY_BYTES,
            &inputs,
            base_inputs,
            &base,
        )
        .unwrap();
        let profile = crate::cell_current::acceptance_reference::parse_uneven(
            crate::cell_current::acceptance_reference::UNEVEN_POLICY_BYTES,
            &inputs,
            &calibration,
        )
        .unwrap();
        (inputs, profile)
    })
}
/// The run's exit code, summary, distinct native ordinals and the full
/// published case reports (each checked against its compact summary row).
fn exercise_uneven(
    mode: usize,
    fill_adjacent: Vec<usize>,
    maximum: usize,
) -> (i32, Value, usize, Vec<Value>) {
    let root = Root::new();
    let attempt = evidence::new_attempt(&root.0, "software-only").unwrap();
    let (inputs, profile) = uneven_fixture();
    let mut budget =
        AttemptBudget::try_new(&inputs.phase_limits().acceptance().for_uneven_acceptance())
            .unwrap();
    budget.enable_proposed_acceptance_storage().unwrap();
    let state = Arc::new(State {
        mode,
        attempt_path: root.0.join("software-only"),
        ..State::default()
    });
    let mut driver = Fake {
        ordinal: 0,
        state: Arc::clone(&state),
        recorded: None,
    };
    let guard = Check {
        consumed: AtomicUsize::new(0),
        fail: AtomicBool::new(false),
        cancel: Arc::clone(&state.cancel),
    };
    let plan = coordinator::UnevenPlan {
        retries: preparation::uneven_retry_profiles(profile).unwrap(),
        fill_adjacent,
        maximum_retried_conditions: maximum,
    };
    let (exit, bytes) = run(
        inputs,
        profile,
        predictions_for(inputs, profile),
        &attempt,
        budget,
        &mut driver,
        &guard,
        json!({"software_only":true}),
        Some(&plan),
    )
    .unwrap();
    assert_eq!(guard.consumed.load(Ordering::SeqCst), 1);
    assert!(state.maximum.load(Ordering::SeqCst) <= 4);
    assert!(bytes.len() <= evidence::MAX_SUMMARY_BYTES);
    let summary: Value = serde_json::from_slice(&bytes).unwrap();
    let cases = (0..336)
        .map(|i| {
            let row = &summary["cases"][i];
            let bytes = fs::read(state.attempt_path.join(row["report"].as_str().unwrap())).unwrap();
            assert_eq!(row["report_sha256"], content_digest(&bytes).as_str());
            let case: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(row["outcome"], case["outcome"]);
            case
        })
        .collect();
    let seen = state.seen.lock().unwrap().len();
    (exit, summary, seen, cases)
}
#[test]
fn uneven_run_records_a_crash_and_takes_the_first_retry_rung_that_validates() {
    let (exit, summary, seen, cases) = exercise_uneven(20, vec![], 16);
    assert_eq!(exit, 0, "{}", cases[1]);
    assert_eq!(
        summary["format"],
        "powerscope-native-uneven-grid-acceptance-result-v1"
    );
    assert_eq!(summary["outcome"], "pass");
    assert_eq!(summary["failures"], json!([]));
    assert_eq!(summary["invocations"][9]["state"], "failed_recorded");
    assert_eq!(summary["invocations"][9]["failure"]["kind"], "solver_abort");
    assert_eq!(summary["recorded_request_failures"], 1);
    assert_eq!(summary["returned_requests"], 3023);
    // One rung, three event calls; the controls come from the main pass.
    assert_eq!(seen, 3027);
    assert_eq!(summary["spawned_native_children"], 3027);
    assert_eq!(summary["retry_invocations"].as_array().unwrap().len(), 3);
    assert_eq!(summary["cases"][1]["retry_rung"], "a");
    assert_eq!(cases[1]["outcome"], "pass");
    assert_eq!(cases[1]["retry_rung"], "a");
    assert_eq!(
        cases[1]["main_pass"]["reason"],
        "reference_simulation_failed"
    );
    assert_eq!(summary["retries"]["needed"], 1);
}
#[test]
fn uneven_run_never_retries_a_failed_control_but_grades_every_other_condition() {
    let (exit, summary, seen, cases) = exercise_uneven(21, vec![], 16);
    assert_eq!(exit, 2);
    assert_eq!(summary["outcome"], "invalid");
    assert_eq!(
        summary["terminal_failure"],
        Value::Null,
        "{}",
        summary["failures"]
    );
    assert_eq!(seen, 3024);
    assert_eq!(summary["invalid_conditions"], 1);
    assert_eq!(summary["cases"][1]["reason"], "reference_simulation_failed");
    assert_eq!(cases[1]["failed_ordinals"], json!([12]));
    assert_eq!(cases[0]["outcome"], "pass");
    assert_eq!(cases[335]["outcome"], "pass");
}
#[test]
fn uneven_run_retries_a_failed_reference_through_the_rungs_in_order() {
    // Level 0 disagrees with levels 1 and 2, so the reference checks fail.
    let (exit, _, seen, cases) = exercise_uneven(22, vec![], 16);
    let case = &cases[2];
    assert_eq!(exit, 0, "{case}");
    assert_eq!(case["retry_rung"], "b");
    assert_eq!(case["main_pass"]["reason"], "reference_or_metric_invalid");
    assert_eq!(case["earlier_retries"][0]["rung"], "a");
    assert_eq!(
        case["earlier_retries"][0]["reason"],
        "reference_or_metric_invalid"
    );
    assert_eq!(seen, 3024 + 6);
}
#[test]
fn the_first_valid_retry_reference_is_kept_when_the_model_then_fails() {
    // Rung a's reference is valid but disagrees with the prediction.
    let (exit, summary, seen, cases) = exercise_uneven(27, vec![], 16);
    assert_eq!(exit, 1, "{}", cases[1]);
    assert_eq!(summary["outcome"], "fail");
    assert_eq!(cases[1]["retry_rung"], "a");
    assert_eq!(cases[1]["outcome"], "fail");
    assert_eq!(seen, 3027);
}
#[test]
fn uneven_fill_adjacent_conditions_stay_outside_the_main_result() {
    // Condition 0's initial control crashes; it is reported, not gated.
    let (exit, summary, _, _) = exercise_uneven(23, vec![0], 16);
    assert_eq!(exit, 0);
    assert_eq!(summary["outcome"], "pass");
    assert_eq!(summary["main_conditions"], 335);
    assert_eq!(summary["invalid_conditions"], 0);
    assert_eq!(summary["fill_adjacent"][0]["index"], 0);
    assert_eq!(summary["fill_adjacent"][0]["fill_adjacent"], true);
    assert_eq!(summary["fill_adjacent"][0]["outcome"], "invalid");
    // The same failure on a main condition makes the run invalid.
    let (exit, summary, _, _) = exercise_uneven(23, vec![], 16);
    assert_eq!(exit, 2);
    assert_eq!(summary["invalid_conditions"], 1);
}
#[test]
fn uneven_retries_run_only_within_their_fixed_condition_cap() {
    let (exit, summary, seen, _) = exercise_uneven(24, vec![], 1);
    assert_eq!(exit, 2);
    assert_eq!(seen, 3024);
    assert_eq!(summary["retries"]["needed"], 2);
    assert_eq!(summary["retries"]["ran"], false);
    assert_eq!(summary["retries"]["peak_retained_conditions"], 1);
    let (exit, summary, seen, cases) = exercise_uneven(24, vec![], 2);
    assert_eq!(exit, 0, "{}", cases[2]);
    assert_eq!(seen, 3030);
    // Retained controls never exceed the cap, however many conditions fail.
    let (exit, summary_many, seen, _) = exercise_uneven(28, vec![], 16);
    assert_eq!(exit, 2);
    assert_eq!(seen, 3024);
    assert_eq!(summary_many["retries"]["needed"], 40);
    assert_eq!(summary_many["retries"]["ran"], false);
    assert!(
        summary_many["retries"]["peak_retained_conditions"]
            .as_u64()
            .unwrap()
            <= 16
    );
    assert_eq!(summary["retries"]["peak_retained_conditions"], 2);
}
#[test]
fn every_main_call_failing_with_a_recorded_abort_still_publishes_a_bounded_summary() {
    let (exit, summary, seen, _) = exercise_uneven(25, vec![92], 16);
    assert_eq!(exit, 2);
    assert_eq!(summary["outcome"], "invalid");
    assert_eq!(summary["terminal_failure"], Value::Null);
    assert_eq!(seen, 3024);
    assert_eq!(summary["recorded_request_failures"], 3024);
    assert_eq!(summary["invalid_conditions"], 335);
    // The identical staged-source index is kept once, by hash.
    let shared = summary["recorded_failure_shared"].as_object().unwrap();
    assert_eq!(shared.len(), 1);
    let failure = &summary["invocations"][0]["failure"];
    assert!(shared.contains_key(failure["staged_tree_index_sha256"].as_str().unwrap()));
    assert!(failure.get("staged_tree_index").is_none());
    assert_eq!(failure["kind"], "solver_abort");
}
#[test]
fn uneven_run_still_stops_on_an_unrecorded_failure() {
    let (exit, summary, seen, _) = exercise_uneven(1, vec![], 16);
    assert_eq!(exit, 2);
    assert_eq!(summary["terminal_failure"], "checked_native_request_failed");
    assert_eq!(summary["invocations"][7]["state"], "failed");
    assert!(seen < 3024);
    assert_eq!(summary["retries"]["ran"], false);
}
#[test]
fn uneven_admission_identity_is_only_the_uneven_policy_and_its_retries() {
    use crate::cell_current::process::NativeAttemptAdmission as Admission;
    let (inputs, profile) = uneven_fixture();
    assert!(Admission::uneven_acceptance_identity(inputs, profile));
    for retry in preparation::uneven_retry_profiles(profile).unwrap() {
        assert!(Admission::uneven_acceptance_identity(inputs, &retry));
    }
    let plain = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
    ))
    .unwrap();
    assert!(!Admission::uneven_acceptance_identity(&plain, profile));
    let (quarter_inputs, quarter) = fixture();
    assert!(!Admission::uneven_acceptance_identity(inputs, quarter));
    assert!(!Admission::uneven_acceptance_identity(
        quarter_inputs,
        quarter
    ));
}
#[test]
fn lower_cells_route_has_no_fill_adjacent_case_and_refuses_other_sets() {
    use crate::cell_current::process::NativeAttemptAdmission as Admission;
    let (inputs, profile) = uneven_fixture();
    let lower = inputs
        .clone()
        .with_held_out_set(HeldOutSet::UnevenLowerCellCentres)
        .unwrap();
    let cases = events::cases(&lower, CaseKind::HeldOut).unwrap();
    assert!(preparation::uneven_fill_adjacent(&lower, &cases)
        .unwrap()
        .is_empty());
    assert!(contract::UnevenRoute::for_set(HeldOutSet::OuterTwelfths).is_none());
    // Admission follows the policy and the selected set together.
    assert!(Admission::uneven_acceptance_identity(inputs, profile));
    assert!(!Admission::uneven_acceptance_identity(&lower, profile));
}
/// The refined drawn set's admission needs its own policy, the refined
/// inputs and the set together; it reports no fill-adjacent case.
#[test]
fn refined_route_admits_only_its_policy_inputs_and_set() {
    use crate::cell_current::process::NativeAttemptAdmission as Admission;
    use crate::cell_current::{acceptance_reference, parse_inputs, parse_profile, uneven_grid};
    let refined_inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"
    ))
    .unwrap();
    let base_inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let base = parse_profile(
        include_bytes!(
            "../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"
        ),
        &base_inputs,
    )
    .unwrap();
    let drawn = refined_inputs
        .clone()
        .with_held_out_set(HeldOutSet::RefinedDrawn)
        .unwrap();
    let calibration = uneven_grid::parse(
        uneven_grid::REFINED_POLICY_BYTES,
        &drawn,
        &base_inputs,
        &base,
    )
    .unwrap();
    let profile = acceptance_reference::parse_uneven(
        acceptance_reference::REFINED_DRAWN_POLICY_BYTES,
        &drawn,
        &calibration,
    )
    .unwrap();
    assert!(Admission::uneven_acceptance_identity(&drawn, &profile));
    assert!(!Admission::uneven_acceptance_identity(
        &refined_inputs,
        &profile
    ));
    let (uneven_inputs, uneven_profile) = uneven_fixture();
    assert!(!Admission::uneven_acceptance_identity(
        &drawn,
        uneven_profile
    ));
    assert!(!Admission::uneven_acceptance_identity(
        uneven_inputs,
        &profile
    ));
    let cases = events::cases(&drawn, CaseKind::HeldOut).unwrap();
    assert!(preparation::uneven_fill_adjacent(&drawn, &cases)
        .unwrap()
        .is_empty());
    assert_eq!(
        preparation::uneven_retry_profiles(&profile).unwrap().len(),
        3
    );
    assert!(preparation::uneven_retry_profiles(&profile)
        .unwrap()
        .iter()
        .all(|retry| retry.corner_step_ends()));
}

#[test]
fn uneven_preparation_names_the_one_fill_adjacent_case_and_three_rungs() {
    let (inputs, profile) = uneven_fixture();
    let cases = events::cases(inputs, CaseKind::HeldOut).unwrap();
    let adjacent = preparation::uneven_fill_adjacent(inputs, &cases).unwrap();
    assert_eq!(adjacent, vec![92]);
    let id = cases[92].id();
    assert_eq!(
        (id.event().get(), id.slew_index(), id.load_index()),
        (23, 0, 0)
    );
    let rungs: Vec<char> = preparation::uneven_retry_profiles(profile)
        .unwrap()
        .iter()
        .map(|retry| retry.acceptance_retry().unwrap().id)
        .collect();
    assert_eq!(rungs, ['a', 'b', 'c']);
    // Quarter-point inputs never reach the uneven predictions.
    let (quarter_inputs, quarter) = fixture();
    let missing = std::path::Path::new("/nonexistent-uneven-root");
    assert!(
        preparation::prepare_uneven(quarter_inputs, quarter, missing, missing, missing).is_err()
    );
}
#[test]
fn retry_ordinals_are_unique_and_name_their_condition() {
    let mut seen = std::collections::BTreeSet::new();
    for ordinal in 0..MAIN_CALLS {
        assert_eq!(case_index(ordinal), ordinal / 9);
        seen.insert(ordinal);
    }
    for rung in 0..3 {
        for case in 0..336 {
            for level in 0..3 {
                let ordinal = retry_ordinal(rung, case, level);
                assert!(seen.insert(ordinal));
                assert_eq!(case_index(ordinal), case);
            }
        }
    }
}

#[test]
fn admission_accepts_only_the_two_candidate54_held_out_policies() {
    use crate::cell_current::acceptance_reference as policy;
    assert!(is_contract_policy(&contract::digest(
        policy::FULL54_POLICY_BYTES
    )));
    assert!(is_contract_policy(&contract::digest(
        policy::OUTER_TWELFTHS_POLICY_BYTES
    )));
    assert!(!is_contract_policy(&contract::digest(policy::POLICY_BYTES)));
}
