use super::*;
use crate::cell_current::{
    evidence::new_attempt,
    model::tests::{
        acceptance_fixture_model, acceptance_fixture_trace, discontinuous_fixture_model,
    },
    types::{AcceptanceMetricLimits, NoiseThresholdEquality, RefinementTimingBounds},
};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    fs,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        OnceLock,
    },
};

fn fixture() -> &'static (InputManifest, ReferenceProfile, Model) {
    static FIXTURE: OnceLock<(InputManifest, ReferenceProfile, Model)> = OnceLock::new();
    FIXTURE.get_or_init(acceptance_fixture_model)
}

struct Root(PathBuf);
impl Root {
    fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "powerscope-acceptance-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn digest(seed: &str) -> Sha256 {
    hash(seed.as_bytes()).unwrap()
}

fn contract(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    model: &Model,
) -> AcceptanceContract {
    AcceptanceContract::try_new(
        inputs.original_bytes_sha256().clone(),
        profile.profile_sha256().clone(),
        model.sha256().clone(),
        model.source_sha256().clone(),
        inputs.ngspice().executable_sha256().clone(),
        AcceptanceMetricLimits::try_new(
            0.1, 0.1, 1e-3, 1e-3, 0.1, 0.1, 0.1, 0.1, 1e-3, 0.1, 1.0, 1.0, 1.0,
        )
        .unwrap(),
        RefinementTimingBounds::try_new(
            profile.level(1).unwrap().maximum_timestep_s(),
            profile.level(2).unwrap().maximum_timestep_s(),
        )
        .unwrap(),
        1e-6,
        1e-6,
        profile.signal_floors().charge_floor_c(),
        10.0,
        NoiseThresholdEquality::AtThresholdIsQuiescent,
    )
    .unwrap()
}

struct Check {
    value: Rc<RefCell<AcceptanceIdentity>>,
    calls: usize,
    change_on: Option<usize>,
}
impl AcceptanceIdentityCheck for Check {
    fn measure(&mut self) -> Result<AcceptanceIdentity> {
        self.calls += 1;
        if self.change_on == Some(self.calls) {
            self.value.borrow_mut().executable = digest("changed executable");
        }
        Ok(self.value.borrow().clone())
    }
}

fn approval(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    model: &Model,
    contract: &AcceptanceContract,
) -> (AcceptanceApproval, Check) {
    let identity = AcceptanceIdentity {
        reviewed_source: MeasuredSourceRevision::try_new("1".repeat(40)).unwrap(),
        build_inputs: digest("synthetic build inputs"),
        executable: digest("synthetic executable"),
        inputs: inputs.original_bytes_sha256().clone(),
        profile: profile.profile_sha256().clone(),
        model: model.sha256().clone(),
        tool: inputs.ngspice().executable_sha256().clone(),
        contract: hash(&encode(contract).unwrap()).unwrap(),
        review_record: digest("synthetic review"),
        user_record: digest("synthetic user approval"),
    };
    let check = Check {
        value: Rc::new(RefCell::new(identity.clone())),
        calls: 0,
        change_on: None,
    };
    (
        AcceptanceApproval {
            contract_sha256: hash(&encode(contract).unwrap()).unwrap(),
            identity,
            expected_cases: events::cases(inputs, CaseKind::HeldOut)
                .unwrap()
                .iter()
                .map(|case| case.id().clone())
                .collect(),
            label: "synthetic".into(),
            review_record: digest("synthetic review"),
            user_record: digest("synthetic user approval"),
        },
        check,
    )
}

#[derive(Clone, Copy)]
enum Fault {
    None,
    Process(usize),
    WrongLevel,
    WrongCase,
    Control,
    ModelError,
    ChangeIdentity,
    ChangePrediction,
    ChangeIndex,
}

struct Runner<'a> {
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    directory: PathBuf,
    calls: Vec<(CaseId, usize)>,
    fault: Fault,
    identity: Rc<RefCell<AcceptanceIdentity>>,
}

impl ReferenceRunner for Runner<'_> {
    fn reference(&mut self, case: &Case, level: usize) -> Result<Trace> {
        if self.calls.is_empty() {
            // Inspect the real files at the first dispatch, not a flag asserted
            // by the coordinator. Every index entry must already be durable.
            let index: serde_json::Value =
                serde_json::from_slice(&fs::read(self.directory.join(INDEX_PATH)).unwrap())
                    .unwrap();
            let entries = index["predictions"].as_array().unwrap();
            assert_eq!(entries.len(), 336);
            for entry in entries {
                let bytes = fs::read(self.directory.join(entry["path"].as_str().unwrap())).unwrap();
                assert_eq!(
                    hash(&bytes).unwrap().as_str(),
                    entry["sha256"].as_str().unwrap()
                );
            }
        }
        self.calls.push((case.id().clone(), level));
        if matches!(self.fault, Fault::Process(call) if call == self.calls.len()) {
            return Err(Error::Process(
                "synthetic interruption /private/unportable-path".into(),
            ));
        }
        if self.calls.len() == 1 {
            match self.fault {
                Fault::ChangeIdentity => self.identity.borrow_mut().tool = digest("changed tool"),
                Fault::ChangePrediction => {
                    fs::write(self.directory.join(prediction_path(0)), b"changed").unwrap()
                }
                Fault::ChangeIndex => {
                    fs::write(self.directory.join(INDEX_PATH), b"changed").unwrap()
                }
                _ => {}
            }
        }
        let other;
        let selected = if matches!(self.fault, Fault::WrongCase) {
            other = events::cases(self.inputs, case.id().kind()).unwrap()[1].clone();
            &other
        } else {
            case
        };
        let offset = match self.fault {
            Fault::Control
                if case.id().kind() == CaseKind::HeldOutFinalControl
                    && case.id().event().get() == 0 =>
            {
                0.01
            }
            Fault::ModelError
                if case.id().kind() == CaseKind::HeldOut
                    && case.id().event().get() == 0
                    && case.id().slew_index() == 0
                    && case.id().load_index() == 0 =>
            {
                0.01
            }
            _ => 0.0,
        };
        let level = if matches!(self.fault, Fault::WrongLevel) {
            (level + 1) % 3
        } else {
            level
        };
        Ok(acceptance_fixture_trace(
            self.inputs,
            self.profile,
            selected,
            level as u8,
            self.calls.len(),
            offset,
        ))
    }
}

fn runner<'a>(
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    root: &Root,
    check: &Check,
    fault: Fault,
) -> Runner<'a> {
    Runner {
        inputs,
        profile,
        directory: root.0.join("synthetic"),
        calls: Vec::new(),
        fault,
        identity: Rc::clone(&check.value),
    }
}

#[test]
fn complete_inventory_saves_predictions_first_and_publishes_exactly_3024_calls() {
    let (inputs, profile, model) = fixture();
    let contract = contract(inputs, profile, model);
    let (approval, mut check) = approval(inputs, profile, model, &contract);
    let root = Root::new();
    let approved = authorize(
        &contract,
        Some(&approval),
        inputs,
        profile,
        model,
        &mut check,
    )
    .unwrap();
    let session = predict_all(
        approved,
        new_attempt(&root.0, "synthetic").unwrap(),
        &mut check,
    )
    .unwrap();
    let mut runner = runner(inputs, profile, &root, &check, Fault::None);
    let report = accept(session, &mut runner, &mut check).unwrap();
    assert_eq!(report.outcome(), Outcome::Pass);
    assert_eq!(report.exit_code(), 0);
    assert_eq!(report.cases.len(), 336);
    assert_eq!(runner.calls.len(), 3024);
    assert_eq!(runner.calls.iter().collect::<BTreeSet<_>>().len(), 3024);
    assert_eq!(
        runner
            .calls
            .iter()
            .filter(|(id, _)| id.kind() == CaseKind::HeldOut)
            .count(),
        1008
    );
    assert_eq!(
        runner
            .calls
            .iter()
            .filter(|(id, _)| id.kind() == CaseKind::HeldOutInitialControl)
            .count(),
        1008
    );
    assert_eq!(
        runner
            .calls
            .iter()
            .filter(|(id, _)| id.kind() == CaseKind::HeldOutFinalControl)
            .count(),
        1008
    );
    assert_eq!(
        report
            .invocations
            .iter()
            .map(|r| &r.key)
            .collect::<Vec<_>>(),
        events::invocation_inventory(InvocationPhase::Acceptance)
            .unwrap()
            .keys()
            .iter()
            .collect::<Vec<_>>()
    );
    let bytes = fs::read(root.0.join("synthetic/summary.json")).unwrap();
    assert_eq!(hash(&bytes).unwrap(), report.summary_sha256);
    let summary: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(summary["accuracy_claim"], "not_evaluated");
    for (path, expected) in summary["artifacts"].as_object().unwrap() {
        let bytes = fs::read(root.0.join("synthetic").join(path)).unwrap();
        assert_eq!(hash(&bytes).unwrap().as_str(), expected.as_str().unwrap());
    }
    let first: serde_json::Value =
        serde_json::from_slice(&fs::read(root.0.join("synthetic/cases/case-0000.json")).unwrap())
            .unwrap();
    assert_eq!(
        first["reference"]["event_identities"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        first["reference"]["initial_control_convergence"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let prediction_hash =
        hash(&fs::read(root.0.join("synthetic").join(prediction_path(0))).unwrap()).unwrap();
    assert!(first["result"]["prediction_sha256"]
        .to_string()
        .contains(prediction_hash.as_str()));
    assert!(new_attempt(&root.0, "synthetic").is_err());
}

#[test]
fn model_failure_and_invalid_reference_keep_the_complete_inventory() {
    for (fault, expected) in [
        (Fault::ModelError, Outcome::Fail),
        (Fault::Control, Outcome::Invalid),
    ] {
        let (inputs, profile, model) = fixture();
        let contract = contract(inputs, profile, model);
        let (approval, mut check) = approval(inputs, profile, model, &contract);
        let root = Root::new();
        let approved = authorize(
            &contract,
            Some(&approval),
            inputs,
            profile,
            model,
            &mut check,
        )
        .unwrap();
        let session = predict_all(
            approved,
            new_attempt(&root.0, "synthetic").unwrap(),
            &mut check,
        )
        .unwrap();
        let mut runner = runner(inputs, profile, &root, &check, fault);
        let report = accept(session, &mut runner, &mut check).unwrap();
        assert_eq!(report.outcome(), expected);
        assert_eq!(
            report.exit_code(),
            if expected == Outcome::Fail { 1 } else { 2 }
        );
        assert_eq!(report.cases.len(), 336);
        assert_eq!(runner.calls.len(), 3024);
        assert!(report.terminal_failure.is_none());
        assert_eq!(report.cases[335].outcome(), CaseOutcome::Pass);
    }
}

#[test]
fn interruption_and_foreign_responses_stop_dispatch_and_preserve_all_rows() {
    for (fault, calls, code) in [
        (Fault::Process(11), 11, FailureCode::ProcessFailed),
        (Fault::WrongLevel, 1, FailureCode::IdentityChanged),
        (Fault::WrongCase, 1, FailureCode::IdentityChanged),
        (Fault::ChangeIdentity, 1, FailureCode::IdentityChanged),
    ] {
        let (inputs, profile, model) = fixture();
        let contract = contract(inputs, profile, model);
        let (approval, mut check) = approval(inputs, profile, model, &contract);
        let root = Root::new();
        let approved = authorize(
            &contract,
            Some(&approval),
            inputs,
            profile,
            model,
            &mut check,
        )
        .unwrap();
        let session = predict_all(
            approved,
            new_attempt(&root.0, "synthetic").unwrap(),
            &mut check,
        )
        .unwrap();
        let mut runner = runner(inputs, profile, &root, &check, fault);
        let report = accept(session, &mut runner, &mut check).unwrap();
        assert_eq!(report.outcome(), Outcome::Invalid);
        assert_eq!(report.terminal_failure, Some(code));
        assert_eq!(runner.calls.len(), calls);
        assert_eq!(report.cases.len(), 336);
        assert_eq!(report.cases[335].failure_code(), FailureCode::NotRun);
        if calls == 11 {
            assert_eq!(report.cases[0].outcome(), CaseOutcome::Pass);
        }
        let summary = fs::read_to_string(root.0.join("synthetic/summary.json")).unwrap();
        assert!(!summary.contains("/private/unportable-path"));
    }
}

#[test]
fn altered_prediction_or_index_never_reaches_a_second_call_or_a_summary() {
    for fault in [Fault::ChangePrediction, Fault::ChangeIndex] {
        let (inputs, profile, model) = fixture();
        let contract = contract(inputs, profile, model);
        let (approval, mut check) = approval(inputs, profile, model, &contract);
        let root = Root::new();
        let approved = authorize(
            &contract,
            Some(&approval),
            inputs,
            profile,
            model,
            &mut check,
        )
        .unwrap();
        let session = predict_all(
            approved,
            new_attempt(&root.0, "synthetic").unwrap(),
            &mut check,
        )
        .unwrap();
        let mut runner = runner(inputs, profile, &root, &check, fault);
        assert!(accept(session, &mut runner, &mut check).is_err());
        assert_eq!(runner.calls.len(), 1);
        assert!(!root.0.join("synthetic/summary.json").exists());
        assert!(root.0.join("synthetic/cases/case-0335.json").exists());
        assert!(new_attempt(&root.0, "synthetic").is_err());
    }
}

#[test]
fn approval_rejects_missing_changed_contract_inventory_and_each_observed_identity() {
    let (inputs, profile, model) = fixture();
    let contract = contract(inputs, profile, model);
    let (mut approval, mut check) = approval(inputs, profile, model, &contract);
    assert!(authorize(&contract, None, inputs, profile, model, &mut check).is_err());
    approval.contract_sha256 = digest("different contract");
    assert!(authorize(
        &contract,
        Some(&approval),
        inputs,
        profile,
        model,
        &mut check
    )
    .is_err());
    approval.contract_sha256 = hash(&encode(&contract).unwrap()).unwrap();
    approval.expected_cases.swap(0, 1);
    assert!(authorize(
        &contract,
        Some(&approval),
        inputs,
        profile,
        model,
        &mut check
    )
    .is_err());
    approval.expected_cases.swap(0, 1);
    for field in 0..11 {
        let mut identity = approval.identity.clone();
        match field {
            0 => {
                identity.reviewed_source = MeasuredSourceRevision::try_new("2".repeat(40)).unwrap()
            }
            1 => identity.build_inputs = digest("changed"),
            2 => identity.executable = digest("changed"),
            3 => identity.inputs = digest("changed"),
            4 => identity.profile = digest("changed"),
            5 => identity.model = digest("changed"),
            6 => identity.tool = digest("changed"),
            7 => identity.contract = digest("changed"),
            8 => identity.review_record = digest("changed"),
            9 => identity.user_record = digest("changed"),
            _ => {
                approval.expected_cases.pop();
            }
        }
        *check.value.borrow_mut() = identity;
        assert!(
            authorize(
                &contract,
                Some(&approval),
                inputs,
                profile,
                model,
                &mut check
            )
            .is_err(),
            "field {field}"
        );
    }
}

#[test]
fn prediction_publication_failure_keeps_the_label_consumed_and_previous_bytes() {
    let (inputs, profile, model) = fixture();
    let contract = contract(inputs, profile, model);
    let (approval, mut check) = approval(inputs, profile, model, &contract);
    let root = Root::new();
    let approved = authorize(
        &contract,
        Some(&approval),
        inputs,
        profile,
        model,
        &mut check,
    )
    .unwrap();
    let attempt = new_attempt(&root.0, "synthetic").unwrap();
    fs::create_dir(root.0.join("synthetic/predictions")).unwrap();
    fs::write(
        root.0.join("synthetic").join(prediction_path(7)),
        b"prior bytes",
    )
    .unwrap();
    assert!(predict_all(approved, attempt, &mut check).is_err());
    assert!(root.0.join("synthetic").join(prediction_path(6)).exists());
    assert_eq!(
        fs::read(root.0.join("synthetic").join(prediction_path(7))).unwrap(),
        b"prior bytes"
    );
    assert!(!root.0.join("synthetic").join(INDEX_PATH).exists());
    assert!(new_attempt(&root.0, "synthetic").is_err());
}

#[test]
fn predispatch_tampering_symlinks_and_budget_exhaustion_launch_nothing() {
    for scenario in 0..4 {
        let (base, profile, model) = fixture();
        let inputs = base.clone().with_test_acceptance_limits(
            3024,
            if scenario == 3 {
                1024
            } else {
                128 * 1024 * 1024
            },
        );
        let contract = contract(&inputs, profile, model);
        let (approval, mut check) = approval(&inputs, profile, model, &contract);
        let root = Root::new();
        let approved = authorize(
            &contract,
            Some(&approval),
            &inputs,
            profile,
            model,
            &mut check,
        )
        .unwrap();
        let attempt = new_attempt(&root.0, "synthetic").unwrap();
        if scenario == 3 {
            assert!(predict_all(approved, attempt, &mut check).is_err());
            assert!(!root.0.join("synthetic/predictions").exists());
            continue;
        }
        let session = predict_all(approved, attempt, &mut check).unwrap();
        match scenario {
            0 => fs::write(
                root.0.join("synthetic").join(prediction_path(335)),
                b"changed before dispatch",
            )
            .unwrap(),
            1 => {
                let path = root.0.join("synthetic").join(prediction_path(0));
                fs::remove_file(&path).unwrap();
                std::os::unix::fs::symlink("case-0001.json", path).unwrap();
            }
            _ => check.value.borrow_mut().model = digest("changed model"),
        }
        let mut runner = runner(&inputs, profile, &root, &check, Fault::None);
        let result = accept(session, &mut runner, &mut check);
        assert!(runner.calls.is_empty());
        if scenario == 2 {
            assert_eq!(result.unwrap().outcome(), Outcome::Invalid);
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn launch_budget_stops_without_a_smaller_passing_subset() {
    let (base, profile, model) = fixture();
    let inputs = base
        .clone()
        .with_test_acceptance_limits(10, 128 * 1024 * 1024);
    let contract = contract(&inputs, profile, model);
    let (approval, mut check) = approval(&inputs, profile, model, &contract);
    let root = Root::new();
    let approved = authorize(
        &contract,
        Some(&approval),
        &inputs,
        profile,
        model,
        &mut check,
    )
    .unwrap();
    let session = predict_all(
        approved,
        new_attempt(&root.0, "synthetic").unwrap(),
        &mut check,
    )
    .unwrap();
    let mut runner = runner(&inputs, profile, &root, &check, Fault::None);
    let report = accept(session, &mut runner, &mut check).unwrap();
    assert_eq!(runner.calls.len(), 10);
    assert_eq!(report.outcome(), Outcome::Invalid);
    assert_eq!(
        report.terminal_failure,
        Some(FailureCode::ResourceExhausted)
    );
}

#[test]
fn discontinuous_model_remains_guarded_before_acceptance() {
    let (inputs, profile, model) = discontinuous_fixture_model();
    let contract = contract(&inputs, &profile, &model);
    let (approval, mut check) = approval(&inputs, &profile, &model, &contract);
    let error = authorize(
        &contract,
        Some(&approval),
        &inputs,
        &profile,
        &model,
        &mut check,
    )
    .err()
    .unwrap();
    assert!(error.to_string().contains("contract amendment"));
    assert_eq!(check.calls, 0);
}

#[test]
fn terminal_identity_change_and_occupied_summary_preserve_partial_evidence() {
    for scenario in 0..3 {
        let (inputs, profile, model) = fixture();
        let contract = contract(inputs, profile, model);
        let (approval, mut check) = approval(inputs, profile, model, &contract);
        let root = Root::new();
        let approved = authorize(
            &contract,
            Some(&approval),
            inputs,
            profile,
            model,
            &mut check,
        )
        .unwrap();
        let session = predict_all(
            approved,
            new_attempt(&root.0, "synthetic").unwrap(),
            &mut check,
        )
        .unwrap();
        // One failed first request: check before request, then after the loop,
        // then just before publication. Exercise both terminal boundaries.
        if scenario < 2 {
            check.change_on = Some(check.calls + 2 + scenario);
        } else {
            fs::write(root.0.join("synthetic/summary.json"), b"prior summary").unwrap();
        }
        let mut runner = runner(inputs, profile, &root, &check, Fault::Process(1));
        let result = accept(session, &mut runner, &mut check);
        assert_eq!(runner.calls.len(), 1);
        assert!(root.0.join("synthetic/cases/case-0335.json").exists());
        assert!(new_attempt(&root.0, "synthetic").is_err());
        match scenario {
            0 => {
                assert_eq!(
                    result.unwrap().terminal_failure,
                    Some(FailureCode::IdentityChanged)
                );
            }
            1 => {
                assert!(result.is_err());
                assert!(!root.0.join("synthetic/summary.json").exists());
            }
            _ => {
                assert!(result.is_err());
                assert_eq!(
                    fs::read(root.0.join("synthetic/summary.json")).unwrap(),
                    b"prior summary"
                );
            }
        }
    }
}

#[test]
fn approval_with_impossible_numerical_budget_or_different_label_is_rejected() {
    let (inputs, profile, model) = fixture();
    let strict_limits = AcceptanceMetricLimits::try_new(
        0.1, 0.1, 1e-3, 1e-3, 0.1, 0.1, 0.1, 0.1, 1e-9, 0.1, 1.0, 1.0, 1.0,
    )
    .unwrap();
    let strict = AcceptanceContract::try_new(
        inputs.original_bytes_sha256().clone(),
        profile.profile_sha256().clone(),
        model.sha256().clone(),
        model.source_sha256().clone(),
        inputs.ngspice().executable_sha256().clone(),
        strict_limits,
        RefinementTimingBounds::try_new(0.05, 0.025).unwrap(),
        1e-6,
        1e-6,
        profile.signal_floors().charge_floor_c(),
        10.0,
        NoiseThresholdEquality::AtThresholdIsQuiescent,
    )
    .unwrap();
    let (approved_strict, mut check) = approval(inputs, profile, model, &strict);
    let error = authorize(
        &strict,
        Some(&approved_strict),
        inputs,
        profile,
        model,
        &mut check,
    )
    .err()
    .unwrap();
    assert!(error.to_string().contains("numerical budgets"));
    let contract = contract(inputs, profile, model);
    let (approval, mut check) = approval(inputs, profile, model, &contract);
    let root = Root::new();
    let approved = authorize(
        &contract,
        Some(&approval),
        inputs,
        profile,
        model,
        &mut check,
    )
    .unwrap();
    let attempt = new_attempt(&root.0, "unapproved-label").unwrap();
    assert!(predict_all(approved, attempt, &mut check).is_err());
    assert!(!root.0.join("unapproved-label/predictions").exists());
}

#[test]
fn final_reference_after_deadline_retains_its_proof_but_cannot_pass() {
    let (inputs, profile, model) = fixture();
    let contract = contract(inputs, profile, model);
    let (approval, mut check) = approval(inputs, profile, model, &contract);
    let root = Root::new();
    let approved = authorize(
        &contract,
        Some(&approval),
        inputs,
        profile,
        model,
        &mut check,
    )
    .unwrap();
    let session = predict_all(
        approved,
        new_attempt(&root.0, "synthetic").unwrap(),
        &mut check,
    )
    .unwrap();
    let mut runner = runner(inputs, profile, &root, &check, Fault::None);
    let mut returns = 0;
    let report = accept_with_return_check(session, &mut runner, &mut check, |budget| {
        returns += 1;
        if returns == 3024 {
            budget.expire_for_test();
        }
    })
    .unwrap();
    assert_eq!(runner.calls.len(), 3024);
    assert_eq!(report.outcome(), Outcome::Invalid);
    assert_eq!(
        report.terminal_failure,
        Some(FailureCode::ResourceExhausted)
    );
    assert_eq!(report.cases[334].outcome(), CaseOutcome::Pass);
    assert_eq!(
        report.cases[335].failure_code(),
        FailureCode::ResourceExhausted
    );
    assert!(matches!(
        report.invocations[3023].state,
        InvocationState::Returned { .. }
    ));
    assert!(root.0.join("synthetic/summary.json").exists());
}
