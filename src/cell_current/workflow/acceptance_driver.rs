//! Reuse checked R2 child containment, diagnostics, raw parsing and exact
//! staging cleanup for the separate held-out coordinator. Never reuse a call.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
#[path = "acceptance_closure.rs"]
mod closure;
pub(crate) use closure::NativeClosure;

/// Ordinals below this are the main pass, nine calls per condition in
/// inventory order. A retry of condition `i` at rung `r` and level `l` is
/// `MAIN_CALLS + 1008 r + 3 i + l`, so every native call keeps a unique
/// ordinal (and call directory) that also names its condition.
pub(crate) const MAIN_CALLS: usize = 3024;

pub(crate) fn retry_ordinal(rung: usize, case: usize, level: usize) -> usize {
    MAIN_CALLS + 1008 * rung + 3 * case + level
}

pub(crate) fn case_index(ordinal: usize) -> usize {
    if ordinal < MAIN_CALLS {
        ordinal / 9
    } else {
        ((ordinal - MAIN_CALLS) % 1008) / 3
    }
}

/// A recorded failed call's retained deck and raw identity.
pub(crate) struct FailedCall {
    pub deck: Sha256,
    // `None`: the failed child left no raw file, which must stay absent.
    pub raw: Option<Sha256>,
}

impl FailedCall {
    fn from_record(record: &serde_json::Value) -> Result<Self> {
        let hash = |value: &serde_json::Value| {
            value
                .as_str()
                .ok_or_else(|| Error::Evidence("recorded failure lacks its identities".into()))
                .and_then(|text| Sha256::try_new(text.to_owned(), "recorded failure identity"))
        };
        Ok(Self {
            deck: hash(&record["deck_sha256"])?,
            raw: match &record["raw_sha256"] {
                serde_json::Value::Null => None,
                value => Some(hash(value)?),
            },
        })
    }
}

pub(crate) struct NativeCall {
    pub trace: Trace,
    proof: R2NativeInvocationProof,
}

pub(crate) trait RequestCheck: Sync {
    fn verify(&self, case_index: usize, key: &InvocationKey) -> Result<String>;
}

pub(crate) trait AcceptanceDriver: Send {
    fn reserve(&mut self, label: &str) -> Result<()>;
    fn fork(&self, ordinal: usize) -> Result<Box<dyn AcceptanceDriver>>;
    fn invoke(
        &mut self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        key: &InvocationKey,
        case: &Case,
        budget: &mut AttemptBudget,
        attempt: &evidence::Attempt,
        check: &dyn RequestCheck,
    ) -> Result<Trace>;
    fn cancellation(&self) -> Arc<AtomicBool>;
    fn close(&self) -> Result<NativeClosure>;
    /// After a failed `invoke`: the record of a contained timeout, the exact
    /// solver-abort transcript or a numerical failure, when this run records
    /// them (the uneven grid's held-out run only). Any other failure stops.
    fn take_recorded_failure(&mut self) -> Option<serde_json::Value> {
        None
    }
}

pub(crate) struct CheckedAcceptanceDriver {
    driver: CheckedR2NativeReadinessDriver,
    admission: NativeAttemptAdmission,
    invoked: Arc<Mutex<BTreeSet<usize>>>,
    returned: Arc<Mutex<BTreeMap<usize, (Sha256, Sha256)>>>,
    // Recorded failures: the deck and the observed raw (or its absence) that
    // the terminal closure must still find unchanged.
    failed: Arc<Mutex<BTreeMap<usize, FailedCall>>>,
    prefix_anchor: Option<Arc<evidence::ReadAnchor>>,
    raw_byte_cap: usize,
}

impl CheckedAcceptanceDriver {
    pub(crate) fn new(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue: crate::cell_current::types::NativeAttemptIssueStatus,
        approval: &crate::cell_current::native_acceptance::NativeAcceptanceApproval,
        interrupted: Arc<AtomicBool>,
    ) -> Result<Self> {
        let admission = if profile.uneven_acceptance() {
            NativeAttemptAdmission::try_new_uneven_acceptance(inputs, profile, issue, approval)?
        } else {
            NativeAttemptAdmission::try_new_acceptance(inputs, profile, issue, approval)?
        };
        let mut driver =
            CheckedR2NativeReadinessDriver::new(PathBuf::from("scratch/cell-current-native-runs"));
        driver.interrupted = interrupted;
        Ok(Self {
            driver,
            admission,
            invoked: Arc::default(),
            returned: Arc::default(),
            failed: Arc::default(),
            prefix_anchor: None,
            raw_byte_cap: profile.trace_limits().raw_byte_cap(),
        })
    }
}

impl AcceptanceDriver for CheckedAcceptanceDriver {
    fn reserve(&mut self, label: &str) -> Result<()> {
        R2NativeReadinessDriver::reserve_output_prefix(&mut self.driver, label)?;
        self.prefix_anchor = Some(Arc::new(evidence::ReadAnchor::open(
            self.driver
                .output_prefix
                .as_ref()
                .ok_or_else(|| Error::approval("missing native prefix"))?,
        )?));
        Ok(())
    }
    fn fork(&self, ordinal: usize) -> Result<Box<dyn AcceptanceDriver>> {
        let prefix = self
            .driver
            .output_prefix
            .clone()
            .ok_or_else(|| Error::Process("acceptance native prefix is not reserved".into()))?;
        Ok(Box::new(Self {
            admission: self.admission.clone(),
            invoked: Arc::clone(&self.invoked),
            returned: Arc::clone(&self.returned),
            failed: Arc::clone(&self.failed),
            prefix_anchor: self.prefix_anchor.clone(),
            raw_byte_cap: self.raw_byte_cap,
            driver: CheckedR2NativeReadinessDriver {
                output_root: self.driver.output_root.clone(),
                output_prefix: Some(prefix),
                next_call: ordinal as u64,
                collect_numerical: self.admission.records_failures(),
                numerical_failure: None,
                reusable: None,
                interrupted: Arc::clone(&self.driver.interrupted),
            },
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
        if key.phase() != InvocationPhase::Acceptance || !profile.proposed_acceptance_reference() {
            return Err(Error::approval(
                "acceptance driver cannot execute another phase",
            ));
        }
        let ordinal = usize::try_from(self.driver.next_call)
            .map_err(|_| Error::approval("acceptance ordinal exceeds range"))?;
        if !self
            .invoked
            .lock()
            .map_err(|_| Error::Evidence("native invocation lock poisoned".into()))?
            .insert(ordinal)
        {
            return Err(Error::approval("acceptance invocation cannot repeat"));
        }
        let index = case_index(ordinal);
        let before = check.verify(index, key)?;
        self.verify_prefix()?;
        budget.check_deadline()?;
        let (proof, trace) = match self.driver.invoke_reference(
            inputs,
            profile,
            &self.admission,
            key,
            case,
            budget,
            attempt,
        ) {
            Ok(result) => result,
            Err(error) => {
                // As in the calibration: a recorded failure lets the run go on
                // only after one checked child and with unchanged code and
                // predictions; otherwise it stops the run like any failure.
                if let Some(mut record) = self.driver.numerical_failure.take() {
                    let after = check.verify(index, key)?;
                    self.verify_prefix()?;
                    if budget.launch_count() != 1
                        || budget.spawned_child_count() != 1
                        || budget.is_poisoned()
                    {
                        return Err(Error::Evidence(
                            "a recorded acceptance failure lacks exactly one checked child".into(),
                        ));
                    }
                    record["code_identity"] = serde_json::json!({"before": before, "after": after});
                    let call = FailedCall::from_record(&record)?;
                    if self
                        .failed
                        .lock()
                        .map_err(|_| Error::Evidence("native failure lock poisoned".into()))?
                        .insert(ordinal, call)
                        .is_some()
                    {
                        return Err(Error::approval("acceptance invocation cannot repeat"));
                    }
                    self.driver.numerical_failure = Some(record);
                }
                return Err(error);
            }
        };
        let after = check.verify(index, key)?;
        self.verify_prefix()?;
        budget.check_deadline()?;
        if proof.reused_native_call.is_some()
            || budget.launch_count() != 1
            || budget.spawned_child_count() != 1
        {
            return Err(Error::Evidence(
                "acceptance request lacks exactly one fresh checked native child".into(),
            ));
        }
        proof.verify_for_invocation(key)?;
        crate::cell_current::calibration::verify_response(
            &trace,
            case,
            key.level(),
            inputs,
            profile,
        )?;
        let mut call = NativeCall { trace, proof };
        finish(
            &mut call, inputs, profile, key, &before, &after, budget, attempt,
        )?;
        self.returned
            .lock()
            .map_err(|_| Error::Evidence("native return lock poisoned".into()))?
            .insert(
                ordinal,
                (
                    call.trace.provenance().raw_sha256().clone(),
                    call.trace.provenance().context().deck_sha256().clone(),
                ),
            );
        Ok(call.trace)
    }
    fn cancellation(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.driver.interrupted)
    }
    fn take_recorded_failure(&mut self) -> Option<serde_json::Value> {
        self.driver.numerical_failure.take()
    }
    fn close(&self) -> Result<NativeClosure> {
        self.verify_prefix()?;
        let result = closure::close(
            self.driver
                .output_prefix
                .as_deref()
                .ok_or_else(|| Error::approval("native output prefix missing"))?,
            &*self
                .invoked
                .lock()
                .map_err(|_| Error::Evidence("native invocation lock poisoned".into()))?,
            &*self
                .returned
                .lock()
                .map_err(|_| Error::Evidence("native return lock poisoned".into()))?,
            &*self
                .failed
                .lock()
                .map_err(|_| Error::Evidence("native failure lock poisoned".into()))?,
            self.raw_byte_cap,
        )?;
        self.verify_prefix()?;
        Ok(result)
    }
}

impl CheckedAcceptanceDriver {
    fn verify_prefix(&self) -> Result<()> {
        let held = self
            .prefix_anchor
            .as_ref()
            .ok_or_else(|| Error::approval("native prefix anchor missing"))?;
        let path = self
            .driver
            .output_prefix
            .as_ref()
            .ok_or_else(|| Error::approval("native prefix missing"))?;
        if evidence::ReadAnchor::open(path)?.directory_identity()? != held.directory_identity()? {
            return Err(Error::Evidence("retained native prefix changed".into()));
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn finish(
    call: &mut NativeCall,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    key: &InvocationKey,
    before: &str,
    after: &str,
    budget: &mut AttemptBudget,
    attempt: &evidence::Attempt,
) -> Result<()> {
    call.proof.verify_for_invocation(key)?;
    call.proof
        .bind_reviewed_code_identity(NativeRecipeCodeIdentity::try_new(
            before.to_owned(),
            before.to_owned(),
            after.to_owned(),
            false,
            Vec::new(),
        )?)?;
    let bytes = serde_json::to_vec(&call.proof)
        .map_err(|_| Error::Evidence("acceptance invocation proof could not serialize".into()))?;
    budget.reserve_artifact(bytes.len() as u64)?;
    attempt.write_new(&checked_native_artifact_path(profile, key)?, &bytes)?;
    call.proof.cleanup_staging(inputs)?;
    budget.release_readiness_staging_after_cleanup()?;
    Ok(())
}

/// The legacy r2_invocation_artifact_path keeps rejecting every held-out key.
/// A held-out retry's records sit under their rung, apart from the main pass.
pub(super) fn checked_native_artifact_path(
    profile: &ReferenceProfile,
    key: &InvocationKey,
) -> Result<PathBuf> {
    checked_native_artifact_path_for(profile.acceptance_retry().map(|rung| rung.id), key)
}

pub(super) fn checked_native_artifact_path_for(
    retry: Option<char>,
    key: &InvocationKey,
) -> Result<PathBuf> {
    if key.phase() != InvocationPhase::Acceptance {
        return r2_invocation_artifact_path(key);
    }
    let phase = match retry {
        Some(rung) => format!("acceptance-retry-{rung}"),
        None => "acceptance".to_owned(),
    };
    let kind = match key.kind() {
        CaseKind::HeldOut => "held_out",
        CaseKind::HeldOutInitialControl => "held_out_initial_control",
        CaseKind::HeldOutFinalControl => "held_out_final_control",
        _ => return Err(Error::case("acceptance artifact requires a held-out role")),
    };
    Ok(PathBuf::from(format!(
        "invocations/{phase}/event-{:02}-{kind}-slew-{}-load-{}/level-{}.json",
        key.event().get(),
        key.slew_index(),
        key.load_index(),
        key.level()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_failure_names_its_deck_and_observed_raw_or_none() {
        let deck = "1".repeat(64);
        let raw = "2".repeat(64);
        let process = FailedCall::from_record(
            &serde_json::json!({"kind":"solver_abort","deck_sha256":deck,"raw_sha256":null}),
        )
        .unwrap();
        assert_eq!(process.deck.as_str(), deck);
        assert!(process.raw.is_none());
        let numerical =
            FailedCall::from_record(&serde_json::json!({"deck_sha256":deck,"raw_sha256":raw}))
                .unwrap();
        assert_eq!(numerical.raw.unwrap().as_str(), raw);
        for record in [
            serde_json::json!({"raw_sha256":raw}),
            serde_json::json!({"deck_sha256":"short","raw_sha256":null}),
            serde_json::json!({"deck_sha256":deck,"raw_sha256":7}),
        ] {
            assert!(FailedCall::from_record(&record).is_err());
        }
    }

    #[test]
    fn a_held_out_retry_keeps_its_records_apart_from_the_main_pass() {
        let inventory = events::invocation_inventory(InvocationPhase::Acceptance).unwrap();
        let key = &inventory.keys()[0];
        assert_eq!(
            checked_native_artifact_path_for(None, key).unwrap(),
            PathBuf::from("invocations/acceptance/event-00-held_out-slew-0-load-0/level-0.json")
        );
        assert_eq!(
            checked_native_artifact_path_for(Some('b'), key).unwrap(),
            PathBuf::from(
                "invocations/acceptance-retry-b/event-00-held_out-slew-0-load-0/level-0.json"
            )
        );
    }
}
