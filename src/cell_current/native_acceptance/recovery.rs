//! Two fixed fresh repetitions, each after one preserved infrastructure stop:
//! the quarter-point monitor abort and the outer-twelfths identity-probe stop.
//! Original consumption markers and original scientific bindings remain fixed.
use super::contract::{digest, Contract, Fields};
use crate::cell_current::{Error, InputManifest, Result};
use serde::Deserialize;
use serde_json::Value;

pub(super) const FORMAT: &str = "powerscope-native-full54-infrastructure-recovery-contract-v1";
pub(super) const ATTEMPT: &str = "acceptance-20261021-r2-full54-recovery-1";
pub(super) const FULL_APPROVAL: &str = "you have my full approval to start the test again. please dont stop and ask me for it again im sleeping now and i want the run to be complete or near completion when i wake up. proceed";
pub(super) const PRIOR_CONTRACT: &str =
    "bb3b15888c5ad406d46b461c8e16a01a13cf0626271d0d841d2f53df7e69c48d";
pub(super) const RECORD: &[u8] = include_bytes!(
    "../../../fixtures/cell-current/acceptance-r2-full54-infrastructure-recovery-1.json"
);

/// The outer-twelfths run stopped at its first repository identity probe
/// (October 23, 2026). The user chose this recovery; the exact run is still
/// approved through the ordinary approval request.
pub(super) const OUTER_FORMAT: &str =
    "powerscope-native-full54-outer-twelfths-infrastructure-recovery-contract-v1";
pub(super) const OUTER_ATTEMPT: &str = "acceptance-20261023-r2-full54-outer-twelfths-recovery-1";
pub(super) const OUTER_DECISION: &str = "ok proceed";
pub(super) const OUTER_PRIOR_CONTRACT: &str =
    "abf3d2d9601083b9aba27d546417fa963d1e7af41f241073a5544b030f0ca489";
pub(super) const OUTER_PRIOR_ATTEMPT: &str = "acceptance-20261022-r2-full54-outer-twelfths-1";
pub(super) const OUTER_RECORD: &[u8] = include_bytes!(
    "../../../fixtures/cell-current/acceptance-r2-full54-outer-twelfths-infrastructure-recovery-1.json"
);
const OUTER_FIRST_FAILURE: &str = r#"{"error":"ordinal 0: approval error: bounded acceptance repository identity probe failed","reason":"checked_native_request_failed"}"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OuterRecord {
    format: String,
    attempt_label: String,
    purpose: String,
    prior_contract_json: String,
    prior_runner_completion_json: String,
    prior_failures_json: String,
    prior_summary_sha256: String,
    prior_evidence_index_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    prior_contract_json: String,
    prior_runner_completion_json: String,
    prior_supervisor_error_json: String,
    prior_evidence_index_sha256: String,
    purpose: String,
    attempt_label: String,
}

/// Validate the reviewed original stop and every unchanged scientific field.
/// The preserved evidence index is reviewed separately; parsing cannot audit it.
pub(super) fn verify(inputs: &InputManifest, current: &Contract, bytes: &[u8]) -> Result<()> {
    if current.is_outer_twelfths() {
        return verify_outer(current, bytes);
    }
    if !current.is_recovery()
        || bytes != RECORD
        || current.fields().infrastructure_recovery_sha256.as_deref()
            != Some(digest(bytes).as_str())
    {
        return Err(Error::approval(
            "changed or unbound infrastructure recovery record",
        ));
    }
    let record: Record = serde_json::from_slice(bytes)
        .map_err(|_| Error::approval("invalid closed recovery record"))?;
    if record.format != "powerscope-full54-infrastructure-recovery-record-v1"
        || record.attempt_label != ATTEMPT
        || record.purpose != "one fresh complete repetition after the preserved sleep-status query timeout; no tuning, raw reuse, aliases, subsets or resume"
        || digest(record.prior_contract_json.as_bytes()).as_str() != PRIOR_CONTRACT
    {
        return Err(Error::approval("recovery record changes its original run or scope"));
    }
    crate::cell_current::types::Sha256::try_new(
        record.prior_evidence_index_sha256,
        "preserved interrupted evidence index",
    )?;
    let prior = Contract::parse_full54(record.prior_contract_json.as_bytes(), inputs)?;
    if prior.is_recovery() || prior.fields().attempt_label != "acceptance-20261020-r2-full54-1" {
        return Err(Error::approval(
            "only the original infrastructure stop may be recovered",
        ));
    }
    same_science(prior.fields(), current.fields())?;
    let completion: Value = serde_json::from_str(&record.prior_runner_completion_json)
        .map_err(|_| Error::approval("invalid original runner stop"))?;
    let error: Value = serde_json::from_str(&record.prior_supervisor_error_json)
        .map_err(|_| Error::approval("invalid original supervisor stop"))?;
    if completion["exit_code"] != -9
        || completion["owned_child_reaped"] != true
        || error["owned_descendant_closure_verified"] != true
        || completion["failure"] != error["failure"]
        || completion["failure"]["error_type"] != "TimeoutExpired"
        || completion["failure"]["message"]
            != "Command '['/usr/bin/pmset', '-g', 'assertions']' timed out after 2 seconds"
    {
        return Err(Error::approval(
            "recovery is limited to the preserved sleep-status timeout",
        ));
    }
    Ok(())
}

/// The stopped contract is pinned by its reviewed hash, so its fields are
/// compared directly rather than re-admitted as a runnable contract.
fn verify_outer(current: &Contract, bytes: &[u8]) -> Result<()> {
    if !current.is_recovery()
        || bytes != OUTER_RECORD
        || current.fields().infrastructure_recovery_sha256.as_deref()
            != Some(digest(bytes).as_str())
    {
        return Err(Error::approval(
            "changed or unbound infrastructure recovery record",
        ));
    }
    let record: OuterRecord = serde_json::from_slice(bytes)
        .map_err(|_| Error::approval("invalid closed recovery record"))?;
    if record.format != "powerscope-full54-outer-twelfths-infrastructure-recovery-record-v1"
        || record.attempt_label != OUTER_ATTEMPT
        || record.purpose != "one fresh complete repetition after the preserved repository identity probe failure; no tuning, raw reuse, aliases, subsets or resume"
        || digest(record.prior_contract_json.as_bytes()).as_str() != OUTER_PRIOR_CONTRACT
    {
        return Err(Error::approval("recovery record changes its original run or scope"));
    }
    for (value, name) in [
        (record.prior_summary_sha256, "preserved stopped summary"),
        (
            record.prior_evidence_index_sha256,
            "preserved stopped evidence index",
        ),
    ] {
        crate::cell_current::types::Sha256::try_new(value, name)?;
    }
    let prior: Fields = serde_json::from_str(&record.prior_contract_json)
        .map_err(|_| Error::approval("invalid original outer-twelfths contract"))?;
    if prior.format != super::contract::OUTER_TWELFTHS_FORMAT
        || prior.attempt_label != OUTER_PRIOR_ATTEMPT
    {
        return Err(Error::approval(
            "only the original outer-twelfths stop may be recovered",
        ));
    }
    same_science(&prior, current.fields())?;
    let completion: Value = serde_json::from_str(&record.prior_runner_completion_json)
        .map_err(|_| Error::approval("invalid original runner stop"))?;
    let failures: Vec<Value> = serde_json::from_str(&record.prior_failures_json)
        .map_err(|_| Error::approval("invalid original stopping errors"))?;
    let first: Value = serde_json::from_str(OUTER_FIRST_FAILURE)
        .map_err(|_| Error::approval("invalid fixed first stopping error"))?;
    if completion["exit_code"] != 2
        || completion["owned_child_reaped"] != true
        || completion["automatic_retry"] != false
        || failures.first() != Some(&first)
    {
        return Err(Error::approval(
            "recovery is limited to the preserved repository identity probe stop",
        ));
    }
    Ok(())
}

/// Everything except identity, build and authority fields must be unchanged.
fn same_science(prior: &Fields, current: &Fields) -> Result<()> {
    let mut before = serde_json::to_value(prior)
        .map_err(|_| Error::approval("cannot compare original scientific bindings"))?;
    let mut after = serde_json::to_value(current)
        .map_err(|_| Error::approval("cannot compare recovery scientific bindings"))?;
    for key in [
        "format",
        "attempt_label",
        "build",
        "governing_records_sha256",
        "infrastructure_recovery_sha256",
        "infrastructure_recovery_user_approval_sha256",
    ] {
        before.as_object_mut().unwrap().remove(key);
        after.as_object_mut().unwrap().remove(key);
    }
    if before != after {
        return Err(Error::approval(
            "infrastructure recovery changes frozen scientific inputs, predictions or limits",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_binds_the_original_stop_and_exact_frozen_science() {
        let (inputs, mut fields) = super::super::contract::tests::full54_fixture();
        fields.format = FORMAT.into();
        fields.attempt_label = ATTEMPT.into();
        fields.infrastructure_recovery_sha256 = Some(digest(RECORD).as_str().into());
        fields.infrastructure_recovery_user_approval_sha256 = Some("a".repeat(64));
        let contract =
            Contract::parse_full54(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        verify(&inputs, &contract, RECORD).unwrap();
        let mut changed = RECORD.to_vec();
        changed.push(b' ');
        assert!(verify(&inputs, &contract, &changed).is_err());
        fields.required_free_bytes += 1;
        let changed =
            Contract::parse_full54(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        assert!(verify(&inputs, &changed, RECORD).is_err());
        fields.attempt_label.push_str("-another");
        assert!(Contract::parse_full54(&serde_json::to_vec(&fields).unwrap(), &inputs).is_err());
    }

    fn outer_fields() -> (InputManifest, super::super::contract::Fields) {
        let (inputs, mut fields) = super::super::contract::tests::outer_twelfths_fixture();
        fields.format = OUTER_FORMAT.into();
        fields.attempt_label = OUTER_ATTEMPT.into();
        fields.infrastructure_recovery_sha256 = Some(digest(OUTER_RECORD).as_str().into());
        fields.infrastructure_recovery_user_approval_sha256 = Some("a".repeat(64));
        (inputs, fields)
    }

    #[test]
    fn outer_recovery_binds_the_stopped_run_and_exact_frozen_science() {
        let (inputs, mut fields) = outer_fields();
        let contract =
            Contract::parse_outer_twelfths(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        assert!(contract.is_recovery() && contract.is_outer_twelfths());
        verify(&inputs, &contract, OUTER_RECORD).unwrap();
        let mut changed = OUTER_RECORD.to_vec();
        changed.push(b' ');
        assert!(verify(&inputs, &contract, &changed).is_err());
        assert!(verify(&inputs, &contract, RECORD).is_err());
        // A changed limit still parses but cannot pass as the same science.
        fields.required_free_bytes += 1;
        let changed =
            Contract::parse_outer_twelfths(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        assert!(verify(&inputs, &changed, OUTER_RECORD).is_err());
        let (_, fields) = outer_fields();
        for (name, value) in [
            (
                "attempt_label",
                serde_json::json!(format!("{OUTER_ATTEMPT}-2")),
            ),
            ("attempt_label", serde_json::json!(OUTER_PRIOR_ATTEMPT)),
            (
                "infrastructure_recovery_sha256",
                serde_json::json!(digest(RECORD).as_str()),
            ),
            (
                "infrastructure_recovery_user_approval_sha256",
                serde_json::Value::Null,
            ),
        ] {
            let mut v = serde_json::to_value(&fields).unwrap();
            if value.is_null() {
                v.as_object_mut().unwrap().remove(name);
            } else {
                v[name] = value;
            }
            let bytes = serde_json::to_vec(&v).unwrap();
            assert!(
                Contract::parse_outer_twelfths(&bytes, &inputs).is_err(),
                "{name}"
            );
        }
        // Neither recovery format can bind the other held-out set.
        let bytes = serde_json::to_vec(&fields).unwrap();
        let (quarter_inputs, _) = super::super::contract::tests::full54_fixture();
        assert!(Contract::parse_full54(&bytes, &quarter_inputs).is_err());
        let mut v = serde_json::to_value(&fields).unwrap();
        v["format"] = FORMAT.into();
        assert!(Contract::parse_outer_twelfths(&serde_json::to_vec(&v).unwrap(), &inputs).is_err());
        assert!(Contract::declares_outer_twelfths(&bytes).unwrap());
    }

    #[test]
    fn original_contract_cannot_acquire_recovery_by_attaching_a_record() {
        let (inputs, fields) = super::super::contract::tests::full54_fixture();
        let original =
            Contract::parse_full54(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        assert!(verify(&inputs, &original, RECORD).is_err());
        let mut changed = fields;
        changed.infrastructure_recovery_sha256 = Some(digest(RECORD).as_str().into());
        assert!(Contract::parse_full54(&serde_json::to_vec(&changed).unwrap(), &inputs).is_err());
        let (inputs, fields) = super::super::contract::tests::outer_twelfths_fixture();
        let original =
            Contract::parse_outer_twelfths(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        assert!(!original.is_recovery());
        assert!(verify(&inputs, &original, OUTER_RECORD).is_err());
        let mut changed = fields;
        changed.infrastructure_recovery_sha256 = Some(digest(OUTER_RECORD).as_str().into());
        assert!(
            Contract::parse_outer_twelfths(&serde_json::to_vec(&changed).unwrap(), &inputs)
                .is_err()
        );
    }
}
