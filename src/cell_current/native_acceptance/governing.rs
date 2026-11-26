//! Retain complete logical governing files without raising the one-MiB
//! publication cap. Both preflight and native dispatch use this same plan.
use super::contract::digest;
use super::coordinator::{encode, publish};
use crate::cell_current::{evidence::Attempt, process::AttemptBudget, Error, Result};
use serde_json::json;
use std::collections::BTreeMap;

pub(super) const FILE_CAP: usize = 1024 * 1024;
// The complete plan below also reserves authority records and native indexes.
// This original chunk cap is a count, not an enlarged byte limit.
const PLAN_FILES: usize = 20;

pub(super) fn complete_plan(
    records: &BTreeMap<String, Vec<u8>>,
    infrastructure_recovery: bool,
) -> Result<Vec<(String, Vec<u8>)>> {
    let files = plan(records)?;
    let authority_records = if infrastructure_recovery { 11 } else { 10 };
    if files.len() + authority_records + 2 > 32 {
        return Err(Error::Evidence(
            "complete governing and authority plan exceeds its fixed reservation".into(),
        ));
    }
    Ok(files)
}

pub(super) fn plan(records: &BTreeMap<String, Vec<u8>>) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    let mut logical = Vec::new();
    for (name, bytes) in records {
        if name.is_empty()
            || name.contains(['/', '\\'])
            || name == "."
            || name == ".."
            || bytes.is_empty()
            || bytes.len() > 4 * FILE_CAP
        {
            return Err(Error::Evidence(
                "governing logical file exceeds its closed bounds".into(),
            ));
        }
        let mut chunks = Vec::new();
        for (i, chunk) in bytes.chunks(FILE_CAP).enumerate() {
            let path = format!("governing/files/{name}/chunk-{i:04}.bin");
            chunks.push(json!({"path":path,"byte_len":chunk.len(),"sha256":digest(chunk)}));
            files.push((path, chunk.to_vec()));
        }
        logical.push(
            json!({"path":name,"byte_len":bytes.len(),"sha256":digest(bytes),"chunks":chunks}),
        );
    }
    let index = encode(
        &json!({"format":"powerscope-acceptance-logical-governing-files-v1","files":logical}),
    )?;
    if index.len() > FILE_CAP || files.len() + 1 > PLAN_FILES {
        return Err(Error::Evidence(
            "governing publication exceeds the fixed file reservation".into(),
        ));
    }
    files.push(("governing/logical-files.json".into(), index));
    Ok(files)
}

pub(super) fn write(
    attempt: &Attempt,
    budget: &mut AttemptBudget,
    files: &[(String, Vec<u8>)],
) -> Result<()> {
    for (path, bytes) in files {
        publish(attempt, budget, path, bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::{evidence::new_attempt, parse_inputs};
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };
    struct Root(std::path::PathBuf);
    impl Drop for Root {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    #[test]
    fn actual_fixed_profile_publishes_and_reconstructs_with_unchanged_caps() {
        static N: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "droop-governing-software-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let root = Root(fs::canonicalize(path).unwrap());
        let profile=include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json");
        assert_eq!(profile.len(), 4_152_408);
        let records = BTreeMap::from([("profile.json".into(), profile.to_vec())]);
        let files = plan(&records).unwrap();
        assert_eq!(files.len(), 5);
        assert!(files.iter().all(|(_, b)| b.len() <= FILE_CAP));
        let inputs = parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let mut budget =
            AttemptBudget::try_new(&inputs.phase_limits().acceptance().for_proposed_acceptance())
                .unwrap();
        budget.enable_proposed_acceptance_storage().unwrap();
        let attempt = new_attempt(&root.0, "software-only").unwrap();
        write(&attempt, &mut budget, &files).unwrap();
        // Owned publication deliberately retains its private hard-link anchor;
        // the production Attempt verifier below checks those owned artifacts.
        let published = root.0.join("software-only");
        let index: serde_json::Value = serde_json::from_slice(
            &fs::read(published.join("governing/logical-files.json")).unwrap(),
        )
        .unwrap();
        let mut reconstructed = Vec::new();
        for row in index["files"][0]["chunks"].as_array().unwrap() {
            let bytes = fs::read(published.join(row["path"].as_str().unwrap())).unwrap();
            assert!(bytes.len() <= FILE_CAP);
            assert_eq!(row["sha256"], digest(&bytes).as_str());
            reconstructed.extend(bytes);
        }
        assert_eq!(reconstructed.as_slice(), profile);
        assert_eq!(index["files"][0]["sha256"], digest(profile).as_str());
        attempt
            .verify_acceptance_artifacts(&attempt.calibration_artifact_bindings().unwrap())
            .unwrap();
        assert_eq!(budget.spawned_child_count(), 0);
    }
    #[test]
    fn refuses_unpublishable_size_count_and_paths_before_attempt_reservation() {
        for records in [
            BTreeMap::from([("oversize".into(), vec![0; 4 * FILE_CAP + 1])]),
            (0..20).map(|i| (format!("file-{i}"), vec![0])).collect(),
            BTreeMap::from([("../escape".into(), vec![0])]),
        ] {
            assert!(plan(&records).is_err());
        }
    }

    #[test]
    fn recovery_reserves_the_extra_restart_export_before_any_consumption() {
        let mut records = BTreeMap::from([
            ("profile.json".into(), include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json").to_vec()),
            ("infrastructure-recovery.json".into(), super::super::recovery::RECORD.to_vec()),
        ]);
        for i in 0..11 {
            records.insert(format!("record-{i}"), vec![0]);
        }
        let files = complete_plan(&records, true).unwrap();
        assert_eq!(files.len(), 17);
        assert!(files.iter().all(|(_, bytes)| bytes.len() <= FILE_CAP));
        for i in 11..14 {
            records.insert(format!("record-{i}"), vec![0]);
        }
        assert!(complete_plan(&records, false).is_ok());
        assert!(complete_plan(&records, true).is_err());
    }
}
