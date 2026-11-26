//! Calibration coordination and terminal diagnostics. Legacy profiles stop at
//! the first failure; the reviewed parallel profile collects numerical failures
//! while preserving native admission, identity and resource hard stops.

use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};

use super::{
    deck::render_checked_deck,
    events,
    metrics::{check_refinement, ValidatedReference},
    model::{build_model, Model, PreparedModelReference},
    process::AttemptBudget,
    trace::check_controls,
    types::{CalibrationGrid, Sha256},
    workflow::ReferenceRunner,
    Case, CaseId, CaseKind, Error, InputManifest, InvocationKey, InvocationPhase, ReferenceProfile,
    Result, Trace,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CalibrationStage {
    Request,
    Identity,
    Controls,
    Refinement,
    Model,
}

#[derive(Debug)]
pub(crate) struct CalibrationFailure {
    pub(crate) stage: CalibrationStage,
    pub(crate) error: Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CalibrationCaseState {
    NotRun,
    Invalid,
    Validated,
}

#[derive(Debug, Serialize)]
pub(crate) struct CalibrationCaseRecord {
    pub(crate) case_id: CaseId,
    pub(crate) state: CalibrationCaseState,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) failures: Vec<CalibrationNumericalFailure>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CalibrationNumericalFailure {
    pub(crate) stage: CalibrationStage,
    pub(crate) level: Option<u8>,
    pub(crate) reason: String,
}

pub(crate) struct CalibrationRequest<'a> {
    pub(crate) ordinal: usize,
    pub(crate) case: &'a Case,
    pub(crate) level: usize,
}

pub(crate) struct CalibrationResponse {
    pub(crate) result: Result<Trace>,
    // The worker that first set cancellation owns the triggering failure,
    // independent of canonical publication order or a peer's later error.
    pub(crate) initiated_cancellation: bool,
    // Present only after a successful checked child, exact raw retention and
    // proven cleanup. Malformed or untrusted responses never receive this token.
    pub(crate) numerical_evidence: Option<serde_json::Value>,
    // Canonical ordinal of the earlier native child whose byte-identical deck
    // answered this request. Such a response launched no child of its own.
    pub(crate) reused_from: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum CalibrationInvocationState {
    NotRun,
    Failed {
        #[serde(skip_serializing_if = "Option::is_none")]
        initiated_cancellation: Option<bool>,
    },
    NumericalFailure {
        evidence: serde_json::Value,
    },
    Returned {
        raw_sha256: Sha256,
        deck_sha256: Sha256,
        #[serde(skip_serializing_if = "Option::is_none")]
        reused_from_ordinal: Option<usize>,
    },
}

#[derive(Debug, Serialize)]
pub(crate) struct CalibrationInvocationRecord {
    pub(crate) key: InvocationKey,
    pub(crate) state: CalibrationInvocationState,
}

/// Coordinator diagnostics, never an accuracy verdict. Checked references
/// retain all nine identities and convergence results, plus a checked model row.
/// Failed attempts retain the full inventory. Only this module constructs a
/// report, so publication cannot turn caller-supplied rows into a candidate.
#[derive(Debug)]
pub(crate) struct CalibrationReport {
    cases: Vec<CalibrationCaseRecord>,
    invocations: Vec<CalibrationInvocationRecord>,
    references: Vec<PreparedModelReference>,
    model: Option<Model>,
    failure: Option<CalibrationFailure>,
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    tool_sha256: Sha256,
    budget: AttemptBudget,
    publication_attempted: bool,
    native_artifacts: BTreeMap<String, Sha256>,
    native_evidence: Option<serde_json::Value>,
    // Set by the uneven-grid route: a run whose every request returned or was
    // recorded, without a hard stop, finishes with failures instead of blocking.
    records_failures: bool,
    // The manifest's grid; a rerun's subset inventory cannot name it by size.
    grid: CalibrationGrid,
    // A failed-point rerun rung: each condition's index on the full canonical
    // grid. Such a run never builds a model.
    canonical_conditions: Option<Vec<usize>>,
}

/// The native process boundary owns launch admission; sharing this budget
/// avoids charging one call in both the coordinator and the process runner.
pub(crate) trait CalibrationDriver {
    fn reference(&mut self, case: &Case, level: usize, budget: &mut AttemptBudget)
        -> Result<Trace>;

    fn reference_batch(
        &mut self,
        requests: &[CalibrationRequest<'_>],
        budget: &mut AttemptBudget,
    ) -> Vec<CalibrationResponse> {
        let mut responses = Vec::new();
        for request in requests {
            let result = self.reference(request.case, request.level, budget);
            let failed = result.is_err();
            responses.push(CalibrationResponse {
                result,
                numerical_evidence: None,
                initiated_cancellation: false,
                reused_from: None,
            });
            if failed {
                break;
            }
        }
        responses
    }

    /// Called once per validated condition, in canonical order after its
    /// window, with its nine invocation records. The uneven-grid coordinator
    /// saves the row and retires the condition's switching raws; an error is
    /// a hard stop.
    fn retire_validated_condition(
        &mut self,
        _condition: usize,
        _reference: &PreparedModelReference,
        _invocations: &[CalibrationInvocationRecord],
        _budget: &mut AttemptBudget,
    ) -> Result<()> {
        Ok(())
    }
}

struct SoftwareDriver<'a>(&'a mut dyn ReferenceRunner);

impl CalibrationDriver for SoftwareDriver<'_> {
    fn reference(
        &mut self,
        case: &Case,
        level: usize,
        budget: &mut AttemptBudget,
    ) -> Result<Trace> {
        budget.admit_launch()?;
        self.0.reference(case, level)
    }
}

impl CalibrationReport {
    pub(crate) fn bind_native_evidence(
        &mut self,
        artifacts: BTreeMap<String, Sha256>,
        evidence: serde_json::Value,
    ) {
        self.native_artifacts = artifacts;
        self.native_evidence = Some(evidence);
    }

    pub(crate) fn invalidate_native(&mut self, error: Error) {
        self.model = None;
        self.failure = Some(CalibrationFailure {
            stage: CalibrationStage::Identity,
            error,
        });
        self.budget.poison_after_terminal_failure();
    }

    pub(crate) fn reused_invocation_count(&self) -> usize {
        self.invocations
            .iter()
            .filter(|row| {
                matches!(
                    row.state,
                    CalibrationInvocationState::Returned {
                        reused_from_ordinal: Some(_),
                        ..
                    }
                )
            })
            .count()
    }

    pub(crate) fn is_candidate(&self) -> bool {
        self.model.is_some() && self.failure.is_none()
    }

    /// A failed-point rerun rung in which every request returned and every
    /// condition validated, without a hard stop. It has rows, never a model.
    pub(crate) fn is_rerun_complete(&self) -> bool {
        self.canonical_conditions.is_some()
            && self.records_failures
            && self.model.is_none()
            && self.failure.is_none()
            && !self.budget.is_poisoned()
            && self
                .invocations
                .iter()
                .all(|row| !matches!(row.state, CalibrationInvocationState::NotRun))
            && self
                .cases
                .iter()
                .all(|case| case.state == CalibrationCaseState::Validated)
    }

    /// The (event, slew index, load index) of every invalid condition.
    pub(crate) fn invalid_conditions(&self) -> Vec<(u16, u8, u8)> {
        self.cases
            .iter()
            .filter(|case| case.state == CalibrationCaseState::Invalid)
            .map(|case| {
                let id = &case.case_id;
                (id.event().get(), id.slew_index(), id.load_index())
            })
            .collect()
    }

    /// The full-grid index of a report condition.
    pub(crate) fn canonical_condition(&self, condition: usize) -> usize {
        self.canonical_conditions
            .as_ref()
            .map_or(condition, |indices| indices[condition])
    }

    pub(crate) fn record_failures(&mut self) {
        self.records_failures = true;
    }

    /// Spend the prepaid credit of the uneven calibration's removal list.
    pub(crate) fn claim_raw_removal_manifest(&mut self, bytes: u64) -> Result<()> {
        self.budget.claim_removal_manifest_credit(bytes)
    }

    /// Every request returned or was recorded and no hard stop occurred, but
    /// at least one condition is invalid; only failure-recording runs.
    pub(crate) fn is_finished_with_failures(&self) -> bool {
        self.records_failures
            && self.model.is_none()
            && !self.budget.is_poisoned()
            && self
                .invocations
                .iter()
                .all(|row| !matches!(row.state, CalibrationInvocationState::NotRun))
            && self
                .cases
                .iter()
                .all(|case| case.state != CalibrationCaseState::NotRun)
            && self
                .cases
                .iter()
                .any(|case| case.state == CalibrationCaseState::Invalid)
    }
    /// Local operator detail; never included in the portable scientific records.
    pub(crate) fn failure_detail(&self) -> Option<String> {
        self.failure.as_ref().map(|failure| {
            let mut detail = failure.error.to_string();
            const LIMIT: usize = 4096;
            const SUFFIX: &str = " [truncated]";
            if detail.len() > LIMIT {
                let mut end = LIMIT - SUFFIX.len();
                while !detail.is_char_boundary(end) {
                    end -= 1;
                }
                detail.truncate(end);
                detail.push_str(SUFFIX);
            }
            detail
        })
    }

    pub(crate) fn budget(&self) -> &AttemptBudget {
        &self.budget
    }
}

/// Request each calibration/control level once, with no pilot input or resume
/// path. Execution follows the exact profile's reviewed protocol. Successful
/// software execution is only a candidate; it supplies neither readiness nor
/// experiment authority.
pub(crate) fn calibrate(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    runner: &mut dyn ReferenceRunner,
) -> Result<CalibrationReport> {
    let budget = AttemptBudget::try_new(inputs.phase_limits().calibration())?;
    calibrate_with_budget(inputs, profile, budget, &mut SoftwareDriver(runner))
}

pub(crate) fn calibrate_with_budget(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    budget: AttemptBudget,
    runner: &mut dyn CalibrationDriver,
) -> Result<CalibrationReport> {
    calibrate_mode(
        inputs,
        profile,
        budget,
        runner,
        super::process::parallel_calibration(profile),
    )
}

fn calibrate_mode(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    budget: AttemptBudget,
    runner: &mut dyn CalibrationDriver,
    collect: bool,
) -> Result<CalibrationReport> {
    let pooled = super::process::pooled_calibration(profile);
    calibrate_with_execution(inputs, profile, budget, runner, collect, pooled)
}

fn calibrate_with_execution(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    budget: AttemptBudget,
    runner: &mut dyn CalibrationDriver,
    collect: bool,
    pooled: bool,
) -> Result<CalibrationReport> {
    profile.verify_inputs(inputs)?;
    let inventory = events::invocation_inventory_for_grid(
        InvocationPhase::Calibration,
        inputs.calibration_grid(),
    )?;
    // Off-grid conditions and requests replace the grid's. The rerun list
    // below selects the run's own.
    let (case_kinds, canonical_keys) = if profile.interior_probe() {
        (
            [
                CaseKind::Pilot,
                CaseKind::PilotInitialControl,
                CaseKind::PilotFinalControl,
            ],
            events::off_grid_invocation_keys(inputs)?,
        )
    } else {
        (
            [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ],
            inventory.keys().to_vec(),
        )
    };
    let event_cases = events::cases(inputs, case_kinds[0])?;
    // A failed-point rerun rung runs only its listed conditions, in canonical
    // order, each with its nine canonical requests.
    let (event_cases, keys, canonical_conditions) = match profile.uneven_rerun() {
        None => (event_cases, canonical_keys, None),
        Some(rerun) => {
            let selected: Vec<usize> = (0..event_cases.len())
                .filter(|index| rerun.lists(event_cases[*index].id()))
                .collect();
            let keys: Vec<InvocationKey> = selected
                .iter()
                .flat_map(|index| canonical_keys[index * 9..index * 9 + 9].iter().cloned())
                .collect();
            if !collect
                || selected.len() != rerun.conditions.len()
                || keys.chunks_exact(9).zip(&selected).any(|(chunk, index)| {
                    let id = event_cases[*index].id();
                    chunk.iter().any(|key| {
                        key.event() != id.event()
                            || key.slew_index() != id.slew_index()
                            || key.load_index() != id.load_index()
                    })
                })
            {
                return Err(Error::case(
                    "a rerun rung needs pooled collection and exactly its listed canonical conditions",
                ));
            }
            let cases = selected
                .iter()
                .map(|index| event_cases[*index].clone())
                .collect();
            (cases, keys, Some(selected))
        }
    };
    let mut cases = BTreeMap::new();
    for kind in case_kinds {
        for case in events::cases(inputs, kind)? {
            cases.insert(case.id().clone(), case);
        }
    }
    let mut report = CalibrationReport {
        cases: event_cases
            .iter()
            .map(|case| CalibrationCaseRecord {
                case_id: case.id().clone(),
                state: CalibrationCaseState::NotRun,
                failures: Vec::new(),
            })
            .collect(),
        invocations: keys
            .iter()
            .cloned()
            .map(|key| CalibrationInvocationRecord {
                key,
                state: CalibrationInvocationState::NotRun,
            })
            .collect(),
        references: Vec::with_capacity(event_cases.len()),
        model: None,
        failure: None,
        input_manifest_sha256: inputs.original_bytes_sha256().clone(),
        profile_sha256: profile.profile_sha256().clone(),
        tool_sha256: inputs.ngspice().executable_sha256().clone(),
        budget,
        publication_attempted: false,
        native_artifacts: BTreeMap::new(),
        native_evidence: None,
        records_failures: false,
        grid: inputs.calibration_grid(),
        canonical_conditions,
    };

    let model_profile = Arc::new(profile.clone());
    if collect {
        return parallel::collect_conditions(
            inputs,
            profile,
            report,
            &cases,
            &keys,
            runner,
            pooled,
            model_profile,
        );
    }

    // The canonical inventory groups event levels 0..2, initial controls 0..2,
    // then final controls 0..2 for each physical condition on the manifest grid.
    for (case_index, keys) in keys.chunks_exact(9).enumerate() {
        let mut traces = Vec::with_capacity(9);
        for (offset, key) in keys.iter().enumerate() {
            let id = CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())?;
            let case = cases
                .get(&id)
                .ok_or_else(|| Error::case("calibration inventory case is absent"))?;
            let record = &mut report.invocations[case_index * 9 + offset];
            let launches_before = report.budget.launch_count();
            let trace = match runner.reference(case, usize::from(key.level()), &mut report.budget) {
                Ok(trace) => trace,
                Err(error) => {
                    record.state = CalibrationInvocationState::Failed {
                        initiated_cancellation: None,
                    };
                    report.cases[case_index].state = CalibrationCaseState::Invalid;
                    report.failure = Some(CalibrationFailure {
                        stage: CalibrationStage::Request,
                        error,
                    });
                    report.budget.poison_after_terminal_failure();
                    return Ok(report);
                }
            };
            if report.budget.launch_count() != launches_before + 1 || report.budget.is_poisoned() {
                report.cases[case_index].state = CalibrationCaseState::Invalid;
                report.invalidate_native(Error::Process(
                    "calibration driver must reserve exactly one successful call".into(),
                ));
                return Ok(report);
            }
            // Preserve the returned identity even when it is foreign; Returned
            // describes a response, not a validated reference.
            record.state = CalibrationInvocationState::Returned {
                raw_sha256: trace.provenance().raw_sha256().clone(),
                deck_sha256: trace.provenance().context().deck_sha256().clone(),
                reused_from_ordinal: None,
            };
            if let Err(error) = verify_response(&trace, case, key.level(), inputs, profile) {
                report.cases[case_index].state = CalibrationCaseState::Invalid;
                report.failure = Some(CalibrationFailure {
                    stage: CalibrationStage::Identity,
                    error,
                });
                report.budget.poison_after_terminal_failure();
                return Ok(report);
            }
            traces.push(trace);
        }
        match validate_condition(&traces, profile) {
            Ok(reference) => {
                report.references.push(PreparedModelReference::new(
                    reference,
                    inputs,
                    Arc::clone(&model_profile),
                ));
                report.cases[case_index].state = CalibrationCaseState::Validated;
            }
            Err(failure) => {
                report.cases[case_index].state = CalibrationCaseState::Invalid;
                report.failure = Some(failure);
                report.budget.poison_after_terminal_failure();
                return Ok(report);
            }
        }
    }
    match build_model(&report.references, inputs, profile) {
        Ok(model) => report.model = Some(model),
        Err(error) => {
            report.failure = Some(CalibrationFailure {
                stage: CalibrationStage::Model,
                error,
            })
        }
    }
    Ok(report)
}

pub(crate) fn verify_response(
    trace: &Trace,
    case: &Case,
    level: u8,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    let context = trace.provenance().context();
    let expected =
        render_checked_deck(inputs, profile, case, usize::from(level))?.into_invocation();
    if trace.case_id() != case.id()
        || context.case_id() != case.id()
        || context.level() != level
        || context.source_sha256() != inputs.original_bytes_sha256()
        || context.profile_sha256() != profile.profile_sha256()
        || context.tool_sha256() != inputs.ngspice().executable_sha256()
        || context.deck_sha256() != expected.deck_sha256()
    {
        return Err(Error::case(
            "calibration response does not match the canonical request identity",
        ));
    }
    Ok(())
}

fn validate_condition(
    traces: &[Trace],
    profile: &ReferenceProfile,
) -> std::result::Result<ValidatedReference, CalibrationFailure> {
    let mut controls = Vec::with_capacity(3);
    for level in 0..3 {
        controls.push(
            check_controls(
                &traces[level],
                &traces[3 + level],
                &traces[6 + level],
                profile,
            )
            .map_err(|error| CalibrationFailure {
                stage: CalibrationStage::Controls,
                error,
            })?,
        );
    }
    let levels = std::array::from_fn(|level| traces[level].clone());
    let controls = std::array::from_fn(|level| controls[level].clone());
    check_refinement(&levels, &controls, profile).map_err(|error| CalibrationFailure {
        stage: CalibrationStage::Refinement,
        error,
    })
}

#[cfg(test)]
mod tests;

mod publication;
pub(crate) use publication::PreparedCalibration;

mod readiness;
pub(crate) use readiness::CalibrationReadiness;

mod parallel;
