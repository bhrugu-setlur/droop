use super::*;

/// Keep only two conditions in memory (a pooled profile: one fixed window).
/// Interleave their canonical calls so each native pair contains one call from
/// each condition. Publication order remains canonical regardless of which
/// worker completes first.
pub(super) fn collect_conditions(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    mut report: CalibrationReport,
    cases: &BTreeMap<CaseId, Case>,
    keys: &[InvocationKey],
    runner: &mut dyn CalibrationDriver,
    pooled: bool,
    model_profile: Arc<ReferenceProfile>,
) -> Result<CalibrationReport> {
    let window = if pooled {
        super::super::process::POOLED_CALIBRATION_WINDOW_CONDITIONS
    } else {
        2
    };
    for first in (0..report.cases.len()).step_by(window) {
        let count = (report.cases.len() - first).min(window);
        let mut requests = Vec::with_capacity(count * 9);
        for offset in 0..9 {
            for condition in first..first + count {
                let ordinal = condition * 9 + offset;
                let key = &keys[ordinal];
                let id =
                    CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())?;
                requests.push(CalibrationRequest {
                    ordinal,
                    case: cases
                        .get(&id)
                        .ok_or_else(|| Error::case("calibration case is absent"))?,
                    level: usize::from(key.level()),
                });
            }
        }
        let launches_before = report.budget.launch_count();
        let responses = runner.reference_batch(&requests, &mut report.budget);
        let response_count = responses.len();
        if response_count > requests.len() {
            report.invalidate_native(Error::Evidence(
                "parallel driver returned extra responses".into(),
            ));
            return Ok(report);
        }
        // A failure-recording run answers a repeat of a failed deck from the
        // record, launching nothing; every other non-reused response launched.
        let launched = responses
            .iter()
            .filter(|response| {
                response.reused_from.is_none()
                    && response
                        .numerical_evidence
                        .as_ref()
                        .is_none_or(|evidence| evidence["kind"] != "failed_deck_not_rerun")
            })
            .count() as u64;
        if !pooled && launched != response_count as u64 {
            report.invalidate_native(Error::Evidence(
                "pair driver returned a reused response".into(),
            ));
            return Ok(report);
        }
        let mut traces: Vec<Option<Trace>> = (0..count * 9).map(|_| None).collect();
        let mut fatal = false;
        let mut selected_request_failure = false;
        for (request, response) in requests.iter().zip(responses) {
            let condition = request.ordinal / 9;
            let record = &mut report.invocations[request.ordinal];
            match response.result {
                Ok(trace) => {
                    record.state = CalibrationInvocationState::Returned {
                        raw_sha256: trace.provenance().raw_sha256().clone(),
                        deck_sha256: trace.provenance().context().deck_sha256().clone(),
                        reused_from_ordinal: response.reused_from,
                    };
                    if response.numerical_evidence.is_some() || response.initiated_cancellation {
                        report.invalidate_native(Error::Evidence(
                            "successful trace has a failure token".into(),
                        ));
                        fatal = true;
                    } else if let Err(error) =
                        verify_response(&trace, request.case, request.level as u8, inputs, profile)
                    {
                        report.invalidate_native(error);
                        fatal = true;
                    } else {
                        traces[request.ordinal - first * 9] = Some(trace);
                        continue;
                    }
                }
                Err(error) => {
                    if let Some(evidence) = response.numerical_evidence {
                        record.state = CalibrationInvocationState::NumericalFailure { evidence };
                        record_failure(
                            &mut report,
                            condition,
                            CalibrationStage::Request,
                            Some(request.level as u8),
                            error,
                        );
                        continue;
                    }
                    record.state = CalibrationInvocationState::Failed {
                        initiated_cancellation: Some(response.initiated_cancellation),
                    };
                    // A cancelled peer may precede or follow the original error
                    // in canonical order. Retain the trigger, while keeping an
                    // independently detected identity failure authoritative.
                    if !matches!(
                        report.failure.as_ref().map(|f| f.stage),
                        Some(CalibrationStage::Identity)
                    ) && (!selected_request_failure || response.initiated_cancellation)
                    {
                        report.failure = Some(CalibrationFailure {
                            stage: CalibrationStage::Request,
                            error,
                        });
                        selected_request_failure = true;
                    }
                    report.budget.poison_after_terminal_failure();
                    fatal = true;
                }
            }
            report.cases[condition].state = CalibrationCaseState::Invalid;
        }
        if !fatal
            && (response_count != requests.len()
                || report.budget.is_poisoned()
                || report.budget.launch_count() != launches_before + launched)
        {
            report.invalidate_native(Error::Evidence(
                "parallel driver omitted a call or its reservation".into(),
            ));
            fatal = true;
        }
        // Even after a hard stop, evaluate any complete, independently checked
        // condition already returned by the other worker. Missing prerequisites
        // leave it incomplete; they never manufacture a numerical result.
        // Conditions are independent pure checks; a pooled window evaluates
        // them concurrently and applies the outcomes in canonical order.
        let evaluate =
            |local: usize| evaluate_condition(&traces[local * 9..(local + 1) * 9], profile);
        let outcomes: Vec<ConditionOutcome> = if pooled {
            // A refused thread evaluates its condition inline instead.
            std::thread::scope(|scope| {
                let handles: Vec<_> = (0..count)
                    .map(|local| {
                        std::thread::Builder::new()
                            .spawn_scoped(scope, move || evaluate(local))
                            .map_err(|_| local)
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| match handle {
                        Ok(handle) => handle.join().expect("condition evaluation panicked"),
                        Err(local) => evaluate(local),
                    })
                    .collect()
            })
        } else {
            (0..count).map(evaluate).collect()
        };
        for (local, outcome) in outcomes.into_iter().enumerate() {
            let condition = first + local;
            for (level, error) in outcome.control_failures {
                record_failure(
                    &mut report,
                    condition,
                    CalibrationStage::Controls,
                    Some(level),
                    error,
                );
            }
            if let Some((result, failures)) = outcome.refinement {
                match result {
                    Ok(reference) => {
                        report.references.push(PreparedModelReference::new(
                            reference,
                            inputs,
                            Arc::clone(&model_profile),
                        ));
                        report.cases[condition].state = CalibrationCaseState::Validated;
                        let retired = runner.retire_validated_condition(
                            report.canonical_condition(condition),
                            report.references.last().expect("just pushed"),
                            &report.invocations[condition * 9..condition * 9 + 9],
                            &mut report.budget,
                        );
                        if let Err(error) = retired {
                            report.invalidate_native(error);
                            fatal = true;
                        }
                    }
                    Err(_) => {
                        for (check, error) in failures {
                            // The refinement API uses Case for numerical budget and
                            // activity failures too. Request identities were already
                            // checked before these immutable traces reached this gate.
                            if matches!(error, Error::Case(_) | Error::Trace(_) | Error::Numeric(_))
                            {
                                record_failure(
                                    &mut report,
                                    condition,
                                    CalibrationStage::Refinement,
                                    None,
                                    Error::Numeric(format!("{check}: {error}")),
                                );
                            } else {
                                report.invalidate_native(error);
                                fatal = true;
                            }
                        }
                    }
                }
            }
        }
        if fatal {
            return Ok(report);
        }
    }
    // A rerun rung keeps rows only; the model is assembled separately.
    if report.canonical_conditions.is_none()
        && report
            .cases
            .iter()
            .all(|case| case.state == CalibrationCaseState::Validated)
        && report.failure.is_none()
    {
        match build_model(&report.references, inputs, profile) {
            Ok(model) => report.model = Some(model),
            Err(error) => {
                report.failure = Some(CalibrationFailure {
                    stage: CalibrationStage::Model,
                    error,
                })
            }
        }
    }
    Ok(report)
}

struct ConditionOutcome {
    control_failures: Vec<(u8, Error)>,
    refinement: Option<(Result<ValidatedReference>, Vec<(String, Error)>)>,
}

fn evaluate_condition(slots: &[Option<Trace>], profile: &ReferenceProfile) -> ConditionOutcome {
    let mut control_failures = Vec::new();
    let mut controls = Vec::new();
    for level in 0..3 {
        if let (Some(event), Some(initial), Some(final_control)) =
            (&slots[level], &slots[3 + level], &slots[6 + level])
        {
            match check_controls(event, initial, final_control, profile) {
                Ok(control) => controls.push(control),
                Err(error) => control_failures.push((level as u8, error)),
            }
        }
    }
    let refinement = (controls.len() == 3).then(|| {
        let levels = std::array::from_fn(|level| slots[level].as_ref().unwrap().clone());
        let controls = controls.try_into().expect("three checked control levels");
        super::super::metrics::check_refinement_collect(&levels, &controls, profile)
    });
    ConditionOutcome {
        control_failures,
        refinement,
    }
}

fn record_failure(
    report: &mut CalibrationReport,
    condition: usize,
    stage: CalibrationStage,
    level: Option<u8>,
    error: Error,
) {
    // Scientific routines emit controlled labels, never rejected input text.
    // Bound local details as well as the per-condition portable record.
    let mut reason = error.to_string();
    if reason.len() > 4096 {
        let mut end = 4096;
        while !reason.is_char_boundary(end) {
            end -= 1;
        }
        reason.truncate(end);
    }
    let case = &mut report.cases[condition];
    case.state = CalibrationCaseState::Invalid;
    case.failures.push(CalibrationNumericalFailure {
        stage,
        level,
        reason,
    });
    if report.failure.is_none() {
        report.failure = Some(CalibrationFailure { stage, error });
    }
}
