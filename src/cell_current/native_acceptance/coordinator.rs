//! All 336 saved predictions precede the first reference. The main pass keeps
//! at most four conditions and four checked native children resident; on the
//! uneven grid, up to 16 conditions awaiting a retry also keep their returned
//! control traces. No model is here.
use super::{contract::digest, preparation::PreparedPredictions};
use crate::cell_current::{
    events,
    evidence::{Attempt, MAX_SUMMARY_BYTES},
    metrics::proposed_acceptance::{self, ComparisonOutcome},
    process::AttemptBudget,
    trace::check_controls,
    types::Prediction,
    workflow::acceptance_driver::{retry_ordinal, AcceptanceDriver, RequestCheck, MAIN_CALLS},
    Case, CaseId, CaseKind, Error, InputManifest, InvocationKey, InvocationPhase, ReferenceProfile,
    Result, Trace,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

pub(super) trait Guard: RequestCheck {
    fn boundary(&self) -> Result<()>;
    fn consume_catalogue(&self) -> Result<()>;
}

struct PublishedCheck<'a> {
    guard: &'a dyn Guard,
    attempt: &'a Attempt,
    predictions: &'a [Vec<u8>],
    index: &'a [u8],
}
impl RequestCheck for PublishedCheck<'_> {
    fn verify(&self, i: usize, key: &crate::cell_current::InvocationKey) -> Result<String> {
        let identity = self.guard.verify(i, key)?;
        self.attempt
            .verify_acceptance_artifact("predictions/index.json", &digest(self.index))?;
        self.attempt.verify_acceptance_artifact(
            &format!("predictions/case-{i:04}.json"),
            &digest(&self.predictions[i]),
        )?;
        Ok(identity)
    }
}

pub(super) fn publish(
    attempt: &Attempt,
    budget: &mut AttemptBudget,
    path: &str,
    bytes: &[u8],
) -> Result<()> {
    budget.reserve_proposed_acceptance_artifact(bytes.len() as u64)?;
    attempt.write_new(Path::new(path), bytes)
}

/// Error text kept in the summary is bounded so a failure cannot exhaust the
/// summary cap.
const MAX_ERROR_CHARS: usize = 512;

fn error_text(error: &Error) -> String {
    error.to_string().chars().take(MAX_ERROR_CHARS).collect()
}

/// Every terminal failure is kept in the order it was observed. The first one
/// is the stopping cause. Later ones are often consequences of it, for
/// example the guard rejecting the cancellation that the first failure set,
/// and must never replace it.
#[derive(Default)]
struct Failures(Vec<Value>);

impl Failures {
    fn record(&mut self, reason: &str, error: Option<String>) {
        self.0.push(json!({"reason":reason,"error":error}));
    }
    fn is_some(&self) -> bool {
        !self.0.is_empty()
    }
    fn first(&self) -> Option<&Value> {
        self.0.first().map(|failure| &failure["reason"])
    }
}

pub(super) fn encode(value: &impl serde::Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(value)
        .map_err(|_| Error::Evidence("acceptance record could not serialize".into()))
}

/// What the uneven grid's held-out run adds to the 7 x 7 protocol
/// (`docs/development/uneven-grid-held-out-design.md`). The 7 x 7 runs pass
/// `None`: every failed request stops dispatch.
pub(super) struct UnevenPlan {
    /// The held-out policy with each fixed retry rung applied, in order.
    pub retries: Vec<ReferenceProfile>,
    /// Case indices graded and reported apart from the main result.
    pub fill_adjacent: Vec<usize>,
    /// Retries run only when at most this many conditions need one.
    pub maximum_retried_conditions: usize,
}

struct Request<'r> {
    ordinal: usize,
    key: &'r InvocationKey,
    case: &'r Case,
    profile: &'r ReferenceProfile,
}

/// A request's result. A failure carries its problem number, the error and,
/// when the run records such failures, the driver's failure record.
type Answer = std::result::Result<Trace, (Option<usize>, Error, Option<Value>)>;

/// Dispatch at most four requests on checked native children. A recorded
/// failure leaves its siblings running; any other failure cancels them.
#[allow(clippy::too_many_arguments)]
fn dispatch(
    requests: &[Request<'_>],
    inputs: &InputManifest,
    attempt: &Attempt,
    budget: &mut AttemptBudget,
    driver: &dyn AcceptanceDriver,
    request_check: &dyn RequestCheck,
    cancel: &AtomicBool,
    record_failures: bool,
) -> Result<(Vec<(usize, Answer)>, Vec<(usize, String)>)> {
    // Every batch problem takes a number when it happens. A failing
    // worker takes its number before it cancels its siblings, so the
    // original cause sorts ahead of the cancellations it caused.
    let order = AtomicUsize::new(0);
    let order = &order;
    let next = || order.fetch_add(1, Ordering::SeqCst);
    std::thread::scope(|scope| {
        let mut pending = Vec::new();
        let mut handles = Vec::new();
        // Each entry explains why dispatch or accounting stopped.
        let mut stopped: Vec<(usize, String)> = Vec::new();
        for request in requests {
            let ordinal = request.ordinal;
            if cancel.load(Ordering::SeqCst) {
                stopped.push((
                    next(),
                    format!("ordinal {ordinal}: cancelled before dispatch"),
                ));
                break;
            }
            let child = match driver.fork(ordinal) {
                Ok(child) => child,
                Err(error) => {
                    stopped.push((next(), format!("ordinal {ordinal}: {}", error_text(&error))));
                    cancel.store(true, Ordering::SeqCst);
                    break;
                }
            };
            let worker = match budget.fork_calibration_call() {
                Ok(worker) => worker,
                Err(error) => {
                    stopped.push((next(), format!("ordinal {ordinal}: {}", error_text(&error))));
                    cancel.store(true, Ordering::SeqCst);
                    break;
                }
            };
            // Spawn failure leaves this prepaid worker in its slot so
            // the parent can always join its accounting.
            let slot = Arc::new(Mutex::new(Some((worker, child))));
            let take = Arc::clone(&slot);
            pending.push((ordinal, slot));
            let (key, case, profile) = (request.key, request.case, request.profile);
            let handle = std::thread::Builder::new()
                .name(format!("acceptance-{ordinal}"))
                .spawn_scoped(scope, move || {
                    let (mut worker, mut child) = take
                        .lock()
                        .expect("acceptance worker slot")
                        .take()
                        .expect("one worker");
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let trace = child.invoke(
                            inputs,
                            profile,
                            key,
                            case,
                            &mut worker,
                            attempt,
                            request_check,
                        )?;
                        crate::cell_current::calibration::verify_response(
                            &trace,
                            case,
                            key.level(),
                            inputs,
                            profile,
                        )?;
                        Ok(trace)
                    }))
                    .unwrap_or_else(|_| Err(Error::Process("acceptance worker panicked".into())));
                    let recorded = match &result {
                        Err(_) if record_failures => child.take_recorded_failure(),
                        _ => None,
                    };
                    let failed = (result.is_err() && recorded.is_none()).then(next);
                    if failed.is_some() {
                        child.cancellation().store(true, Ordering::SeqCst);
                    }
                    (
                        ordinal,
                        worker,
                        result.map_err(|error| (failed, error, recorded)),
                    )
                });
            match handle {
                Ok(handle) => handles.push(handle),
                Err(error) => {
                    stopped.push((
                        next(),
                        format!("ordinal {ordinal}: worker thread could not spawn: {error}"),
                    ));
                    cancel.store(true, Ordering::SeqCst);
                    break;
                }
            }
        }
        let mut results = Vec::new();
        for handle in handles {
            match handle.join() {
                Ok((ordinal, worker, result)) => {
                    if let Err(error) = budget.join_calibration_call(worker) {
                        stopped
                            .push((next(), format!("ordinal {ordinal}: {}", error_text(&error))));
                    }
                    results.push((ordinal, result));
                }
                Err(_) => {
                    stopped.push((next(), "worker thread could not be joined".into()));
                    cancel.store(true, Ordering::SeqCst);
                }
            }
        }
        for (ordinal, slot) in pending {
            if let Some((worker, _)) = slot
                .lock()
                .map_err(|_| Error::Process("acceptance worker slot poisoned".into()))?
                .take()
            {
                let _ = budget.join_calibration_call(worker);
                stopped.push((next(), format!("ordinal {ordinal}: worker could not start")));
                results.push((
                    ordinal,
                    Err((
                        None,
                        Error::Process("acceptance worker could not start".into()),
                        None,
                    )),
                ));
            }
        }
        Ok::<_, Error>((results, stopped))
    })
}

/// Record a batch's answers. Returned traces and recorded failures go to
/// `answers`; every other problem becomes a stopping failure, in order.
fn settle(
    batch: Result<(Vec<(usize, Answer)>, Vec<(usize, String)>)>,
    record: &mut dyn FnMut(usize, &std::result::Result<&Trace, (&str, &Option<Value>)>),
    answers: &mut BTreeMap<usize, Trace>,
    failure: &mut Failures,
    cancel: &AtomicBool,
) {
    match batch {
        Ok((returned, stopped)) => {
            let mut problems: Vec<(usize, &str, String)> = stopped
                .into_iter()
                .map(|(at, reason)| (at, "native_dispatch_or_accounting_failed", reason))
                .collect();
            for (ordinal, result) in returned {
                match result {
                    Ok(trace) => {
                        record(ordinal, &Ok(&trace));
                        answers.insert(ordinal, trace);
                    }
                    Err((at, error, recorded)) => {
                        let error = error_text(&error);
                        record(ordinal, &Err((&error, &recorded)));
                        if recorded.is_none() {
                            problems.push((
                                at.unwrap_or(usize::MAX),
                                "checked_native_request_failed",
                                format!("ordinal {ordinal}: {error}"),
                            ));
                        }
                    }
                }
            }
            problems.sort_by_key(|(at, _, _)| *at);
            for (_, reason, error) in problems {
                failure.record(reason, Some(error));
            }
        }
        Err(error) => {
            failure.record("native_dispatch_failed", Some(error_text(&error)));
            cancel.store(true, Ordering::SeqCst);
        }
    }
}

/// A recorded failure's fields longer than this are kept once in `shared`
/// under their hash, so thousands of failures cannot overflow the summary.
const SHARED_FIELD_BYTES: usize = 256;

fn request_record(
    key: &InvocationKey,
    result: &std::result::Result<&Trace, (&str, &Option<Value>)>,
    shared: &mut BTreeMap<String, Value>,
) -> Result<Value> {
    Ok(match result {
        Ok(trace) => json!({"key":key,"state":"returned",
            "raw_sha256":trace.provenance().raw_sha256(),"deck_sha256":trace.provenance().context().deck_sha256()}),
        Err((error, None)) => json!({"key":key,"state":"failed","error":error}),
        Err((error, Some(failure))) => {
            let mut compact = serde_json::Map::new();
            for (name, value) in failure.as_object().into_iter().flatten() {
                let bytes = encode(value)?;
                if bytes.len() > SHARED_FIELD_BYTES {
                    let hash = digest(&bytes).as_str().to_owned();
                    compact.insert(format!("{name}_sha256"), hash.clone().into());
                    shared.entry(hash).or_insert_with(|| value.clone());
                } else {
                    compact.insert(name.clone(), value.clone());
                }
            }
            json!({"key":key,"state":"failed_recorded","error":error,"failure":compact})
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    prepared: PreparedPredictions,
    attempt: &Attempt,
    mut budget: AttemptBudget,
    driver: &mut dyn AcceptanceDriver,
    guard: &dyn Guard,
    governing: Value,
    uneven: Option<&UnevenPlan>,
) -> Result<(i32, Vec<u8>)> {
    guard.boundary()?;
    if prepared.predictions.len() != 336 || prepared.encoded.len() != 336 {
        return Err(Error::approval(
            "acceptance prediction inventory is incomplete",
        ));
    }
    if uneven.is_some_and(|plan| {
        plan.fill_adjacent.iter().any(|&i| i >= 336)
            || plan.retries.iter().any(|retry| {
                retry.profile_sha256() != profile.profile_sha256()
                    || retry.acceptance_retry().is_none()
            })
    }) {
        return Err(Error::approval("uneven held-out plan is inconsistent"));
    }
    for (i, bytes) in prepared.encoded.iter().enumerate() {
        publish(
            attempt,
            &mut budget,
            &format!("predictions/case-{i:04}.json"),
            bytes,
        )?;
    }
    publish(
        attempt,
        &mut budget,
        "predictions/index.json",
        &prepared.index,
    )?;
    let mut bindings = attempt.calibration_artifact_bindings()?;
    attempt.verify_acceptance_artifacts(&bindings)?;
    guard.boundary()?;
    budget.check_deadline()?;
    // This irreversible ledger is separate from the label and contract. It is
    // consumed even if the very first native child subsequently fails.
    guard.consume_catalogue()?;
    let request_check = PublishedCheck {
        guard,
        attempt,
        predictions: &prepared.encoded,
        index: &prepared.index,
    };
    let request_check = &request_check;

    let cases = events::cases(inputs, CaseKind::HeldOut)?;
    let mut case_map = BTreeMap::new();
    for role in [
        CaseKind::HeldOut,
        CaseKind::HeldOutInitialControl,
        CaseKind::HeldOutFinalControl,
    ] {
        for case in events::cases(inputs, role)? {
            case_map.insert(case.id().clone(), case);
        }
    }
    let inventory = events::invocation_inventory(InvocationPhase::Acceptance)?;
    if inventory.keys().len() != MAIN_CALLS {
        return Err(Error::case("acceptance inventory changed"));
    }
    let mut records: Vec<Value> = inventory
        .keys()
        .iter()
        .map(|key| json!({"key":key,"state":"not_run"}))
        .collect();
    let mut rows: Vec<Value> = cases
        .iter()
        .map(|case| json!({"case_id":case.id(),"outcome":"invalid","reason":"not_run"}))
        .collect();
    let mut failure = Failures::default();
    let cancel = driver.cancellation();
    let record_failures = uneven.is_some();
    // Conditions a retry may still fix, with their six main-pass controls.
    // Controls are kept only while the count stays within the retry limit.
    let mut retry: Vec<(usize, Vec<Trace>)> = Vec::new();
    let mut retry_needed = 0_usize;
    let mut retry_peak = 0_usize;
    let mut shared = BTreeMap::new();
    let mut record_error: Option<Error> = None;
    for window in (0..336).step_by(4) {
        if failure.is_some() {
            break;
        }
        let mut answers = BTreeMap::new();
        for base in (window * 9..(window + 4) * 9).step_by(4) {
            if failure.is_some() {
                break;
            }
            let mut requests = Vec::new();
            for ordinal in base..base + 4 {
                let key = &inventory.keys()[ordinal];
                let case =
                    CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())
                        .map_err(|error| format!("ordinal {ordinal}: {}", error_text(&error)))
                        .and_then(|id| {
                            case_map.get(&id).ok_or_else(|| {
                                format!("ordinal {ordinal}: held-out case is missing")
                            })
                        });
                match case {
                    Ok(case) => requests.push(Request {
                        ordinal,
                        key,
                        case,
                        profile,
                    }),
                    Err(reason) => {
                        failure.record("native_dispatch_or_accounting_failed", Some(reason));
                        cancel.store(true, Ordering::SeqCst);
                        break;
                    }
                }
            }
            if failure.is_some() {
                break;
            }
            let batch = dispatch(
                &requests,
                inputs,
                attempt,
                &mut budget,
                &*driver,
                request_check,
                &cancel,
                record_failures,
            );
            let mut record =
                |ordinal: usize, result: &std::result::Result<&Trace, (&str, &Option<Value>)>| {
                    match request_record(&inventory.keys()[ordinal], result, &mut shared) {
                        Ok(row) => records[ordinal] = row,
                        Err(error) => record_error = Some(error),
                    }
                };
            settle(batch, &mut record, &mut answers, &mut failure, &cancel);
        }
        for i in window..window + 4 {
            let group: Vec<Option<&Trace>> = (i * 9..i * 9 + 9).map(|o| answers.get(&o)).collect();
            if group.iter().all(Option::is_some) {
                let checked = group.iter().map(|t| t.unwrap()).collect::<Vec<_>>();
                let (row, eligible) = grade(&checked, &prepared.predictions[i], profile);
                rows[i] = row;
                if let Some(plan) = uneven.filter(|_| eligible) {
                    retry_needed += 1;
                    if retry_needed <= plan.maximum_retried_conditions {
                        retry.push((i, checked[3..].iter().map(|t| (*t).clone()).collect()));
                        retry_peak = retry_peak.max(retry.len());
                    } else {
                        retry = Vec::new();
                    }
                }
            } else if uneven.is_some()
                && !failure.is_some()
                && (i * 9..i * 9 + 9)
                    .all(|o| answers.contains_key(&o) || records[o]["state"] == "failed_recorded")
            {
                let failed: Vec<usize> = (i * 9..i * 9 + 9)
                    .filter(|o| !answers.contains_key(o))
                    .collect();
                rows[i] = json!({"case_id":cases[i].id(),"outcome":"invalid",
                    "reason":"reference_simulation_failed","failed_ordinals":failed});
                if let Some(plan) = uneven.filter(|_| failed.iter().all(|o| o % 9 < 3)) {
                    retry_needed += 1;
                    if retry_needed <= plan.maximum_retried_conditions {
                        retry.push((
                            i,
                            (i * 9 + 3..i * 9 + 9)
                                .map(|o| answers[&o].clone())
                                .collect(),
                        ));
                        retry_peak = retry_peak.max(retry.len());
                    } else {
                        retry = Vec::new();
                    }
                }
            }
        }
        if let Some(error) = record_error.take() {
            failure.record("request_record_failed", Some(error_text(&error)));
            cancel.store(true, Ordering::SeqCst);
        }
        if let Err(error) = budget.check_deadline().and_then(|_| guard.boundary()) {
            failure.record("deadline_or_identity_changed", Some(error_text(&error)));
        }
        bindings = attempt.calibration_artifact_bindings()?;
        if let Err(error) = attempt.verify_acceptance_artifacts(&bindings) {
            failure.record("retained_artifact_changed", Some(error_text(&error)));
        }
    }
    // Retries: each rung runs the remaining conditions' event calls at all
    // three levels; a condition takes the first rung whose reference passes
    // the precision rule. The model comparison never selects a rung.
    let mut retry_records: Vec<Value> = Vec::new();
    let mut retry_dispatched = 0_u64;
    let mut retry_state = Value::Null;
    if let Some(plan) = uneven {
        let ran = !failure.is_some()
            && retry_needed > 0
            && retry_needed <= plan.maximum_retried_conditions;
        retry_state = json!({"needed":retry_needed,"maximum_conditions":plan.maximum_retried_conditions,
            "ran":ran,"peak_retained_conditions":retry_peak});
        if !ran {
            retry.clear();
        }
        let mut attempts: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
        for (r, rung_profile) in plan.retries.iter().enumerate() {
            if retry.is_empty() || failure.is_some() {
                break;
            }
            let rung = rung_profile
                .acceptance_retry()
                .map(|rung| rung.id.to_string())
                .unwrap_or_default();
            let mut requests = Vec::new();
            for (i, _) in &retry {
                for level in 0..3 {
                    let key = &inventory.keys()[i * 9 + level];
                    if key.kind() != CaseKind::HeldOut
                        || usize::from(key.level()) != level
                        || key.event() != cases[*i].id().event()
                    {
                        return Err(Error::case("acceptance inventory order changed"));
                    }
                    requests.push(Request {
                        ordinal: retry_ordinal(r, *i, level),
                        key,
                        case: &cases[*i],
                        profile: rung_profile,
                    });
                }
            }
            let mut answers = BTreeMap::new();
            for batch in requests.chunks(4) {
                if failure.is_some() {
                    break;
                }
                retry_dispatched += batch.len() as u64;
                let result = dispatch(
                    batch,
                    inputs,
                    attempt,
                    &mut budget,
                    &*driver,
                    request_check,
                    &cancel,
                    record_failures,
                );
                let mut record = |ordinal: usize, result: &std::result::Result<&Trace, (&str, &Option<Value>)>| {
                    let request = batch.iter().find(|q| q.ordinal == ordinal).expect("dispatched request");
                    match request_record(request.key, result, &mut shared) {
                        Ok(mut row) => {
                            row["ordinal"] = ordinal.into();
                            row["rung"] = rung.clone().into();
                            retry_records.push(row);
                        }
                        Err(error) => record_error = Some(error),
                    }
                };
                settle(result, &mut record, &mut answers, &mut failure, &cancel);
                if let Some(error) = record_error.take() {
                    failure.record("request_record_failed", Some(error_text(&error)));
                    cancel.store(true, Ordering::SeqCst);
                }
                if let Err(error) = budget.check_deadline().and_then(|_| guard.boundary()) {
                    failure.record("deadline_or_identity_changed", Some(error_text(&error)));
                }
            }
            if failure.is_some() {
                break;
            }
            let mut remaining = Vec::new();
            for (i, controls) in retry {
                let levels: Vec<Option<&Trace>> = (0..3)
                    .map(|l| answers.get(&retry_ordinal(r, i, l)))
                    .collect();
                let attempt_row = if levels.iter().all(Option::is_some) {
                    let checked: Vec<&Trace> = levels
                        .iter()
                        .map(|t| t.unwrap())
                        .chain(controls.iter())
                        .collect();
                    let (row, eligible) = grade(&checked, &prepared.predictions[i], rung_profile);
                    if !eligible {
                        let mut row = row;
                        row["retry_rung"] = rung.clone().into();
                        row["main_pass"] = rows[i].clone();
                        row["earlier_retries"] = attempts.remove(&i).unwrap_or_default().into();
                        rows[i] = row;
                        continue;
                    }
                    json!({"rung":rung,"reason":row["reason"],"precision":row["precision"]})
                } else {
                    json!({"rung":rung,"reason":"reference_simulation_failed"})
                };
                attempts.entry(i).or_default().push(attempt_row);
                remaining.push((i, controls));
            }
            retry = remaining;
        }
        for (i, list) in attempts {
            rows[i]["retries"] = list.into();
        }
        bindings = attempt.calibration_artifact_bindings()?;
        if let Err(error) = attempt.verify_acceptance_artifacts(&bindings) {
            failure.record("retained_artifact_changed", Some(error_text(&error)));
        }
    }
    if failure.is_some() {
        cancel.store(true, Ordering::SeqCst);
        budget.poison_after_terminal_failure();
    }
    match driver.close() {
        Ok(closure) => {
            publish(
                attempt,
                &mut budget,
                "native-files.json",
                &encode(&closure.files)?,
            )?;
            publish(
                attempt,
                &mut budget,
                "native-directories.json",
                &encode(&closure.directories)?,
            )?;
        }
        Err(error) => {
            failure.record("native_tree_closure_failed", Some(error_text(&error)));
            budget.poison_after_terminal_failure();
        }
    }
    if let Err(error) = budget.check_deadline().and_then(|_| guard.boundary()) {
        failure.record(
            "terminal_deadline_or_identity_changed",
            Some(error_text(&error)),
        );
    }
    let returned = records
        .iter()
        .filter(|row| row["state"] == "returned")
        .count();
    let recorded = records
        .iter()
        .filter(|row| row["state"] == "failed_recorded")
        .count();
    // Fill-adjacent conditions are graded but stay outside the main result.
    let separate = uneven
        .map(|plan| plan.fill_adjacent.as_slice())
        .unwrap_or(&[]);
    let main = || {
        rows.iter()
            .enumerate()
            .filter(|(i, _)| !separate.contains(i))
            .map(|(_, row)| row)
    };
    let invalid = main().filter(|row| row["outcome"] == "invalid").count();
    let mismatches = main().filter(|row| row["outcome"] == "fail").count();
    let outcome = if failure.is_some()
        || invalid > 0
        || returned + recorded != MAIN_CALLS
        || budget.spawned_child_count() != MAIN_CALLS as u64 + retry_dispatched
    {
        "invalid"
    } else if mismatches > 0 {
        "fail"
    } else {
        "pass"
    };
    // The uneven summary lists each case compactly; its full report is the
    // published, hash-bound case file (a full row is about 19 KB).
    let mut compact_cases = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let path = format!("cases/case-{i:04}.json");
        let bytes = encode(row)?;
        publish(attempt, &mut budget, &path, &bytes)?;
        let mut compact = json!({"index":i,"case_id":row["case_id"],"outcome":row["outcome"],
            "fill_adjacent":separate.contains(&i),"report":path,"report_sha256":digest(&bytes)});
        for field in ["reason", "retry_rung"] {
            if !row[field].is_null() {
                compact[field] = row[field].clone();
            }
        }
        compact_cases.push(compact);
    }
    bindings = attempt.calibration_artifact_bindings()?;
    attempt.verify_acceptance_artifacts(&bindings)?;
    let mut summary = json!({"format":"powerscope-native-full54-acceptance-result-v1",
        "phase":"acceptance","attempt":attempt.label(),"outcome":outcome,
        "accuracy_claim":"automatic_result_pending_independent_evidence_review",
        "accepted_library_updated":false,"governing":governing,"conditions":336,
        "returned_requests":returned,"spawned_native_children":budget.spawned_child_count(),
        "aliases":0,"mismatches":mismatches,"invalid_conditions":invalid,
        "terminal_failure":failure.first(),"failures":failure.0,
        "cases":rows,"invocations":records,"artifact_sha256":bindings});
    if uneven.is_some() {
        summary["format"] = "powerscope-native-uneven-grid-acceptance-result-v1".into();
        summary["main_conditions"] = (336 - separate.len()).into();
        summary["recorded_request_failures"] = recorded.into();
        summary["fill_adjacent"] = separate
            .iter()
            .map(|&i| compact_cases[i].clone())
            .collect::<Vec<_>>()
            .into();
        summary["cases"] = compact_cases.into();
        summary["retries"] = retry_state;
        summary["retry_invocations"] = retry_records.into();
        summary["recorded_failure_shared"] = serde_json::to_value(&shared)
            .map_err(|_| Error::Evidence("acceptance record could not serialize".into()))?;
    }
    let summary = encode(&summary)?;
    if summary.len() > MAX_SUMMARY_BYTES {
        return Err(Error::Evidence("acceptance summary exceeds cap".into()));
    }
    budget.reserve_terminal_summary(summary.len() as u64)?;
    // Recheck after serialization and publication preparation. A failure here
    // leaves an incomplete consumed attempt; it can never publish PASS.
    if outcome != "invalid" {
        guard.boundary()?;
        budget.check_deadline()?;
    }
    attempt.publish_software_acceptance(&bindings, &summary)?;
    Ok((
        match outcome {
            "pass" => 0,
            "fail" => 1,
            _ => 2,
        },
        summary,
    ))
}

/// Grade one condition from its nine traces (event, initial and final
/// controls, each at levels 0-2). The flag is true when the reference itself
/// failed, before any comparison with the prediction: only then may a retry
/// rung replace the event traces.
fn grade(traces: &[&Trace], prediction: &Prediction, profile: &ReferenceProfile) -> (Value, bool) {
    match evaluate(traces, prediction, profile) {
        Ok(Graded::Row(row)) => (row, false),
        Ok(Graded::ReferenceFailed(row)) => (row, true),
        Err((stage, _)) => (
            json!({"case_id":prediction.case_id(),"outcome":"invalid","reason":"reference_or_metric_invalid"}),
            stage == Stage::Reference,
        ),
    }
}

enum Graded {
    Row(Value),
    ReferenceFailed(Value),
}

#[derive(PartialEq, Eq)]
enum Stage {
    Reference,
    Comparison,
}

fn evaluate(
    traces: &[&Trace],
    prediction: &Prediction,
    profile: &ReferenceProfile,
) -> std::result::Result<Graded, (Stage, Error)> {
    let reference = |error| (Stage::Reference, error);
    let controls = (0..3)
        .map(|l| check_controls(traces[l], traces[3 + l], traces[6 + l], profile))
        .collect::<Result<Vec<_>>>()
        .map_err(reference)?;
    let controls = std::array::from_fn(|l| controls[l].clone());
    let levels = std::array::from_fn(|l| traces[l].clone());
    let assessment =
        proposed_acceptance::assess_reference(&levels, &controls, profile).map_err(reference)?;
    let precision = serde_json::to_value(assessment.precision())
        .map_err(|_| reference(Error::Evidence("precision serialization failed".into())))?;
    let reference = match assessment.into_validated() {
        Ok(reference) => reference,
        Err(_) => {
            return Ok(Graded::ReferenceFailed(
                json!({"case_id":prediction.case_id(),"outcome":"invalid","reason":"reference_precision_failed","precision":precision}),
            ))
        }
    };
    let comparison = |error| (Stage::Comparison, error);
    let trace = reference.finest_trace();
    let window = profile
        .event_grid(prediction.case_id().event())
        .map_err(comparison)?
        .analysis_window();
    let comparison = proposed_acceptance::compare_curves(
        prediction.supply_current_a(),
        prediction.endpoints(),
        trace.supply_current_a(),
        trace.endpoints(),
        window,
    )
    .map_err(comparison)?;
    let outcome = match comparison.outcome {
        ComparisonOutcome::Pass => "pass",
        ComparisonOutcome::Mismatch => "fail",
        ComparisonOutcome::InvalidReference => "invalid",
    };
    Ok(Graded::Row(
        json!({"case_id":prediction.case_id(),"outcome":outcome,"precision":precision,"diagnostics":reference.diagnostics(),"comparison":comparison}),
    ))
}
