//! Acceptance coordination exercised with synthetic inputs only. The approval
//! capability has no production constructor: native admission, the frozen
//! contract and discontinuous-current acceptance remain separate work.

use std::{collections::BTreeMap, path::Path};

use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256 as DigestSha256};

use super::{
    calibration::verify_response,
    events,
    evidence::{
        Attempt, Availability, CaseMetricChecks, CaseMetrics, CaseOutcome, CaseResult,
        EvidenceHash, FailureCode, MeasuredSourceRevision, TimingClassification,
        MAX_CASE_ARTIFACT_BYTES, MAX_SUMMARY_BYTES,
    },
    metrics::{aggregate, check_refinement, compare},
    model::Model,
    process::AttemptBudget,
    trace::check_controls,
    types::{AcceptanceContract, Prediction, Sha256},
    workflow::ReferenceRunner,
    Case, CaseId, CaseKind, Error, InputManifest, InvocationKey, InvocationPhase, Outcome,
    ReferenceProfile, Result, Trace,
};

const CASE_REPORT_CAP: usize = 64 * 1024;
const INDEX_PATH: &str = "predictions/index.json";

/// A future admission adapter must measure these identities, including the
/// complete build-input set. A caller-supplied hash is not evidence of review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AcceptanceIdentity {
    reviewed_source: MeasuredSourceRevision,
    build_inputs: Sha256,
    executable: Sha256,
    inputs: Sha256,
    profile: Sha256,
    model: Sha256,
    tool: Sha256,
    contract: Sha256,
    review_record: Sha256,
    user_record: Sha256,
}

/// Deliberately unconstructible outside this module, with test-only fixtures.
/// There is no JSON parser, boolean approval, or native acceptance entry point.
pub(crate) struct AcceptanceApproval {
    contract_sha256: Sha256,
    identity: AcceptanceIdentity,
    expected_cases: Vec<CaseId>,
    label: String,
    review_record: Sha256,
    user_record: Sha256,
}

/// Rechecked around each request and before terminal publication. The native
/// implementation must check clean-tree policy and actual files, not echoed
/// requested identities. This task provides only a recording fake.
pub(crate) trait AcceptanceIdentityCheck {
    fn measure(&mut self) -> Result<AcceptanceIdentity>;
}

pub(crate) struct ApprovedAcceptance<'a> {
    contract: &'a AcceptanceContract,
    approval: &'a AcceptanceApproval,
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    model: &'a Model,
    cases: Vec<Case>,
}

pub(crate) fn authorize<'a>(
    contract: &'a AcceptanceContract,
    approval: Option<&'a AcceptanceApproval>,
    inputs: &'a InputManifest,
    profile: &'a ReferenceProfile,
    model: &'a Model,
    check: &mut dyn AcceptanceIdentityCheck,
) -> Result<ApprovedAcceptance<'a>> {
    let approval = approval.ok_or_else(|| Error::approval("acceptance approval is missing"))?;
    profile.verify_inputs(inputs)?;
    // The existing comparison contract cannot express jump/residual limits.
    if profile.discontinuous_current() || model.format_version() != 1 {
        return Err(Error::approval(
            "discontinuous current requires a reviewed acceptance contract amendment",
        ));
    }
    let cases = events::cases(inputs, CaseKind::HeldOut)?;
    let expected: Vec<_> = cases.iter().map(|case| case.id().clone()).collect();
    if expected != approval.expected_cases
        || hash(&encode(contract)?)? != approval.contract_sha256
        || contract.input_manifest_sha256() != inputs.original_bytes_sha256()
        || contract.profile_sha256() != profile.profile_sha256()
        || contract.model_sha256() != model.sha256()
        || contract.source_sha256() != model.source_sha256()
        || contract.tool_sha256() != inputs.ngspice().executable_sha256()
        || model.input_manifest_sha256() != inputs.original_bytes_sha256()
        || model.profile_sha256() != profile.profile_sha256()
        || model.tool_sha256() != inputs.ngspice().executable_sha256()
        || approval.identity.inputs != *inputs.original_bytes_sha256()
        || approval.identity.profile != *profile.profile_sha256()
        || approval.identity.model != *model.sha256()
        || approval.identity.tool != *inputs.ngspice().executable_sha256()
        || approval.identity.contract != approval.contract_sha256
        || approval.identity.review_record != approval.review_record
        || approval.identity.user_record != approval.user_record
    {
        return Err(Error::approval(
            "acceptance contract or approval identity mismatch",
        ));
    }
    validate_numerical_budgets(contract, profile)?;
    verify_identity(approval, check)?;
    Ok(ApprovedAcceptance {
        contract,
        approval,
        inputs,
        profile,
        model,
        cases,
    })
}

fn validate_numerical_budgets(
    contract: &AcceptanceContract,
    profile: &ReferenceProfile,
) -> Result<()> {
    let limits = contract.metric_limits();
    let control = profile.control_numerical_budgets();
    let event = profile.event_numerical_budgets();
    let bounds = contract.refinement_timing_bounds();
    let checks = [
        (
            control.maximum_current_difference_a(),
            contract.current_floor_a() / 10.0,
        ),
        (
            control.initial_endpoint_difference_a(),
            contract.current_floor_a() / 10.0,
        ),
        (
            control.final_endpoint_difference_a(),
            contract.current_floor_a() / 10.0,
        ),
        (
            control.integrated_current_difference_c(),
            contract.charge_floor_c() / 10.0,
        ),
        (
            control.total_energy_difference_j(),
            1.8 * contract.charge_floor_c() / 10.0,
        ),
        (
            event.maximum_current_difference_a(),
            limits.maximum_absolute_current_error_a() / 10.0,
        ),
        (
            event.resampling_current_difference_a(),
            limits.maximum_absolute_current_error_a() / 10.0,
        ),
        (
            event.integrated_current_difference_c(),
            limits.integrated_absolute_current_error_c() / 10.0,
        ),
        (
            event.total_energy_difference_j(),
            limits.total_signed_energy_error_j() / 10.0,
        ),
        (
            event.total_energy_difference_j(),
            limits.signed_excess_energy_error_j() / 10.0,
        ),
        (
            event.maximum_current_difference_a(),
            limits.initial_endpoint_error_a() / 10.0,
        ),
        (
            event.maximum_current_difference_a(),
            limits.final_endpoint_error_a() / 10.0,
        ),
        (
            event.maximum_current_difference_a(),
            limits.maximum_absolute_current_error_normalized() * contract.current_floor_a() / 10.0,
        ),
        (
            event.resampling_current_difference_a(),
            limits.maximum_absolute_current_error_normalized() * contract.current_floor_a() / 10.0,
        ),
        (
            event.integrated_current_difference_c(),
            limits.integrated_absolute_current_error_normalized() * contract.charge_floor_c()
                / 10.0,
        ),
        (
            event.total_energy_difference_j(),
            limits.total_signed_energy_error_normalized() * 1.8 * contract.charge_floor_c() / 10.0,
        ),
        (
            event.total_energy_difference_j(),
            limits.signed_excess_energy_error_normalized() * 1.8 * contract.charge_floor_c() / 10.0,
        ),
    ];
    if checks
        .iter()
        .any(|(value, ceiling)| !ceiling.is_finite() || *value > *ceiling)
        || bounds.level_zero_to_one_s().to_bits()
            != profile.level(1)?.maximum_timestep_s().to_bits()
        || bounds.level_one_to_two_s().to_bits() != profile.level(2)?.maximum_timestep_s().to_bits()
        || contract.timing_noise_floor_c().to_bits()
            != profile.signal_floors().charge_floor_c().to_bits()
    {
        return Err(Error::approval(
            "acceptance numerical budgets do not match the profile or limits",
        ));
    }
    Ok(())
}

fn verify_identity(
    approval: &AcceptanceApproval,
    check: &mut dyn AcceptanceIdentityCheck,
) -> Result<()> {
    if check.measure()? != approval.identity {
        return Err(Error::approval("acceptance measured identity changed"));
    }
    Ok(())
}

/// Owns the same attempt from prediction publication through terminal output.
/// Moving this value into `accept` prevents replay through the same session.
pub(crate) struct PredictionIndex<'a> {
    approved: ApprovedAcceptance<'a>,
    attempt: Attempt,
    predictions: Vec<Prediction>,
    bindings: BTreeMap<String, Sha256>,
    budget: AttemptBudget,
}

pub(crate) fn predict_all<'a>(
    approved: ApprovedAcceptance<'a>,
    attempt: Attempt,
    check: &mut dyn AcceptanceIdentityCheck,
) -> Result<PredictionIndex<'a>> {
    if attempt.label() != approved.approval.label {
        return Err(Error::approval(
            "attempt label differs from acceptance approval",
        ));
    }
    verify_identity(approved.approval, check)?;
    attempt.verify_acceptance_artifacts(&BTreeMap::new())?;
    let mut budget = AttemptBudget::try_new(approved.inputs.phase_limits().acceptance())?;
    // Prepay terminal evidence so cancellation or exhausted launch resources
    // still leave space for all rows and an INVALID summary.
    budget.reserve_summary((MAX_SUMMARY_BYTES + 256) as u64)?;
    for _ in &approved.cases {
        budget.reserve_artifact(CASE_REPORT_CAP as u64)?;
    }
    let mut predictions = Vec::with_capacity(approved.cases.len());
    let mut bindings = BTreeMap::new();
    let mut entries = Vec::new();
    for (i, case) in approved.cases.iter().enumerate() {
        let prediction = approved.model.predict(case)?;
        let bytes = prediction_bytes(&prediction)?;
        let path = prediction_path(i);
        write_artifact(&attempt, &mut budget, &mut bindings, &path, &bytes)?;
        entries.push(json!({ "case_id": case.id(), "path": path, "sha256": hash(&bytes)? }));
        predictions.push(prediction);
    }
    let bytes = encode(&json!({
        "format": "powerscope-software-prediction-index-v1",
        "contract_sha256": approved.approval.contract_sha256,
        "model_sha256": approved.model.sha256(),
        "predictions": entries,
    }))?;
    write_artifact(&attempt, &mut budget, &mut bindings, INDEX_PATH, &bytes)?;
    attempt.verify_acceptance_artifacts(&bindings)?;
    verify_identity(approved.approval, check)?;
    Ok(PredictionIndex {
        approved,
        attempt,
        predictions,
        bindings,
        budget,
    })
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum InvocationState {
    NotRun,
    Failed,
    Returned {
        raw_sha256: Sha256,
        deck_sha256: Sha256,
    },
}

#[derive(Debug, Serialize)]
struct InvocationRecord {
    key: InvocationKey,
    state: InvocationState,
}

pub(crate) struct AcceptanceReport {
    outcome: Outcome,
    cases: Vec<CaseResult>,
    invocations: Vec<InvocationRecord>,
    terminal_failure: Option<FailureCode>,
    summary_sha256: Sha256,
}

impl AcceptanceReport {
    pub(crate) fn outcome(&self) -> Outcome {
        self.outcome
    }
    pub(crate) fn exit_code(&self) -> i32 {
        match self.outcome {
            Outcome::Pass => 0,
            Outcome::Fail => 1,
            Outcome::Invalid => 2,
        }
    }
}

pub(crate) fn accept(
    session: PredictionIndex<'_>,
    runner: &mut dyn ReferenceRunner,
    check: &mut dyn AcceptanceIdentityCheck,
) -> Result<AcceptanceReport> {
    accept_with_return_check(session, runner, check, |_| {})
}

fn accept_with_return_check(
    mut session: PredictionIndex<'_>,
    runner: &mut dyn ReferenceRunner,
    check: &mut dyn AcceptanceIdentityCheck,
    mut after_return: impl FnMut(&mut AttemptBudget),
) -> Result<AcceptanceReport> {
    let inventory = events::invocation_inventory(InvocationPhase::Acceptance)?;
    let mut records: Vec<_> = inventory
        .keys()
        .iter()
        .cloned()
        .map(|key| InvocationRecord {
            key,
            state: InvocationState::NotRun,
        })
        .collect();
    let mut rows = session
        .approved
        .cases
        .iter()
        .map(|case| invalid_row(case.id(), FailureCode::NotRun))
        .collect::<Result<Vec<_>>>()?;
    let mut case_map = BTreeMap::new();
    for kind in [
        CaseKind::HeldOut,
        CaseKind::HeldOutInitialControl,
        CaseKind::HeldOutFinalControl,
    ] {
        for case in events::cases(session.approved.inputs, kind)? {
            case_map.insert(case.id().clone(), case);
        }
    }
    let mut terminal_failure = None;
    let mut references = vec![serde_json::Value::Null; rows.len()];
    // Check the entire immutable prediction inventory before any reference.
    if session
        .attempt
        .verify_acceptance_artifacts(&session.bindings)
        .is_err()
    {
        terminal_failure = Some(FailureCode::ArtifactMismatch);
    }
    for (i, keys) in inventory.keys().chunks_exact(9).enumerate() {
        if terminal_failure.is_some() {
            break;
        }
        let mut traces = Vec::with_capacity(9);
        for (offset, key) in keys.iter().enumerate() {
            let record = &mut records[i * 9 + offset];
            let result = (|| {
                session.verify_before_or_after_call(i, check)?;
                let child_limits = session
                    .budget
                    .admit_launch()
                    .map_err(|_| FailureCode::ResourceExhausted)?;
                record.state = InvocationState::Failed;
                let id =
                    CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())
                        .map_err(|_| FailureCode::IdentityChanged)?;
                let case = case_map.get(&id).ok_or(FailureCode::IdentityChanged)?;
                let started = std::time::Instant::now();
                let trace = runner
                    .reference(case, usize::from(key.level()))
                    .map_err(|error| match error {
                        Error::Trace(_) | Error::Numeric(_) | Error::Case(_) => {
                            FailureCode::TraceInvalid
                        }
                        Error::Approval(_) | Error::Input(_) => FailureCode::IdentityChanged,
                        Error::Evidence(_) => FailureCode::ArtifactMismatch,
                        Error::Process(_) => FailureCode::ProcessFailed,
                    })?;
                record.state = InvocationState::Returned {
                    raw_sha256: trace.provenance().raw_sha256().clone(),
                    deck_sha256: trace.provenance().context().deck_sha256().clone(),
                };
                after_return(&mut session.budget);
                if started.elapsed() >= child_limits.per_child_wall_timeout() {
                    return Err(FailureCode::ResourceExhausted);
                }
                session
                    .budget
                    .check_deadline()
                    .map_err(|_| FailureCode::ResourceExhausted)?;
                session.verify_before_or_after_call(i, check)?;
                verify_response(
                    &trace,
                    case,
                    key.level(),
                    session.approved.inputs,
                    session.approved.profile,
                )
                .map_err(|_| FailureCode::IdentityChanged)?;
                Ok(trace)
            })();
            match result {
                Ok(trace) => traces.push(trace),
                Err(code) => {
                    rows[i] = invalid_row(session.approved.cases[i].id(), code)?;
                    terminal_failure = Some(code);
                    session.budget.poison_after_terminal_failure();
                    break;
                }
            }
        }
        if terminal_failure.is_some() {
            break;
        }
        rows[i] = match compare_condition(
            &traces,
            &session.predictions[i],
            session.approved.contract,
            session.approved.profile,
        ) {
            Ok((row, reference)) => {
                references[i] = reference;
                row.with_prediction_hash(evidence_hash(&session.bindings[&prediction_path(i)])?)
            }
            Err(_) => invalid_row(
                session.approved.cases[i].id(),
                FailureCode::ReferenceInvalid,
            )?,
        };
    }
    // Operational invalidity takes precedence even if every case had already
    // compared successfully. Preserve those rows as diagnostics.
    if verify_identity(session.approved.approval, check).is_err() {
        terminal_failure = Some(FailureCode::IdentityChanged);
    }
    if session
        .attempt
        .verify_acceptance_artifacts(&session.bindings)
        .is_err()
    {
        terminal_failure = Some(FailureCode::ArtifactMismatch);
    }
    if session.budget.check_deadline().is_err() {
        terminal_failure = Some(FailureCode::ResourceExhausted);
    }
    let expected: Vec<_> = session
        .approved
        .cases
        .iter()
        .map(|case| case.id().clone())
        .collect();
    let outcome = if terminal_failure.is_some() {
        Outcome::Invalid
    } else {
        aggregate(&rows, &expected)
    };
    let mut case_index = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let path = format!("cases/case-{i:04}.json");
        let bytes = encode(&json!({"result": row, "reference": references[i]}))?;
        if bytes.len() > CASE_REPORT_CAP {
            return Err(Error::Evidence(
                "acceptance row exceeds prepaid bound".into(),
            ));
        }
        session.attempt.write_new(Path::new(&path), &bytes)?;
        session.bindings.insert(path.clone(), hash(&bytes)?);
        case_index.push(json!({"case_id": row.case_id(), "path": path}));
    }
    let summary = encode(&json!({
        "format": "powerscope-software-acceptance-v1",
        "phase": "acceptance", "accuracy_claim": "not_evaluated",
        "attempt_label": session.attempt.label(), "outcome": outcome,
        "approved_identity": session.approved.approval.identity,
        "contract_sha256": session.approved.approval.contract_sha256,
        "review_record_sha256": session.approved.approval.review_record,
        "user_record_sha256": session.approved.approval.user_record,
        "cases": case_index, "invocations": records,
        "terminal_failure": terminal_failure, "artifacts": session.bindings,
    }))?;
    if summary.len() > MAX_SUMMARY_BYTES {
        return Err(Error::Evidence(
            "acceptance summary exceeds prepaid bound".into(),
        ));
    }
    // A last-moment identity or artifact failure leaves an incomplete attempt,
    // never a committed PASS. Its prior predictions and rows remain retained.
    if let Err(error) = verify_identity(session.approved.approval, check) {
        if terminal_failure != Some(FailureCode::IdentityChanged) {
            return Err(error);
        }
    }
    if session.budget.check_deadline().is_err()
        && terminal_failure != Some(FailureCode::ResourceExhausted)
    {
        return Err(Error::Process(
            "acceptance deadline expired during publication".into(),
        ));
    }
    session
        .attempt
        .publish_software_acceptance(&session.bindings, &summary)?;
    Ok(AcceptanceReport {
        outcome,
        cases: rows,
        invocations: records,
        terminal_failure,
        summary_sha256: hash(&summary)?,
    })
}

impl PredictionIndex<'_> {
    fn verify_before_or_after_call(
        &self,
        i: usize,
        check: &mut dyn AcceptanceIdentityCheck,
    ) -> std::result::Result<(), FailureCode> {
        verify_identity(self.approved.approval, check).map_err(|_| FailureCode::IdentityChanged)?;
        // The complete inventory is checked at the phase boundaries. Each
        // request additionally checks the index and the prediction it consumes.
        for path in [INDEX_PATH.to_owned(), prediction_path(i)] {
            self.attempt
                .verify_acceptance_artifact(&path, &self.bindings[&path])
                .map_err(|_| FailureCode::ArtifactMismatch)?;
        }
        Ok(())
    }
}

fn compare_condition(
    traces: &[Trace],
    prediction: &Prediction,
    contract: &AcceptanceContract,
    profile: &ReferenceProfile,
) -> Result<(CaseResult, serde_json::Value)> {
    let mut controls = Vec::new();
    for level in 0..3 {
        controls.push(check_controls(
            &traces[level],
            &traces[3 + level],
            &traces[6 + level],
            profile,
        )?);
    }
    let levels = std::array::from_fn(|level| traces[level].clone());
    let controls = std::array::from_fn(|level| controls[level].clone());
    let reference = check_refinement(&levels, &controls, profile)?;
    let result = compare(prediction, &reference, contract)?;
    let evidence = json!({
        "event_identities": reference.event_identities(),
        "initial_control_identities": reference.initial_control_identities(),
        "final_control_identities": reference.final_control_identities(),
        "event_convergence": reference.event_convergence(),
        "initial_control_convergence": reference.initial_control_convergence(),
        "final_control_convergence": reference.final_control_convergence(),
    });
    Ok((result, evidence))
}

fn invalid_row(id: &CaseId, code: FailureCode) -> Result<CaseResult> {
    CaseResult::try_new(
        id.clone(),
        false,
        CaseOutcome::Invalid,
        code,
        CaseMetrics::unavailable(),
        CaseMetricChecks::unavailable(),
        TimingClassification::Unavailable,
        Availability::unavailable(),
        Availability::unavailable(),
    )
}

fn prediction_path(i: usize) -> String {
    format!("predictions/case-{i:04}.json")
}

fn prediction_bytes(prediction: &Prediction) -> Result<Vec<u8>> {
    encode(&json!({
        "format": "powerscope-software-prediction-v1", "case_id": prediction.case_id(),
        "input_manifest_sha256": prediction.input_manifest_sha256(),
        "profile_sha256": prediction.profile_sha256(), "model_sha256": prediction.model_sha256(),
        "source_sha256": prediction.source_sha256(), "time_unit": "s", "current_unit": "a",
        "points": prediction.supply_current_a().points().iter().map(|p| [p.t_s(), p.value()]).collect::<Vec<_>>(),
        "initial_current_a": prediction.endpoints().initial_a(), "final_current_a": prediction.endpoints().final_a(),
    }))
}

fn write_artifact(
    attempt: &Attempt,
    budget: &mut AttemptBudget,
    bindings: &mut BTreeMap<String, Sha256>,
    path: &str,
    bytes: &[u8],
) -> Result<()> {
    if bytes.len() > MAX_CASE_ARTIFACT_BYTES {
        return Err(Error::Evidence(
            "acceptance artifact exceeds byte bound".into(),
        ));
    }
    budget.reserve_artifact(bytes.len() as u64)?;
    attempt.write_new(Path::new(path), bytes)?;
    bindings.insert(path.to_owned(), hash(bytes)?);
    Ok(())
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value).map_err(|_| Error::Evidence("acceptance serialization failed".into()))
}

fn hash(bytes: &[u8]) -> Result<Sha256> {
    Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "acceptance hash",
    )
}

fn evidence_hash(hash: &Sha256) -> Result<EvidenceHash> {
    EvidenceHash::try_new(hash.as_str().to_owned(), "prediction hash")
}

#[cfg(all(test, unix))]
mod tests;
