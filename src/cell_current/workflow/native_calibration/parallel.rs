use super::*;
use std::{collections::HashSet, sync::atomic::Ordering};

impl NativeCoordinator<'_> {
    pub(super) fn parallel_references(
        &mut self,
        requests: &[CalibrationRequest<'_>],
        budget: &mut AttemptBudget,
    ) -> Vec<CalibrationResponse> {
        let mut responses = Vec::with_capacity(requests.len());
        for pair in requests.chunks(2) {
            let before = match self.measure() {
                Ok(before) => before,
                Err(error) => {
                    responses.push(fatal(error));
                    break;
                }
            };
            let Some(cancel) = self.driver.cancellation_flag() else {
                responses.push(fatal(Error::Process(
                    "parallel driver lacks shared cancellation".into(),
                )));
                break;
            };
            // Allocate both private drivers and reserve both worst-case outputs
            // before starting either child. No shared mutable child budget exists.
            let mut jobs = Vec::with_capacity(pair.len());
            let mut preparation_error = None;
            for request in pair {
                let prepared = (|| {
                    let key = InvocationKey::try_new(
                        InvocationPhase::Calibration,
                        request.case.id().event(),
                        request.case.id().slew_index(),
                        request.case.id().load_index(),
                        request.case.id().kind(),
                        request.level as u8,
                    )?;
                    let driver = self.driver.fork_call(request.ordinal)?;
                    let worker = budget.fork_calibration_call()?;
                    Ok((request, key, driver, worker))
                })();
                match prepared {
                    Ok(job) => jobs.push(job),
                    Err(error) => {
                        preparation_error = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = preparation_error {
                for (_, _, _, worker) in jobs {
                    let _ = budget.join_calibration_call(worker);
                }
                budget.poison_after_terminal_failure();
                responses.push(fatal(error));
                break;
            }
            let inputs = self.inputs;
            let profile = self.profile;
            let admission = self.admission;
            let attempt = self.attempt;
            // Keep each job and budget in the coordinator until the scope joins.
            // A failed OS thread creation must not lose the unstarted reservation.
            let mut jobs: Vec<_> = jobs.into_iter().map(|job| (job, None)).collect();
            let mut spawn_error = None;
            #[cfg(test)]
            let injected_failure = self.fail_worker_spawn_at;
            #[cfg(not(test))]
            let injected_failure: Option<usize> = None;
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for (index, ((request, key, driver, worker), outcome)) in
                    jobs.iter_mut().enumerate()
                {
                    let worker_cancel = Arc::clone(&cancel);
                    let spawned = if injected_failure == Some(index) {
                        Err(std::io::Error::other("synthetic thread creation refusal"))
                    } else {
                        std::thread::Builder::new()
                            .name(format!("calibration-{}", request.ordinal))
                            .spawn_scoped(scope, move || {
                                let completed =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                        if worker_cancel.load(Ordering::SeqCst) {
                                            return Err(Error::Process(
                                                "parallel attempt was cancelled before dispatch"
                                                    .into(),
                                            ));
                                        }
                                        driver.invoke(
                                            inputs,
                                            profile,
                                            admission,
                                            key,
                                            request.case,
                                            worker,
                                            attempt,
                                        )
                                    }));
                                let (result, numerical) = match completed {
                                    Ok(result) => (result, driver.take_numerical_failure()),
                                    Err(_) => (
                                        Err(Error::Process(
                                            "parallel calibration worker panicked".into(),
                                        )),
                                        None,
                                    ),
                                };
                                let initiated_cancellation = result.is_err()
                                    && numerical.is_none()
                                    && !worker_cancel.swap(true, Ordering::SeqCst);
                                *outcome = Some((result, numerical, initiated_cancellation));
                            })
                    };
                    match spawned {
                        Ok(handle) => handles.push(handle),
                        Err(error) => {
                            spawn_error = Some((
                                index,
                                format!("parallel worker thread creation failed: {error}"),
                                !cancel.swap(true, Ordering::SeqCst),
                            ));
                            break;
                        }
                    }
                }
                for handle in handles {
                    if handle.join().is_err() {
                        cancel.store(true, Ordering::SeqCst);
                    }
                }
            });
            let completed = jobs.into_iter().enumerate().map(
                |(index, ((request, key, _driver, worker), outcome))| {
                    let (result, numerical, initiated_cancellation) =
                        outcome.unwrap_or_else(|| {
                            (
                                Err(Error::Process(
                                    spawn_error.as_ref().map(|e| e.1.clone()).unwrap_or_else(
                                        || {
                                            "parallel worker failed before returning its result"
                                                .into()
                                        },
                                    ),
                                )),
                                None,
                                spawn_error.as_ref().is_some_and(|e| e.0 == index && e.2),
                            )
                        });
                    (
                        request,
                        key,
                        worker,
                        result,
                        numerical,
                        initiated_cancellation,
                    )
                },
            );
            let after = self.measure();
            let mut stop = false;
            for (request, key, mut worker, result, numerical, initiated_cancellation) in completed {
                let mut response = match &after {
                    Err(_) => fatal(Error::Approval(
                        "parallel call code identity changed".into(),
                    )),
                    Ok(_)
                        if (result.is_ok() || numerical.is_some())
                            && (worker.launch_count() != 1
                                || worker.spawned_child_count() != 1
                                || worker.is_poisoned()) =>
                    {
                        fatal(Error::Process(
                            "parallel call lacks one completed checked child".into(),
                        ))
                    }
                    Ok(after) => match (result, numerical) {
                        (Ok((proof, trace)), None) => CalibrationResponse {
                            result: self.finish_reference(
                                request.case,
                                &key,
                                &mut worker,
                                proof,
                                trace,
                                &before,
                                after,
                            ),
                            numerical_evidence: None,
                            initiated_cancellation: false,
                            reused_from: None,
                        },
                        (Err(error), Some(mut evidence)) => {
                            match reviewed_r2_code_identity(&before, after, self.review) {
                                Ok(identity) => {
                                    evidence["per_call_code_identity"] =
                                        serde_json::to_value(identity)
                                            .expect("code identity serializes");
                                    CalibrationResponse {
                                        result: Err(error),
                                        numerical_evidence: Some(evidence),
                                        initiated_cancellation: false,
                                        reused_from: None,
                                    }
                                }
                                Err(error) => fatal(error),
                            }
                        }
                        (Err(error), None) => fatal(error),
                        (Ok(_), Some(_)) => fatal(Error::Evidence(
                            "parallel driver returned conflicting results".into(),
                        )),
                    },
                };
                response.initiated_cancellation = initiated_cancellation;
                stop |= response.result.is_err() && response.numerical_evidence.is_none();
                if let Err(error) = budget.join_calibration_call(worker) {
                    stop = true;
                    responses.push(fatal(error));
                } else {
                    responses.push(response);
                }
            }
            if stop {
                cancel.store(true, Ordering::SeqCst);
                budget.poison_after_terminal_failure();
                break;
            }
        }
        responses
    }
}

fn fatal(error: Error) -> CalibrationResponse {
    CalibrationResponse {
        result: Err(error),
        numerical_evidence: None,
        initiated_cancellation: false,
        reused_from: None,
    }
}

enum PooledWork {
    Native,
    Reuse(R2ReusableNativeOutput),
}

struct PooledOutcome {
    result: Result<(R2NativeInvocationProof, Trace)>,
    numerical: Option<serde_json::Value>,
    reusable: Option<R2ReusableNativeOutput>,
    initiated_cancellation: bool,
    // False when cancellation was observed before the job started.
    dispatched: bool,
}

struct PooledJob<'r, 'c> {
    index: usize,
    request: &'r CalibrationRequest<'c>,
    key: InvocationKey,
    work: PooledWork,
    driver: Box<dyn NativeCalibrationDriver + Send>,
    worker: AttemptBudget,
    outcome: Option<PooledOutcome>,
}

impl NativeCoordinator<'_> {
    /// Pooled profile: one window of conditions shares a queue of at most
    /// `POOLED_CALIBRATION_WORKERS` concurrent children. A request whose
    /// rendered deck matches an earlier successful child of this attempt is
    /// answered by re-checking that child's retained outputs instead of
    /// launching ngspice again. Duplicates inside the window wait for their
    /// first occurrence; a duplicate of a failed child runs natively, except
    /// the fixed five-case probe and quarter-profile qualification, which
    /// forbid repeating any native deck. A quarter-profile numerical failure
    /// stops after publishing the whole window, before a later window can retry it.
    /// Code identity is measured before dispatch and after every call of the
    /// window returns, so each call's proof is still bracketed by the
    /// reviewed tree. Responses are returned for every request in order.
    pub(super) fn pooled_references(
        &mut self,
        requests: &[CalibrationRequest<'_>],
        budget: &mut AttemptBudget,
    ) -> Vec<CalibrationResponse> {
        let before = match self.measure() {
            Ok(before) => before,
            Err(error) => return vec![fatal(error)],
        };
        let Some(cancel) = self.driver.cancellation_flag() else {
            return vec![fatal(Error::Process(
                "parallel driver lacks shared cancellation".into(),
            ))];
        };
        let mut first_in_window = HashMap::new();
        let mut decks = Vec::with_capacity(requests.len());
        let mut immediate = Vec::new();
        let mut deferred = Vec::new();
        // Pilot requests whose deck already failed: (request index, source ordinal).
        let mut skipped = Vec::new();
        for (index, request) in requests.iter().enumerate() {
            let deck =
                match render_checked_deck(self.inputs, self.profile, request.case, request.level) {
                    Ok(rendered) => rendered.into_invocation().deck_sha256().as_str().to_owned(),
                    Err(error) => return vec![fatal(error)],
                };
            // A retired switching raw is gone; its deck is never served again.
            if self.retired.decks.contains(&deck) {
                return vec![fatal(Error::Process(
                    "a request repeats the deck of a deleted switching raw".into(),
                ))];
            }
            if matches!(
                self.profile.full51_precision_arm(),
                Some(
                    crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter
                        | crate::cell_current::full51_precision::Arm::ClockTruncationFiveEighth
                        | crate::cell_current::full51_precision::Arm::ClockQuarterGrid
                        | crate::cell_current::full51_precision::Arm::ClockChargeGrid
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
                // These fixed contracts include identical control decks as
                // separate, preplanned fresh calls. Schedule every
                // one before outcomes are known; none is a failure retry.
                immediate.push((index, PooledWork::Native));
            } else if let Some(source) = self.reuse_sources.get(&deck) {
                immediate.push((index, PooledWork::Reuse(source.clone())));
            } else if let Some(&source) = self.failed_sources.get(&deck) {
                skipped.push((index, source));
            } else if let Some(&first) = first_in_window.get(&deck) {
                deferred.push((index, first));
            } else {
                first_in_window.insert(deck.clone(), index);
                immediate.push((index, PooledWork::Native));
            }
            decks.push(deck);
        }
        let mut jobs = match self.prepare_pooled_jobs(requests, immediate, budget) {
            Ok(jobs) => jobs,
            Err(error) => return vec![fatal(error)],
        };
        self.run_pooled_jobs(&mut jobs, &cancel);

        // A later duplicate is answered from its first occurrence only after
        // that child returned a strictly parsed trace and retained outputs.
        let window_sources: HashMap<usize, R2ReusableNativeOutput> = jobs
            .iter()
            .filter_map(|job| {
                let outcome = job.outcome.as_ref()?;
                (outcome.result.is_ok() && outcome.numerical.is_none())
                    .then(|| outcome.reusable.clone().map(|source| (job.index, source)))
                    .flatten()
            })
            .collect();
        // A failure-recording admission (pilot, probe, uneven calibration) keeps
        // going after a recorded (numerical or contained-timeout)
        // failure, but answers that deck's duplicates without a new launch.
        let window_failures: HashSet<usize> = jobs
            .iter()
            .filter(|job| {
                self.admission.records_failures()
                    && matches!(job.work, PooledWork::Native)
                    && job.outcome.as_ref().is_some_and(|outcome| {
                        outcome.result.is_err() && outcome.numerical.is_some()
                    })
            })
            .map(|job| job.index)
            .collect();
        let mut undispatched_error = None;
        if !cancel.load(Ordering::SeqCst) && !deferred.is_empty() {
            let work = deferred
                .iter()
                .filter_map(|&(index, first)| match window_sources.get(&first) {
                    Some(source) => Some((index, PooledWork::Reuse(source.clone()))),
                    None if window_failures.contains(&first) => {
                        skipped.push((index, requests[first].ordinal));
                        None
                    }
                    None if self.profile.five_case_probe()
                        || self.profile.full51_precision_arm().is_some()
                        || self.profile.source_point_calibration_arm()
                            == Some(crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs) => {
                        // Leave this response undispatched and preserve the first
                        // failure. A duplicate is never a new native retry here.
                        undispatched_error = Some(Error::Process(
                            "this exact profile cannot retry a failed duplicate source".into(),
                        ));
                        None
                    }
                    None => Some((index, PooledWork::Native)),
                })
                .collect();
            match self.prepare_pooled_jobs(requests, work, budget) {
                Ok(mut second) => {
                    self.run_pooled_jobs(&mut second, &cancel);
                    jobs.append(&mut second);
                }
                Err(error) => undispatched_error = Some(error),
            }
        }
        // Publish native children before reused calls: a reused call's source
        // may have a later canonical ordinal, because a window dispatches in
        // role/level order (initial controls before final controls).
        jobs.sort_by_key(|job| (matches!(job.work, PooledWork::Reuse(_)), job.index));

        let after = self.measure();
        let mut stop = false;
        let mut published_sources = HashSet::new();
        let mut slots: Vec<Option<CalibrationResponse>> =
            (0..requests.len()).map(|_| None).collect();
        for job in jobs {
            let PooledJob {
                index,
                request,
                key,
                work,
                mut worker,
                outcome,
                ..
            } = job;
            let PooledOutcome {
                result,
                numerical,
                reusable,
                initiated_cancellation,
                ..
            } = outcome.unwrap_or_else(|| PooledOutcome {
                result: Err(Error::Process(
                    "parallel worker failed before returning its result".into(),
                )),
                numerical: None,
                reusable: None,
                initiated_cancellation: false,
                dispatched: false,
            });
            let reused_from = match &work {
                PooledWork::Reuse(source) => Some(source.source_call_ordinal()),
                PooledWork::Native => None,
            };
            let launches = u64::from(reused_from.is_none());
            let mut response = match &after {
                Err(_) => fatal(Error::Approval(
                    "parallel call code identity changed".into(),
                )),
                Ok(_)
                    if (result.is_ok() || numerical.is_some())
                        && (worker.launch_count() != launches
                            || worker.spawned_child_count() != launches
                            || worker.is_poisoned()) =>
                {
                    fatal(Error::Process(
                        "parallel call lacks one completed checked child".into(),
                    ))
                }
                Ok(_)
                    if matches!(&work, PooledWork::Reuse(source)
                        if window_sources.values().any(|s| s.source_call_ordinal() == source.source_call_ordinal())
                            && !published_sources.contains(&source.source_call_ordinal())) =>
                {
                    fatal(Error::Evidence(
                        "reused calibration output's source call was not published".into(),
                    ))
                }
                Ok(after) => match (result, numerical) {
                    (Ok((proof, trace)), None) => CalibrationResponse {
                        result: self.finish_reference(
                            request.case,
                            &key,
                            &mut worker,
                            proof,
                            trace,
                            &before,
                            after,
                        ),
                        numerical_evidence: None,
                        initiated_cancellation: false,
                        reused_from: None,
                    },
                    (Err(error), Some(mut evidence)) => {
                        match reviewed_r2_code_identity(&before, after, self.review) {
                            Ok(identity) => {
                                evidence["per_call_code_identity"] = serde_json::to_value(identity)
                                    .expect("code identity serializes");
                                CalibrationResponse {
                                    result: Err(error),
                                    numerical_evidence: Some(evidence),
                                    initiated_cancellation: false,
                                    reused_from: None,
                                }
                            }
                            Err(error) => fatal(error),
                        }
                    }
                    (Err(error), None) => fatal(error),
                    (Ok(_), Some(_)) => fatal(Error::Evidence(
                        "parallel driver returned conflicting results".into(),
                    )),
                },
            };
            response.initiated_cancellation = initiated_cancellation;
            response.reused_from = reused_from;
            // Quarter qualification stops after this window. The admitted
            // full51 diagnostics complete their fixed fresh calls across both
            // batches. The new clock arm schedules its frozen duplicate controls
            // up front; all other profiles retain the failed-deck retry guard.
            // A failure-recording admission records each failure with its
            // evidence and continues.
            stop |= response.result.is_err()
                && (response.numerical_evidence.is_none()
                    || (!self.admission.is_full51_precision()
                        && !self.admission.records_failures()
                        && self.profile.source_point_calibration_arm() == Some(
                            crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs,
                        )));
            if let Err(error) = budget.join_calibration_call(worker) {
                stop = true;
                slots[index] = Some(fatal(error));
                continue;
            }
            if response.result.is_ok() && reused_from.is_none() {
                if let Some(source) = reusable {
                    published_sources.insert(source.source_call_ordinal());
                    self.reuse_sources.insert(decks[index].clone(), source);
                }
            }
            if self.admission.records_failures()
                && reused_from.is_none()
                && response.result.is_err()
                && response.numerical_evidence.is_some()
            {
                self.failed_sources
                    .insert(decks[index].clone(), request.ordinal);
            }
            slots[index] = Some(response);
        }
        for (index, source_ordinal) in skipped {
            slots[index] = Some(CalibrationResponse {
                result: Err(Error::Process(
                    "pilot request repeats a failed deck and is not retried".into(),
                )),
                numerical_evidence: Some(serde_json::json!({
                    "kind": "failed_deck_not_rerun",
                    "deck_sha256": decks[index],
                    "failed_source_ordinal": source_ordinal,
                })),
                initiated_cancellation: false,
                reused_from: None,
            });
        }
        let responses: Vec<_> = slots
            .into_iter()
            .map(|slot| {
                slot.unwrap_or_else(|| {
                    // Never dispatched because a terminal failure stopped the window.
                    stop = true;
                    fatal(undispatched_error.take().unwrap_or_else(|| {
                        Error::Process(
                            "pooled calibration call was not dispatched after a terminal failure"
                                .into(),
                        )
                    }))
                })
            })
            .collect();
        if stop {
            cancel.store(true, Ordering::SeqCst);
            budget.poison_after_terminal_failure();
        }
        responses
    }

    /// Prepay every job of one phase before any child starts. A failure joins
    /// the reservations already taken and poisons the attempt.
    fn prepare_pooled_jobs<'r, 'c>(
        &mut self,
        requests: &'r [CalibrationRequest<'c>],
        work: Vec<(usize, PooledWork)>,
        budget: &mut AttemptBudget,
    ) -> Result<Vec<PooledJob<'r, 'c>>> {
        let mut jobs = Vec::with_capacity(work.len());
        for (index, work) in work {
            let request = &requests[index];
            let prepared = (|| {
                let key = InvocationKey::try_new(
                    InvocationPhase::Calibration,
                    request.case.id().event(),
                    request.case.id().slew_index(),
                    request.case.id().load_index(),
                    request.case.id().kind(),
                    request.level as u8,
                )?;
                let driver = self.driver.fork_call(request.ordinal)?;
                let worker = match work {
                    PooledWork::Native => budget.fork_calibration_call()?,
                    PooledWork::Reuse(_) => budget.fork_calibration_reuse()?,
                };
                Ok((key, driver, worker))
            })();
            match prepared {
                Ok((key, driver, worker)) => jobs.push(PooledJob {
                    index,
                    request,
                    key,
                    work,
                    driver,
                    worker,
                    outcome: None,
                }),
                Err(error) => {
                    for job in jobs {
                        let _ = budget.join_calibration_call(job.worker);
                    }
                    budget.poison_after_terminal_failure();
                    return Err(error);
                }
            }
        }
        Ok(jobs)
    }

    /// Run jobs from a shared queue; a worker takes the next job as soon as
    /// its previous child finishes. The first non-numerical failure sets the
    /// shared cancellation flag, which stops running children through their
    /// bounded cleanup and turns every later job into a cancelled result.
    fn run_pooled_jobs(&self, jobs: &mut [PooledJob<'_, '_>], cancel: &Arc<AtomicBool>) {
        let inputs = self.inputs;
        let profile = self.profile;
        let admission = self.admission;
        let attempt = self.attempt;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let slots: Vec<std::sync::Mutex<&mut PooledJob<'_, '_>>> =
            jobs.iter_mut().map(std::sync::Mutex::new).collect();
        let workers = crate::cell_current::process::POOLED_CALIBRATION_WORKERS.min(slots.len());
        #[cfg(test)]
        let injected_failure = self.fail_worker_spawn_at;
        #[cfg(not(test))]
        let injected_failure: Option<usize> = None;
        let mut spawn_error = None;
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for worker in 0..workers {
                let (next, slots) = (&next, &slots);
                let spawned = if injected_failure == Some(worker) {
                    Err(std::io::Error::other("synthetic thread creation refusal"))
                } else {
                    std::thread::Builder::new()
                        .name(format!("calibration-pool-{worker}"))
                        .spawn_scoped(scope, move || loop {
                            let Some(slot) = slots.get(next.fetch_add(1, Ordering::SeqCst)) else {
                                break;
                            };
                            let mut job = slot.lock().unwrap_or_else(|e| e.into_inner());
                            let outcome = run_pooled_job(
                                &mut job, inputs, profile, admission, attempt, cancel,
                            );
                            job.outcome = Some(outcome);
                        })
                };
                match spawned {
                    Ok(handle) => handles.push(handle),
                    Err(error) => {
                        spawn_error = Some((
                            format!("parallel worker thread creation failed: {error}"),
                            !cancel.swap(true, Ordering::SeqCst),
                        ));
                        break;
                    }
                }
            }
            for handle in handles {
                if handle.join().is_err() {
                    cancel.store(true, Ordering::SeqCst);
                }
            }
        });
        // Jobs that never started (unreached, or cancelled before dispatch by
        // the refusal) keep their reservation and report the refusal; the
        // first carries the cancellation trigger.
        if let Some((message, mut initiated)) = spawn_error {
            for slot in slots {
                let job = slot.into_inner().unwrap_or_else(|e| e.into_inner());
                if job
                    .outcome
                    .as_ref()
                    .is_none_or(|outcome| !outcome.dispatched)
                {
                    job.outcome = Some(PooledOutcome {
                        result: Err(Error::Process(message.clone())),
                        numerical: None,
                        reusable: None,
                        initiated_cancellation: std::mem::take(&mut initiated),
                        dispatched: false,
                    });
                }
            }
        }
    }
}

fn run_pooled_job(
    job: &mut PooledJob<'_, '_>,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    admission: &NativeAttemptAdmission,
    attempt: &evidence::Attempt,
    cancel: &Arc<AtomicBool>,
) -> PooledOutcome {
    let PooledJob {
        request,
        key,
        work,
        driver,
        worker,
        ..
    } = job;
    if cancel.load(Ordering::SeqCst) {
        return PooledOutcome {
            result: Err(Error::Process(
                "parallel attempt was cancelled before dispatch".into(),
            )),
            numerical: None,
            reusable: None,
            initiated_cancellation: false,
            dispatched: false,
        };
    }
    let completed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match work {
        PooledWork::Native => driver.invoke(
            inputs,
            profile,
            admission,
            key,
            request.case,
            worker,
            attempt,
        ),
        PooledWork::Reuse(source) => {
            driver.reuse(inputs, profile, key, request.case, source, worker, attempt)
        }
    }));
    let (result, numerical, reusable) = match completed {
        Ok(result) => (
            result,
            driver.take_numerical_failure(),
            driver.take_reusable(),
        ),
        Err(_) => (
            Err(Error::Process(
                "parallel calibration worker panicked".into(),
            )),
            None,
            None,
        ),
    };
    let initiated_cancellation =
        result.is_err() && numerical.is_none() && !cancel.swap(true, Ordering::SeqCst);
    PooledOutcome {
        result,
        numerical,
        reusable,
        initiated_cancellation,
        dispatched: true,
    }
}
