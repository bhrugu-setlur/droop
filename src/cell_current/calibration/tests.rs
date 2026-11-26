use super::*;
use crate::cell_current::model::tests::{
    calibration_fixture_inputs as model_fixture_inputs, calibration_fixture_trace,
};
use crate::cell_current::model::CheckedModelReference;
use std::collections::BTreeSet;

#[test]
fn parallel_all_reference_numerical_failures_fit_the_unchanged_summary_cap() {
    struct NumericalDriver;
    impl CalibrationDriver for NumericalDriver {
        fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
            unreachable!()
        }
        fn reference_batch(
            &mut self,
            requests: &[CalibrationRequest<'_>],
            budget: &mut AttemptBudget,
        ) -> Vec<CalibrationResponse> {
            requests.iter().map(|request| {
                budget.admit_launch().unwrap();
                CalibrationResponse {
                    result: Err(Error::Trace("synthetic unsettled waveform".into())),
                    initiated_cancellation: false,
                    numerical_evidence: Some(serde_json::json!({"ordinal": request.ordinal, "bounded_provenance": "x".repeat(5000)})),
                    reused_from: None,
                }
            }).collect()
        }
    }
    let (inputs, profile) = calibration_fixture_inputs();
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut NumericalDriver,
        true,
    )
    .unwrap();
    assert_eq!(report.budget.launch_count(), 6804);
    assert!(report
        .cases
        .iter()
        .all(|case| case.state == CalibrationCaseState::Invalid && case.failures.len() == 9));
    assert!(!report.is_candidate());
    for ordinal in 0..6804 {
        for suffix in ["stdout.txt", "stderr.txt", "trace-failure.json"] {
            // Longer than the longest canonical path: retain all three native
            // artifacts per failed call in the real worst-case summary bound.
            report.native_artifacts.insert(format!("invocations/calibration/{ordinal:04}-event-83-calibration_initial_control-slew-2-load-2/level-2.{suffix}"), Sha256::try_new("a".repeat(64), "synthetic artifact").unwrap());
        }
    }
    let prepared = PreparedCalibration::new(&report, "all-numerical").unwrap();
    assert!(prepared.summary().len() < crate::cell_current::evidence::MAX_SUMMARY_BYTES);
    assert_eq!(
        prepared
            .artifacts()
            .keys()
            .filter(|path| path.starts_with("numerical/"))
            .count(),
        6804
    );
    let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
    assert_eq!(
        summary["invocations"][6803]["state"]["evidence_path"],
        "numerical/call-6803.json"
    );
    assert!(summary["invocations"][0]["state"].get("evidence").is_none());
}

#[test]
fn parallel_collection_retains_every_failed_condition_and_never_builds_a_model() {
    let (inputs, profile) = calibration_fixture_inputs();
    let mut runner = RecordingRunner {
        inputs: &inputs,
        profile: &profile,
        calls: Vec::new(),
        fault: Fault::RefinementMismatch,
    };
    let report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut SoftwareDriver(&mut runner),
        true,
    )
    .unwrap();
    assert_eq!(runner.calls.len(), 6804, "{:?}", report.failure);
    assert_eq!(runner.calls.iter().collect::<BTreeSet<_>>().len(), 6804);
    assert!(report.model.is_none());
    assert!(report
        .cases
        .iter()
        .all(|case| case.state == CalibrationCaseState::Invalid && !case.failures.is_empty()));
    assert!(
        !report.budget.is_poisoned(),
        "numerical failure must not poison safe dispatch"
    );
    let prepared = PreparedCalibration::new(&report, "parallel-numerical").unwrap();
    for index in 0..756 {
        let row: serde_json::Value =
            serde_json::from_slice(&prepared.artifacts()[&format!("cases/case-{index:04}.json")])
                .unwrap();
        assert!(!row["case"]["failures"].as_array().unwrap().is_empty());
        assert!(row["reference"].is_null());
    }
}

#[test]
fn parallel_collection_preserves_complete_success_and_hard_stop_semantics() {
    let (inputs, profile) = calibration_fixture_inputs();
    for fault in [Fault::None, Fault::Missing(3), Fault::WrongLevel(3)] {
        let mut runner = RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
            fault,
        };
        let report = calibrate_mode(
            &inputs,
            &profile,
            AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
            &mut SoftwareDriver(&mut runner),
            true,
        )
        .unwrap();
        match fault {
            Fault::None => {
                assert!(report.is_candidate(), "{:?}", report.failure);
                assert_eq!(report.references.len(), 756);
                assert!(report.cases.iter().all(|case| case.failures.is_empty()));
            }
            Fault::Missing(_) => {
                assert_eq!(runner.calls.len(), 3);
                assert!(report.budget.is_poisoned());
                assert!(!report.is_candidate());
            }
            Fault::WrongLevel(_) => {
                // A returned batch is independently checked before another batch.
                assert_eq!(runner.calls.len(), 18);
                assert!(report.budget.is_poisoned());
                assert!(!report.is_candidate());
            }
            _ => unreachable!(),
        }
    }
}

fn calibration_fixture_inputs() -> (InputManifest, ReferenceProfile) {
    let (inputs, profile) = model_fixture_inputs();
    (
        inputs.with_test_calibration_storage_limits(1024 * 1024, 1024 * 1024 * 1024),
        profile,
    )
}

#[derive(Clone, Copy)]
enum Fault {
    None,
    Missing(usize),
    WrongLevel(usize),
    WrongCase(usize),
    ControlMismatch,
    RefinementMismatch,
}

struct RecordingRunner<'a> {
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    calls: Vec<(CaseId, usize)>,
    fault: Fault,
}

impl ReferenceRunner for RecordingRunner<'_> {
    fn reference(&mut self, case: &Case, level: usize) -> Result<Trace> {
        self.calls.push((case.id().clone(), level));
        let call = self.calls.len();
        if matches!(self.fault, Fault::Missing(index) if index == call) {
            return Err(Error::Process("synthetic missing curve".into()));
        }
        let other;
        let case = if matches!(self.fault, Fault::WrongCase(index) if index == call) {
            other = events::cases(self.inputs, case.id().kind()).unwrap()[1].clone();
            &other
        } else {
            case
        };
        let level = if matches!(self.fault, Fault::WrongLevel(index) if index == call) {
            (level + 1) % 3
        } else {
            level
        };
        let offset = match self.fault {
            Fault::ControlMismatch if case.id().kind() == CaseKind::CalibrationFinalControl => {
                1.0e-4
            }
            // Every event/control pair still agrees, but level 1 differs from
            // both neighbours, exercising the independent refinement gate.
            Fault::RefinementMismatch if level == 1 => 1.0e-4,
            _ => 0.0,
        };
        Ok(calibration_fixture_trace(
            self.inputs,
            self.profile,
            case,
            level as u8,
            call,
            offset,
        ))
    }
}

#[test]
fn complete_calibration_requests_exactly_6804_distinct_calls_and_builds_candidate() {
    let (inputs, profile) = calibration_fixture_inputs();
    let mut runner = RecordingRunner {
        inputs: &inputs,
        profile: &profile,
        calls: Vec::new(),
        fault: Fault::None,
    };
    let mut report = calibrate(&inputs, &profile, &mut runner).unwrap();
    assert!(report.failure.is_none(), "{:?}", report.failure);
    assert_eq!(runner.calls.len(), 6804);
    assert_eq!(runner.calls.iter().collect::<BTreeSet<_>>().len(), 6804);
    let expected = events::invocation_inventory(InvocationPhase::Calibration).unwrap();
    assert_eq!(
        report
            .invocations
            .iter()
            .map(|row| &row.key)
            .collect::<Vec<_>>(),
        expected.keys().iter().collect::<Vec<_>>()
    );
    for (key, (id, level)) in expected.keys().iter().zip(&runner.calls) {
        assert_eq!(
            id,
            &CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index()).unwrap()
        );
        assert_eq!(*level, usize::from(key.level()));
        assert!(matches!(
            id.kind(),
            CaseKind::Calibration
                | CaseKind::CalibrationInitialControl
                | CaseKind::CalibrationFinalControl
        ));
    }
    assert_eq!(report.cases.len(), 756);
    assert_eq!(report.references.len(), 756);
    let expected_cases = events::cases(&inputs, CaseKind::Calibration).unwrap();
    for (case_index, ((row, reference), expected)) in report
        .cases
        .iter()
        .zip(&report.references)
        .zip(expected_cases)
        .enumerate()
    {
        assert_eq!(&row.case_id, expected.id());
        assert_eq!(&row.case_id, reference.case_id());
        assert_eq!(row.state, CalibrationCaseState::Validated);
        assert_eq!(reference.diagnostics().event_identities[2].level(), 2);
        for (offset, identities) in [
            &reference.diagnostics().event_identities,
            &reference.diagnostics().initial_control_identities,
            &reference.diagnostics().final_control_identities,
        ]
        .iter()
        .enumerate()
        {
            for (level, identity) in identities.iter().enumerate() {
                let call = case_index * 9 + offset * 3 + level;
                match &report.invocations[call].state {
                    CalibrationInvocationState::Returned {
                        raw_sha256,
                        deck_sha256,
                        ..
                    } => {
                        assert_eq!(raw_sha256, identity.raw_sha256());
                        assert_eq!(deck_sha256, identity.deck_sha256());
                    }
                    state => panic!("missing returned identity: {state:?}"),
                }
            }
        }
    }
    let model = report
        .model
        .as_ref()
        .expect("complete calibration yields a model");
    assert_eq!(
        &Model::parse(model.bytes(), model.sha256(), &inputs, &profile).unwrap(),
        model
    );
    #[cfg(unix)]
    {
        let expected = model.bytes().to_vec();
        let expected_hash = model.sha256().clone();
        let root = PublicationRoot::new();
        let attempt = crate::cell_current::evidence::new_attempt(&root.0, "complete").unwrap();
        let summary_hash = report.publish(&attempt).unwrap();
        let directory = root.0.join("complete");
        let bytes = std::fs::read(directory.join("summary.json")).unwrap();
        assert_eq!(digest(&bytes), summary_hash.as_str());
        let summary: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(summary["outcome"], "candidate");
        assert_eq!(summary["accuracy_claim"], "not_evaluated");
        assert_eq!(summary["cases"].as_array().unwrap().len(), 756);
        assert_eq!(summary["invocations"].as_array().unwrap().len(), 6804);
        let mut library = Vec::new();
        for chunk in summary["library"]["chunks"].as_array().unwrap() {
            library.extend(std::fs::read(directory.join(chunk["path"].as_str().unwrap())).unwrap());
        }
        assert_eq!(library, expected);
        assert_eq!(digest(&library), expected_hash.as_str());
        assert_eq!(summary["library"]["sha256"], expected_hash.as_str());
        assert_eq!(
            summary["library"]["encoding"],
            "ordered_concatenation_of_model_v1_bytes"
        );
        for (path, hash) in summary["artifact_sha256"].as_object().unwrap() {
            assert_eq!(
                digest(&std::fs::read(directory.join(path)).unwrap()),
                hash.as_str().unwrap()
            );
        }
        let case: serde_json::Value =
            serde_json::from_slice(&std::fs::read(directory.join("cases/case-0000.json")).unwrap())
                .unwrap();
        assert_eq!(
            case["reference"]["event_convergence"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            case["reference"]["initial_control_identities"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert!(report.publish(&attempt).is_err());
        assert!(attempt
            .write_new(std::path::Path::new("late.json"), b"{}")
            .is_err());
        assert!(crate::cell_current::evidence::new_attempt(&root.0, "complete").is_err());
        assert_eq!(
            std::fs::read(directory.join("summary.json")).unwrap(),
            bytes
        );
    }
    // Exercise terminal capacity with a complete candidate and all native
    // proof/stream bindings. Use the longest canonical kind for every path
    // and leave generous space for the bounded review and recipe metadata.
    for index in 0..6804 {
        for extension in ["json", "stdout.txt", "stderr.txt"] {
            report.native_artifacts.insert(
                format!("invocations/calibration/event-83-calibration_initial_control-slew-2-load-2/level-{index:04}.{extension}"),
                inputs.original_bytes_sha256().clone(),
            );
        }
    }
    report.native_evidence = Some(serde_json::json!({"capacity_padding": "x".repeat(256 * 1024)}));
    let prepared = super::publication::PreparedCalibration::new(&report, "capacity").unwrap();
    assert!(prepared.summary().len() <= crate::cell_current::evidence::MAX_SUMMARY_BYTES);
}

#[cfg(unix)]
struct PublicationRoot(std::path::PathBuf);

#[cfg(unix)]
impl PublicationRoot {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "powerscope-calibration-publication-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

#[cfg(unix)]
impl Drop for PublicationRoot {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[cfg(unix)]
fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(unix)]
fn partial_report() -> CalibrationReport {
    let (inputs, profile) = calibration_fixture_inputs();
    calibrate(
        &inputs,
        &profile,
        &mut RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
            fault: Fault::Missing(17),
        },
    )
    .unwrap()
}

#[cfg(unix)]
#[test]
fn calibration_publication_retains_partial_diagnostics_without_a_library_or_raw_error_text() {
    let mut report = partial_report();
    report.failure.as_mut().unwrap().error =
        Error::Process("/private/source/secret diagnostic".into());
    let root = PublicationRoot::new();
    let attempt = crate::cell_current::evidence::new_attempt(&root.0, "partial").unwrap();
    report.publish(&attempt).unwrap();
    let bytes = std::fs::read(root.0.join("partial/summary.json")).unwrap();
    let summary: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(summary["outcome"], "blocked");
    assert!(summary["library"].is_null());
    assert_eq!(
        summary["failure"],
        serde_json::json!({"stage":"request", "category":"process"})
    );
    assert_eq!(summary["invocations"][15]["state"]["state"], "returned");
    assert_eq!(summary["invocations"][16]["state"]["state"], "failed");
    assert_eq!(summary["invocations"][17]["state"]["state"], "not_run");
    assert!(!String::from_utf8(bytes).unwrap().contains("secret"));
    assert!(!root.0.join("partial/library").exists());
    for (index, state) in [(0, "validated"), (1, "invalid"), (2, "not_run")] {
        let bytes =
            std::fs::read(root.0.join(format!("partial/cases/case-{index:04}.json"))).unwrap();
        let case: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(case["case"]["state"], state);
        assert_eq!(case["reference"].is_null(), index != 0);
    }
}

#[cfg(unix)]
#[test]
fn calibration_publication_failures_preserve_files_and_consume_the_label() {
    for obstacle in ["summary.json", "cases/case-0001.json"] {
        let mut report = partial_report();
        let root = PublicationRoot::new();
        let attempt = crate::cell_current::evidence::new_attempt(&root.0, "occupied").unwrap();
        let path = root.0.join("occupied").join(obstacle);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"prior bytes").unwrap();
        assert!(report.publish(&attempt).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"prior bytes");
        assert!(root.0.join("occupied/cases/case-0000.json").is_file());
        assert!(report.publish(&attempt).is_err());
        assert!(attempt
            .write_new(std::path::Path::new("late.json"), b"{}")
            .is_err());
        assert!(crate::cell_current::evidence::new_attempt(&root.0, "occupied").is_err());
    }
}

#[cfg(unix)]
#[test]
fn calibration_publication_checks_storage_before_writing_and_rejects_symlink_parents() {
    let mut report = partial_report();
    let (inputs, _) = calibration_fixture_inputs();
    report
        .budget
        .reserve_terminal_summary(inputs.phase_limits().calibration().attempt_byte_cap())
        .unwrap();
    let root = PublicationRoot::new();
    let attempt = crate::cell_current::evidence::new_attempt(&root.0, "full").unwrap();
    assert!(report.publish(&attempt).is_err());
    assert!(!root.0.join("full/cases").exists());
    assert!(!root.0.join("full/summary.json").exists());
    assert!(report.publish(&attempt).is_err());
    assert!(attempt
        .write_new(std::path::Path::new("late.json"), b"{}")
        .is_err());

    let mut report = partial_report();
    report.budget = AttemptBudget::try_new(
        inputs
            .clone()
            .with_test_calibration_storage_limits(1, 1024 * 1024 * 1024)
            .phase_limits()
            .calibration(),
    )
    .unwrap();
    let attempt = crate::cell_current::evidence::new_attempt(&root.0, "tiny-artifact").unwrap();
    assert!(report.publish(&attempt).is_err());
    assert!(!root.0.join("tiny-artifact/cases").exists());
    assert!(attempt
        .write_new(std::path::Path::new("late.json"), b"{}")
        .is_err());

    let mut report = partial_report();
    let attempt = crate::cell_current::evidence::new_attempt(&root.0, "symlink").unwrap();
    let outside = root.0.join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.0.join("symlink/cases")).unwrap();
    assert!(report.publish(&attempt).is_err());
    assert_eq!(std::fs::read_dir(outside).unwrap().count(), 0);
    assert!(!root.0.join("symlink/summary.json").exists());
}

#[cfg(unix)]
#[test]
fn calibration_publication_binds_retained_native_artifacts_and_rejects_tampering() {
    for tampered in [false, true] {
        let root = PublicationRoot::new();
        let attempt =
            crate::cell_current::evidence::new_attempt(&root.0, "native-artifacts").unwrap();
        let path = std::path::Path::new("invocations/calibration/sample.stdout.txt");
        attempt.write_new(path, b"private stream").unwrap();
        let mut report = partial_report();
        report.bind_native_evidence(
            attempt.calibration_artifact_bindings().unwrap(),
            serde_json::json!({"synthetic":true}),
        );
        if tampered {
            std::fs::write(root.0.join("native-artifacts").join(path), b"changed").unwrap();
        }
        let result = report.publish(&attempt);
        assert_eq!(result.is_err(), tampered);
        let summary = root.0.join("native-artifacts/summary.json");
        assert_eq!(summary.exists(), !tampered);
        if !tampered {
            let summary: serde_json::Value =
                serde_json::from_slice(&std::fs::read(summary).unwrap()).unwrap();
            assert_eq!(
                summary["artifact_sha256"][path.to_str().unwrap()],
                digest(b"private stream")
            );
        }
    }
}

#[test]
fn missing_curve_retains_completed_references_and_marks_all_remaining_cases() {
    let (inputs, profile) = calibration_fixture_inputs();
    // One full condition, then a missing final-control trace in condition two.
    let mut runner = RecordingRunner {
        inputs: &inputs,
        profile: &profile,
        calls: Vec::new(),
        fault: Fault::Missing(17),
    };
    let report = calibrate(&inputs, &profile, &mut runner).unwrap();
    assert_eq!(runner.calls.len(), 17);
    assert!(report.model.is_none());
    assert_eq!(report.references.len(), 1);
    assert_eq!(report.cases[0].state, CalibrationCaseState::Validated);
    assert_eq!(report.cases[1].state, CalibrationCaseState::Invalid);
    assert!(report.cases[2..]
        .iter()
        .all(|row| row.state == CalibrationCaseState::NotRun));
    assert_eq!(report.cases.len(), 756);
    assert_eq!(report.invocations.len(), 6804);
    assert!(report.invocations[..16]
        .iter()
        .all(|row| matches!(row.state, CalibrationInvocationState::Returned { .. })));
    assert!(matches!(
        report.invocations[16].state,
        CalibrationInvocationState::Failed { .. }
    ));
    assert!(report.invocations[17..]
        .iter()
        .all(|row| matches!(row.state, CalibrationInvocationState::NotRun)));
    let failure = report.failure.unwrap();
    assert_eq!(failure.stage, CalibrationStage::Request);
    assert_eq!(
        failure.error,
        Error::Process("synthetic missing curve".into())
    );
}

#[test]
fn failed_controls_and_nonconvergent_references_prevent_freezing() {
    for (fault, expected_stage) in [
        (Fault::ControlMismatch, CalibrationStage::Controls),
        (Fault::RefinementMismatch, CalibrationStage::Refinement),
    ] {
        let (inputs, profile) = calibration_fixture_inputs();
        let mut runner = RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
            fault,
        };
        let report = calibrate(&inputs, &profile, &mut runner).unwrap();
        assert_eq!(runner.calls.len(), 9);
        assert!(report.model.is_none());
        assert!(report.references.is_empty());
        assert_eq!(report.failure.unwrap().stage, expected_stage);
        assert_eq!(report.cases[0].state, CalibrationCaseState::Invalid);
        assert!(report.cases[1..]
            .iter()
            .all(|row| row.state == CalibrationCaseState::NotRun));
    }
}

#[test]
fn foreign_responses_stop_dispatch_before_control_or_model_checks() {
    for fault in [Fault::WrongLevel(2), Fault::WrongCase(2)] {
        let (inputs, profile) = calibration_fixture_inputs();
        let mut runner = RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
            fault,
        };
        let report = calibrate(&inputs, &profile, &mut runner).unwrap();
        assert_eq!(runner.calls.len(), 2);
        assert_eq!(report.failure.unwrap().stage, CalibrationStage::Identity);
        assert!(report.model.is_none());
        assert!(report.references.is_empty());
        assert!(matches!(
            report.invocations[1].state,
            CalibrationInvocationState::Returned { .. }
        ));
        assert!(report.invocations[2..]
            .iter()
            .all(|row| matches!(row.state, CalibrationInvocationState::NotRun)));
    }
}

#[test]
fn exhausted_call_budget_stops_before_the_next_runner_request() {
    let (inputs, profile) = calibration_fixture_inputs();
    let inputs = inputs.with_test_calibration_limits(1, 600);
    let mut runner = RecordingRunner {
        inputs: &inputs,
        profile: &profile,
        calls: Vec::new(),
        fault: Fault::None,
    };
    let mut report = calibrate(&inputs, &profile, &mut runner).unwrap();
    assert_eq!(runner.calls.len(), 1);
    assert!(report.model.is_none());
    let failure = report.failure.as_ref().unwrap();
    assert_eq!(failure.stage, CalibrationStage::Request);
    assert_eq!(
        failure.error,
        Error::Process("native attempt reached its maximum child invocation count".into())
    );
    assert!(matches!(
        report.invocations[1].state,
        CalibrationInvocationState::Failed { .. }
    ));
    assert!(report.invocations[2..]
        .iter()
        .all(|row| matches!(row.state, CalibrationInvocationState::NotRun)));
    #[cfg(unix)]
    {
        let root = PublicationRoot::new();
        let attempt = crate::cell_current::evidence::new_attempt(&root.0, "budget-failed").unwrap();
        report.publish(&attempt).unwrap();
        assert!(report.budget.admit_launch().is_err());
        assert!(root.0.join("budget-failed/summary.json").is_file());
    }
}

#[test]
fn mismatched_input_profile_is_rejected_without_requesting_a_trace() {
    let (inputs, profile) = calibration_fixture_inputs();
    let other_inputs = crate::cell_current::inputs::test_manifest_for_events();
    let mut runner = RecordingRunner {
        inputs: &inputs,
        profile: &profile,
        calls: Vec::new(),
        fault: Fault::None,
    };
    assert!(calibrate(&other_inputs, &profile, &mut runner).is_err());
    assert!(runner.calls.is_empty());
}

#[cfg(unix)]
#[test]
fn calibration_failure_detail_is_bounded_utf8_and_kept_out_of_portable_records() {
    let mut report = partial_report();
    report.failure.as_mut().unwrap().error = Error::Process(format!(
        "private diagnostic /private/example: {}",
        "é".repeat(4096)
    ));
    let detail = report.failure_detail().unwrap();
    assert!(detail.starts_with("process error: private diagnostic /private/example:"));
    assert!(detail.len() <= 4096);
    assert!(detail.ends_with(" [truncated]"));
    let prepared = PreparedCalibration::new(&report, "private-detail").unwrap();
    let summary = std::str::from_utf8(prepared.summary()).unwrap();
    assert!(!summary.contains("private diagnostic"));
    assert!(!summary.contains("/private/example"));
    report.failure = None;
    assert!(report.failure_detail().is_none());
}

#[cfg(unix)]
#[test]
fn calibration_publication_labels_discontinuous_model_bytes_as_version_two() {
    let (_, _, model) = crate::cell_current::model::tests::discontinuous_fixture_model();
    let expected = model.bytes().to_vec();
    let expected_hash = model.sha256().clone();
    // Exercise the serializer with an already parsed synthetic v2 model; this
    // fixture is not a new native calibration or an acceptance result.
    let mut report = partial_report();
    report.model = Some(model);
    report.failure = None;
    let prepared = PreparedCalibration::new(&report, "model-v2").unwrap();
    let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
    assert_eq!(
        summary["library"]["encoding"],
        "ordered_concatenation_of_model_v2_bytes"
    );
    let joined: Vec<u8> = summary["library"]["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|chunk| prepared.artifacts()[chunk["path"].as_str().unwrap()].clone())
        .collect();
    assert_eq!(joined, expected);
    assert_eq!(digest(&joined), expected_hash.as_str());
    assert_eq!(summary["library"]["sha256"], expected_hash.as_str());
}

#[test]
fn parallel_hard_failure_keeps_trigger_in_either_order_and_prior_numerical_errors() {
    struct Driver {
        trigger: usize,
        prior_numerical: bool,
    }
    impl CalibrationDriver for Driver {
        fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
            unreachable!()
        }
        fn reference_batch(
            &mut self,
            requests: &[CalibrationRequest<'_>],
            budget: &mut AttemptBudget,
        ) -> Vec<CalibrationResponse> {
            let count = if self.prior_numerical { 4 } else { 2 };
            requests
                .iter()
                .take(count)
                .enumerate()
                .map(|(i, _)| {
                    budget.admit_launch().unwrap();
                    let numerical = self.prior_numerical && i < 2;
                    let trigger = !numerical && i % 2 == self.trigger;
                    CalibrationResponse {
                        result: Err(if numerical {
                            Error::Trace("earlier numerical failure".into())
                        } else {
                            Error::Process(
                                if trigger {
                                    "original simulator failure"
                                } else {
                                    "cancelled peer without raw output"
                                }
                                .into(),
                            )
                        }),
                        numerical_evidence: numerical
                            .then_some(serde_json::json!({"synthetic":true})),
                        initiated_cancellation: trigger,
                        reused_from: None,
                    }
                })
                .collect()
        }
    }
    let (inputs, profile) = calibration_fixture_inputs();
    for trigger in 0..2 {
        for prior_numerical in [false, true] {
            let report = calibrate_mode(
                &inputs,
                &profile,
                AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
                &mut Driver {
                    trigger,
                    prior_numerical,
                },
                true,
            )
            .unwrap();
            assert_eq!(
                report.failure_detail().unwrap(),
                "process error: original simulator failure"
            );
            assert!(!report.is_candidate());
            assert!(report.budget.is_poisoned());
            assert_eq!(
                report.budget.launch_count(),
                if prior_numerical { 4 } else { 2 }
            );
            assert_eq!(
                report.cases.iter().map(|c| c.failures.len()).sum::<usize>(),
                if prior_numerical { 2 } else { 0 }
            );
            let prepared = PreparedCalibration::new(&report, "trigger-retention").unwrap();
            let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
            let ordinal = trigger * 9 + usize::from(prior_numerical);
            assert_eq!(
                summary["invocations"][ordinal]["state"]["initiated_cancellation"],
                true
            );
            let peer = (1 - trigger) * 9 + usize::from(prior_numerical);
            assert_eq!(
                summary["invocations"][peer]["state"]["initiated_cancellation"],
                false
            );
            assert!(!String::from_utf8(prepared.summary().to_vec())
                .unwrap()
                .contains("original simulator failure"));
        }
    }
}

fn fine_grid_fixture_inputs() -> (InputManifest, ReferenceProfile) {
    use crate::cell_current::types::CalibrationGrid;
    // Sixths of [1, 2.5] are exact binary fractions, as the fixture's exact
    // endpoint arithmetic requires; native traces derive both sides identically.
    let inputs = crate::cell_current::inputs::test_manifest_for_model_axis_range(1.0, 2.5)
        .with_calibration_grid(CalibrationGrid::UniformSixths7x7)
        .with_test_calibration_limits(37_044, 600)
        .with_test_calibration_storage_limits(1024 * 1024, 16 * 1024 * 1024 * 1024);
    let profile = crate::cell_current::model::tests::affine_fixture_profile(&inputs);
    (inputs, profile)
}

#[test]
fn fine_grid_calibration_requests_37044_distinct_calls_and_builds_a_quantile_candidate() {
    use crate::cell_current::types::CalibrationGrid;
    let (inputs, profile) = fine_grid_fixture_inputs();
    let mut runner = RecordingRunner {
        inputs: &inputs,
        profile: &profile,
        calls: Vec::new(),
        fault: Fault::None,
    };
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut SoftwareDriver(&mut runner),
        true,
    )
    .unwrap();
    assert!(report.is_candidate(), "{:?}", report.failure);
    assert_eq!(runner.calls.len(), 37_044);
    assert_eq!(runner.calls.iter().collect::<BTreeSet<_>>().len(), 37_044);
    let expected = events::invocation_inventory_for_grid(
        InvocationPhase::Calibration,
        CalibrationGrid::UniformSixths7x7,
    )
    .unwrap();
    assert_eq!(
        report
            .invocations
            .iter()
            .map(|row| &row.key)
            .collect::<Vec<_>>(),
        expected.keys().iter().collect::<Vec<_>>()
    );
    assert_eq!(report.cases.len(), 4_116);
    assert_eq!(report.references.len(), 4_116);
    let model = report.model.clone().unwrap();
    assert_eq!(model.format_version(), 3);
    assert_eq!(
        &Model::parse(model.bytes(), model.sha256(), &inputs, &profile).unwrap(),
        &model
    );
    // Every stored node is returned exactly; held-out coordinates interpolate.
    let calibration = events::cases(&inputs, CaseKind::Calibration).unwrap();
    for (case, reference) in calibration.iter().zip(&report.references) {
        let prediction = model.predict(case).unwrap();
        let row = reference.model_row(&profile).unwrap();
        assert_eq!(prediction.supply_current_a(), row.supply_current());
        assert_eq!(prediction.endpoints(), row.endpoints());
    }
    for case in events::cases(&inputs, CaseKind::HeldOut).unwrap() {
        assert!(model.predict(&case).is_ok());
    }
    // A legacy manifest cannot read the 7 x 7 model.
    let (legacy_inputs, _) = model_fixture_inputs();
    let legacy_profile = crate::cell_current::model::tests::affine_fixture_profile(&legacy_inputs);
    assert!(Model::parse(
        model.bytes(),
        model.sha256(),
        &legacy_inputs,
        &legacy_profile
    )
    .is_err());

    #[cfg(unix)]
    {
        let root = PublicationRoot::new();
        let attempt = crate::cell_current::evidence::new_attempt(&root.0, "fine").unwrap();
        let summary_hash = report.publish(&attempt).unwrap();
        let bytes = std::fs::read(root.0.join("fine/summary.json")).unwrap();
        assert_eq!(digest(&bytes), summary_hash.as_str());
        let summary: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(summary["outcome"], "candidate");
        assert_eq!(summary["cases"].as_array().unwrap().len(), 4_116);
        assert_eq!(summary["invocations"].as_array().unwrap().len(), 37_044);
        assert_eq!(
            summary["library"]["encoding"],
            "ordered_concatenation_of_model_v3_bytes"
        );
        assert!(bytes.len() <= crate::cell_current::evidence::FINE_GRID_CALIBRATION_SUMMARY_BYTES);
    }
}

#[test]
fn fine_grid_all_numerical_failures_fit_the_fine_summary_cap() {
    struct NumericalDriver;
    impl CalibrationDriver for NumericalDriver {
        fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
            unreachable!()
        }
        fn reference_batch(
            &mut self,
            requests: &[CalibrationRequest<'_>],
            budget: &mut AttemptBudget,
        ) -> Vec<CalibrationResponse> {
            requests.iter().map(|request| {
                budget.admit_launch().unwrap();
                CalibrationResponse {
                    result: Err(Error::Trace("synthetic unsettled waveform".into())),
                    initiated_cancellation: false,
                    numerical_evidence: Some(serde_json::json!({"ordinal": request.ordinal, "bounded_provenance": "x".repeat(5000)})),
                    reused_from: None,
                }
            }).collect()
        }
    }
    let (inputs, profile) = fine_grid_fixture_inputs();
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut NumericalDriver,
        true,
    )
    .unwrap();
    assert_eq!(report.budget.launch_count(), 37_044);
    assert!(!report.is_candidate());
    for ordinal in 0..37_044 {
        for suffix in ["stdout.txt", "stderr.txt", "trace-failure.json"] {
            // Longer than the longest canonical path, as in the 3 x 3 bound.
            report.native_artifacts.insert(format!("invocations/calibration/{ordinal:05}-event-83-calibration_initial_control-slew-6-load-6/level-2.{suffix}"), Sha256::try_new("a".repeat(64), "synthetic artifact").unwrap());
        }
    }
    let prepared = PreparedCalibration::new(&report, "all-numerical").unwrap();
    let length = prepared.summary().len();
    assert!(length > crate::cell_current::evidence::MAX_SUMMARY_BYTES);
    assert!(length < crate::cell_current::evidence::FINE_GRID_CALIBRATION_SUMMARY_BYTES);
}

/// Marks a request as reused when an earlier request had the same rendered
/// deck; only first occurrences admit a launch, as in the pooled coordinator.
struct ReusingDriver<'a> {
    runner: RecordingRunner<'a>,
    first_ordinal_by_deck: std::collections::HashMap<String, usize>,
    window_sizes: Vec<usize>,
    reuse_in_pairs: bool,
}

impl CalibrationDriver for ReusingDriver<'_> {
    fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
        unreachable!()
    }
    fn reference_batch(
        &mut self,
        requests: &[CalibrationRequest<'_>],
        budget: &mut AttemptBudget,
    ) -> Vec<CalibrationResponse> {
        self.window_sizes.push(requests.len());
        requests
            .iter()
            .map(|request| {
                let deck = render_checked_deck(
                    self.runner.inputs,
                    self.runner.profile,
                    request.case,
                    request.level,
                )
                .unwrap()
                .into_invocation()
                .deck_sha256()
                .as_str()
                .to_owned();
                let reused_from = match self.first_ordinal_by_deck.get(&deck) {
                    Some(&first) if self.reuse_in_pairs || first != request.ordinal => Some(first),
                    _ => {
                        budget.admit_launch().unwrap();
                        self.first_ordinal_by_deck.insert(deck, request.ordinal);
                        None
                    }
                };
                CalibrationResponse {
                    result: self.runner.reference(request.case, request.level),
                    initiated_cancellation: false,
                    numerical_evidence: None,
                    reused_from,
                }
            })
            .collect()
    }
}

#[test]
fn pooled_collection_uses_windows_counts_only_launched_calls_and_records_reuse() {
    let (inputs, profile) = fine_grid_fixture_inputs();
    let mut driver = ReusingDriver {
        runner: RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
            fault: Fault::None,
        },
        first_ordinal_by_deck: Default::default(),
        window_sizes: Vec::new(),
        reuse_in_pairs: false,
    };
    let report = calibrate_with_execution(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
        true,
    )
    .unwrap();
    assert!(report.is_candidate(), "{:?}", report.failure);
    // 4,116 conditions in windows of eight: 514 full windows and one of four.
    assert_eq!(driver.window_sizes.len(), 515);
    assert!(driver.window_sizes[..514].iter().all(|&n| n == 72));
    assert_eq!(driver.window_sizes[514], 36);
    let unique = driver.first_ordinal_by_deck.len();
    assert!(unique < 37_044);
    assert_eq!(report.budget.launch_count() as usize, unique);
    assert_eq!(report.reused_invocation_count(), 37_044 - unique);
    for row in &report.invocations {
        let CalibrationInvocationState::Returned {
            reused_from_ordinal,
            ..
        } = &row.state
        else {
            panic!("every call returns");
        };
        if let Some(source) = reused_from_ordinal {
            assert!(matches!(
                report.invocations[*source].state,
                CalibrationInvocationState::Returned {
                    reused_from_ordinal: None,
                    ..
                }
            ));
        }
    }
    let prepared = PreparedCalibration::new(&report, "pooled").unwrap();
    let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
    let reused = summary["invocations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["state"].get("reused_from_ordinal").is_some())
        .count();
    assert_eq!(reused, 37_044 - unique);

    // The pair protocol never accepts a reused response.
    let (inputs, profile) = calibration_fixture_inputs();
    let mut driver = ReusingDriver {
        runner: RecordingRunner {
            inputs: &inputs,
            profile: &profile,
            calls: Vec::new(),
            fault: Fault::None,
        },
        first_ordinal_by_deck: Default::default(),
        window_sizes: Vec::new(),
        reuse_in_pairs: true,
    };
    let report = calibrate_with_execution(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
        false,
    )
    .unwrap();
    assert!(!report.is_candidate());
    assert!(driver.window_sizes.iter().all(|&n| n == 18));
    assert!(report
        .failure_detail()
        .unwrap()
        .contains("pair driver returned a reused response"));
}

/// Pooled collection with a retirement hook, as the uneven calibration uses.
struct RetiringDriver<'a> {
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    numerical_condition: usize,
    fail_retirement_at: Option<usize>,
    retired: Vec<(usize, Vec<InvocationKey>)>,
}

impl CalibrationDriver for RetiringDriver<'_> {
    fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
        unreachable!()
    }
    fn reference_batch(
        &mut self,
        requests: &[CalibrationRequest<'_>],
        budget: &mut AttemptBudget,
    ) -> Vec<CalibrationResponse> {
        requests
            .iter()
            .map(|request| {
                budget.admit_launch().unwrap();
                let numerical = request.ordinal / 9 == self.numerical_condition;
                CalibrationResponse {
                    result: if numerical {
                        Err(Error::Trace("synthetic unsettled waveform".into()))
                    } else {
                        Ok(calibration_fixture_trace(
                            self.inputs,
                            self.profile,
                            request.case,
                            request.level as u8,
                            request.ordinal + 1,
                            0.0,
                        ))
                    },
                    numerical_evidence: numerical.then(|| serde_json::json!({"synthetic": true})),
                    initiated_cancellation: false,
                    reused_from: None,
                }
            })
            .collect()
    }
    fn retire_validated_condition(
        &mut self,
        condition: usize,
        reference: &PreparedModelReference,
        invocations: &[CalibrationInvocationRecord],
        _: &mut AttemptBudget,
    ) -> Result<()> {
        assert_eq!(reference.case_id(), &invocations[0].key_case_id());
        self.retired.push((
            condition,
            invocations.iter().map(|row| row.key.clone()).collect(),
        ));
        if self.fail_retirement_at == Some(condition) {
            return Err(Error::Evidence("synthetic retirement failure".into()));
        }
        Ok(())
    }
}

impl CalibrationInvocationRecord {
    fn key_case_id(&self) -> CaseId {
        CaseId::try_new(
            self.key.event(),
            self.key.kind(),
            self.key.slew_index(),
            self.key.load_index(),
        )
        .unwrap()
    }
}

#[test]
fn each_validated_condition_is_retired_once_in_order_and_failures_finish_the_run() {
    let (inputs, profile) = calibration_fixture_inputs();
    let mut driver = RetiringDriver {
        inputs: &inputs,
        profile: &profile,
        numerical_condition: 3,
        fail_retirement_at: None,
        retired: Vec::new(),
    };
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
    )
    .unwrap();
    let keys = events::invocation_inventory(InvocationPhase::Calibration).unwrap();
    let expected: Vec<_> = (0..756)
        .filter(|condition| *condition != 3)
        .map(|condition| {
            (
                condition,
                keys.keys()[condition * 9..condition * 9 + 9].to_vec(),
            )
        })
        .collect();
    assert_eq!(driver.retired, expected);
    assert_eq!(report.cases[3].state, CalibrationCaseState::Invalid);
    assert!(report.model.is_none() && !report.budget.is_poisoned());
    // Only a failure-recording run finishes with failures instead of blocking.
    assert!(!report.is_finished_with_failures());
    let summary = |report: &CalibrationReport| -> serde_json::Value {
        serde_json::from_slice(
            PreparedCalibration::new(report, "retiring")
                .unwrap()
                .summary(),
        )
        .unwrap()
    };
    assert_eq!(summary(&report)["outcome"], "blocked");
    report.record_failures();
    assert!(report.is_finished_with_failures());
    assert_eq!(summary(&report)["outcome"], "finished_with_failures");

    // A retirement error is a hard stop: later windows never run.
    let mut driver = RetiringDriver {
        inputs: &inputs,
        profile: &profile,
        numerical_condition: 3,
        fail_retirement_at: Some(5),
        retired: Vec::new(),
    };
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
    )
    .unwrap();
    report.record_failures();
    assert_eq!(driver.retired.last().unwrap().0, 5);
    assert!(driver.retired.iter().all(|(condition, _)| *condition <= 5));
    assert!(report.budget.is_poisoned() && !report.is_finished_with_failures());
    assert_eq!(summary(&report)["outcome"], "blocked");
    assert_eq!(
        report.failure_detail().unwrap(),
        "evidence error: synthetic retirement failure"
    );
}

#[test]
fn every_uneven_grid_call_failing_still_fits_its_summary_cap_and_finishes() {
    struct NumericalDriver;
    impl CalibrationDriver for NumericalDriver {
        fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
            unreachable!()
        }
        fn reference_batch(
            &mut self,
            requests: &[CalibrationRequest<'_>],
            budget: &mut AttemptBudget,
        ) -> Vec<CalibrationResponse> {
            requests
                .iter()
                .map(|request| {
                    budget.admit_launch().unwrap();
                    CalibrationResponse {
                        result: Err(Error::Process("synthetic child timeout".into())),
                        initiated_cancellation: false,
                        numerical_evidence: Some(serde_json::json!({
                            "kind": "child_timeout",
                            "ordinal": request.ordinal,
                            "deck_sha256": "d".repeat(64),
                        })),
                        reused_from: None,
                    }
                })
                .collect()
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    let inputs =
        crate::cell_current::parse_inputs(&read("input-manifest-r2-calibration-uneven-grid.json"))
            .unwrap();
    let base_inputs =
        crate::cell_current::parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json"))
            .unwrap();
    let base = crate::cell_current::parse_profile(
        &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let profile = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut NumericalDriver,
        true,
    )
    .unwrap();
    assert_eq!(report.budget.launch_count(), 102_762);
    report.record_failures();
    assert!(report.is_finished_with_failures());
    let synthetic = Sha256::try_new("a".repeat(64), "synthetic artifact").unwrap();
    for ordinal in 0..102_762 {
        // Longer than any canonical path: every call keeps its proof and two
        // streams, and each validated condition would add a row and removals.
        for suffix in ["stdout.txt", "stderr.txt", "trace-failure.json"] {
            report.native_artifacts.insert(
                format!("invocations/calibration/{ordinal:06}-event-83-calibration_initial_control-slew-10-load-11/level-2.{suffix}"),
                synthetic.clone(),
            );
        }
    }
    for condition in 0..11_418 {
        report.native_artifacts.insert(
            format!("rows/condition-{condition:05}.bin"),
            synthetic.clone(),
        );
        for level in 0..3 {
            report.native_artifacts.insert(
                format!("raw-removals/call-{:06}.json", condition * 9 + level),
                synthetic.clone(),
            );
        }
    }
    let prepared = PreparedCalibration::new(&report, "uneven-all-numerical").unwrap();
    let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
    assert_eq!(summary["outcome"], "finished_with_failures");
    assert!(
        prepared.summary().len()
            < crate::cell_current::evidence::UNEVEN_GRID_CALIBRATION_SUMMARY_BYTES,
        "{} bytes",
        prepared.summary().len()
    );
}

#[test]
fn library_chunks_fit_the_attempt_artifact_cap_and_rejoin_exactly() {
    let (_, _, model) = crate::cell_current::model::tests::discontinuous_fixture_model();
    let expected = model.bytes().to_vec();
    assert!(expected.len() > 4 * 256 * 1024);
    let (inputs, _) = calibration_fixture_inputs();
    for cap in [256 * 1024_u64, 1024 * 1024] {
        let limits = inputs
            .clone()
            .with_test_calibration_storage_limits(cap, 64 * 1024 * 1024 * 1024)
            .phase_limits()
            .calibration()
            .clone();
        let mut report = partial_report();
        report.model = Some(model.clone());
        report.failure = None;
        report.budget = AttemptBudget::try_new(&limits).unwrap();
        report
            .budget
            .enable_calibration_storage(crate::cell_current::types::CalibrationGrid::Legacy3x3)
            .unwrap();
        let prepared = PreparedCalibration::new(&report, "chunked").unwrap();
        let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
        let chunks = summary["library"]["chunks"].as_array().unwrap();
        assert_eq!(chunks.len(), expected.len().div_ceil(cap as usize));
        let joined: Vec<u8> = chunks
            .iter()
            .flat_map(|chunk| {
                let bytes = &prepared.artifacts()[chunk["path"].as_str().unwrap()];
                assert!(bytes.len() as u64 <= cap);
                bytes.clone()
            })
            .collect();
        assert_eq!(joined, expected);
        // The prepaid publication accepts every chunk under this cap.
        report
            .budget
            .reserve_calibration_publication(&prepared)
            .unwrap();
    }
}

fn uneven_fixture_inputs_and_profile() -> (InputManifest, ReferenceProfile) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    let inputs =
        crate::cell_current::parse_inputs(&read("input-manifest-r2-calibration-uneven-grid.json"))
            .unwrap();
    let base_inputs =
        crate::cell_current::parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json"))
            .unwrap();
    let base = crate::cell_current::parse_profile(
        &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let profile = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    (inputs, profile)
}

// The probe's requests are pilot kinds in design order. Failures are recorded
// and the run finishes, within the summary cap, without a model.
#[test]
fn an_interior_probe_rung_requests_its_pilot_kinds_in_design_order() {
    use crate::cell_current::types::UnevenRerun;
    struct NumericalDriver;
    impl CalibrationDriver for NumericalDriver {
        fn reference(&mut self, _: &Case, _: usize, _: &mut AttemptBudget) -> Result<Trace> {
            unreachable!()
        }
        fn reference_batch(
            &mut self,
            requests: &[CalibrationRequest<'_>],
            budget: &mut AttemptBudget,
        ) -> Vec<CalibrationResponse> {
            requests
                .iter()
                .map(|request| {
                    budget.admit_launch().unwrap();
                    CalibrationResponse {
                        result: Err(Error::Trace("synthetic unsettled waveform".into())),
                        initiated_cancellation: false,
                        numerical_evidence: Some(serde_json::json!({"ordinal": request.ordinal})),
                        reused_from: None,
                    }
                })
                .collect()
        }
    }
    let (inputs, profile) = uneven_fixture_inputs_and_profile();
    let conditions: Vec<_> = events::interior_probe_cases(&inputs, CaseKind::Pilot)
        .unwrap()
        .iter()
        .map(|case| {
            let id = case.id();
            (id.event().get(), id.slew_index(), id.load_index())
        })
        .collect();
    let profile = profile.with_test_uneven_rerun(UnevenRerun {
        rung: crate::cell_current::uneven_rerun::INTERIOR_PROBE_RUNGS[0],
        conditions: conditions.clone(),
    });
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut NumericalDriver,
        true,
    )
    .unwrap();
    assert_eq!(report.budget.launch_count(), 18_630);
    assert_eq!(
        report
            .invocations
            .iter()
            .map(|row| row.key.clone())
            .collect::<Vec<_>>(),
        events::interior_probe_invocation_keys(&inputs).unwrap()
    );
    assert_eq!(report.invalid_conditions(), conditions);
    assert!(report.model.is_none());
    report.record_failures();
    assert!(report.is_finished_with_failures());
    let prepared = PreparedCalibration::new(&report, "probe-all-numerical").unwrap();
    let summary: serde_json::Value = serde_json::from_slice(prepared.summary()).unwrap();
    assert_eq!(summary["outcome"], "finished_with_failures");
    // The grader reads this kind from each case record.
    assert_eq!(summary["cases"][0]["case_id"]["kind"], "pilot");

    // Both closer pilots select their own conditions the same way.
    for design in [events::closer_slew_cases, events::closer_load_cases] {
        let conditions: Vec<_> = design(&inputs, CaseKind::Pilot)
            .unwrap()
            .iter()
            .step_by(5_000)
            .map(|case| {
                let id = case.id();
                (id.event().get(), id.slew_index(), id.load_index())
            })
            .collect();
        assert!(conditions.len() > 1);
        let (inputs, base) = uneven_fixture_inputs_and_profile();
        let profile = base.with_test_uneven_rerun(UnevenRerun {
            rung: crate::cell_current::uneven_rerun::INTERIOR_PROBE_RUNGS[0],
            conditions: conditions.clone(),
        });
        let report = calibrate_mode(
            &inputs,
            &profile,
            AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
            &mut NumericalDriver,
            true,
        )
        .unwrap();
        assert_eq!(report.budget.launch_count() as usize, 9 * conditions.len());
        assert_eq!(report.invalid_conditions(), conditions);
    }
}

#[test]
fn a_rerun_rung_collects_only_its_conditions_and_names_rows_by_full_grid_index() {
    use crate::cell_current::types::UnevenRerun;
    let (inputs, profile) = calibration_fixture_inputs();
    let conditions = vec![(0, 0, 1), (5, 2, 2), (83, 1, 0)];
    let profile = profile.with_test_uneven_rerun(UnevenRerun {
        rung: crate::cell_current::uneven_rerun::RUNGS[0],
        conditions: conditions.clone(),
    });
    let all = events::cases(&inputs, CaseKind::Calibration).unwrap();
    let canonical: Vec<usize> = conditions
        .iter()
        .map(|(event, slew, load)| {
            all.iter()
                .position(|case| {
                    (
                        case.id().event().get(),
                        case.id().slew_index(),
                        case.id().load_index(),
                    ) == (*event, *slew, *load)
                })
                .unwrap()
        })
        .collect();
    let keys = events::invocation_inventory(InvocationPhase::Calibration).unwrap();
    let summary = |report: &CalibrationReport| -> serde_json::Value {
        serde_json::from_slice(PreparedCalibration::new(report, "rerun").unwrap().summary())
            .unwrap()
    };
    // The second listed condition fails; the others validate and are retired
    // under their full-grid indices.
    let mut driver = RetiringDriver {
        inputs: &inputs,
        profile: &profile,
        numerical_condition: 1,
        fail_retirement_at: None,
        retired: Vec::new(),
    };
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
    )
    .unwrap();
    assert_eq!(report.budget.launch_count(), 27);
    assert_eq!(report.cases.len(), 3);
    let expected_keys: Vec<_> = canonical
        .iter()
        .flat_map(|index| keys.keys()[index * 9..index * 9 + 9].to_vec())
        .collect();
    assert_eq!(
        report
            .invocations
            .iter()
            .map(|row| row.key.clone())
            .collect::<Vec<_>>(),
        expected_keys
    );
    assert_eq!(
        driver.retired,
        [0, 2]
            .into_iter()
            .map(|local| (
                canonical[local],
                expected_keys[local * 9..local * 9 + 9].to_vec()
            ))
            .collect::<Vec<_>>()
    );
    report.record_failures();
    assert!(report.model.is_none() && report.is_finished_with_failures());
    assert!(!report.is_rerun_complete() && !report.is_candidate());
    assert_eq!(report.invalid_conditions(), vec![(5, 2, 2)]);
    assert_eq!(summary(&report)["outcome"], "finished_with_failures");

    // Every listed condition validated: complete, with rows and no model.
    let mut driver = RetiringDriver {
        inputs: &inputs,
        profile: &profile,
        numerical_condition: usize::MAX,
        fail_retirement_at: None,
        retired: Vec::new(),
    };
    let mut report = calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
    )
    .unwrap();
    assert_eq!(driver.retired.len(), 3);
    assert!(
        !report.is_rerun_complete(),
        "only a failure-recording run completes"
    );
    report.record_failures();
    assert!(report.is_rerun_complete() && report.model.is_none());
    assert!(!report.is_finished_with_failures() && report.invalid_conditions().is_empty());
    assert_eq!(summary(&report)["outcome"], "complete");

    // A rerun needs pooled collection.
    assert!(calibrate_mode(
        &inputs,
        &profile,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        false,
    )
    .is_err());
    // A listed condition outside the grid is refused before any request.
    let bad = calibration_fixture_inputs()
        .1
        .with_test_uneven_rerun(UnevenRerun {
            rung: crate::cell_current::uneven_rerun::RUNGS[0],
            conditions: vec![(0, 0, 1), (0, 9, 9)],
        });
    let mut driver = RetiringDriver {
        inputs: &inputs,
        profile: &bad,
        numerical_condition: usize::MAX,
        fail_retirement_at: None,
        retired: Vec::new(),
    };
    assert!(calibrate_mode(
        &inputs,
        &bad,
        AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap(),
        &mut driver,
        true,
    )
    .is_err());
    assert!(driver.retired.is_empty());
}
