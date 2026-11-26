// Validates one independent review and exact run identities without model-specific approval chains.
use super::types::{
    validate_native_recipe_commit, Error, InputManifest, ReferenceProfile, Result,
    ReviewedNonBuildUntrackedFile, Sha256, R2_NATIVE_RECIPE_APPROVAL_SHA256,
    R2_NATIVE_RECIPE_SPEC_SHA256,
};
use serde::{Deserialize, Serialize};

/// Version 2 binds the settings and source closure through the original input
/// and profile bytes. Binary identity is supplied by the run manifest, not Rust constants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReviewedRunIdentity {
    input_manifest_sha256: String,
    profile_sha256: String,
    native_tool_sha256: String,
    executable_sha256: String,
    executable_byte_len: u64,
}

impl ReviewedRunIdentity {
    fn validate(&self) -> Result<()> {
        for (name, value) in [
            ("input_manifest_sha256", &self.input_manifest_sha256),
            ("profile_sha256", &self.profile_sha256),
            ("native_tool_sha256", &self.native_tool_sha256),
            ("executable_sha256", &self.executable_sha256),
        ] {
            Sha256::try_new(value.clone(), name)?;
        }
        if self.executable_byte_len == 0 || self.executable_byte_len > 64 * 1024 * 1024 {
            return Err(Error::approval(
                "reviewed executable size must be positive and at most 64 MiB",
            ));
        }
        Ok(())
    }

    pub(crate) fn verify_inputs(
        &self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> Result<()> {
        if self.input_manifest_sha256 != inputs.original_bytes_sha256().as_str()
            || self.profile_sha256 != profile.profile_sha256().as_str()
            || self.native_tool_sha256 != inputs.ngspice().executable_sha256().as_str()
        {
            return Err(Error::approval(
                "reviewed run input, profile, or native tool identity does not match",
            ));
        }
        profile.verify_inputs(inputs)
    }

    /// Hash the opened runner with an exact bound before any native attempt.
    /// No host path or tool version is compiled into this identity.
    pub(crate) fn verify_executable(&self, path: &std::path::Path) -> Result<()> {
        use sha2::{Digest, Sha256 as DigestSha256};
        use std::io::Read;
        self.validate()?;
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let mut file = options
            .open(path)
            .map_err(|_| Error::approval("could not open the reviewed readiness executable"))?;
        let metadata = file
            .metadata()
            .map_err(|_| Error::approval("could not inspect the reviewed readiness executable"))?;
        if !metadata.is_file() || metadata.len() != self.executable_byte_len {
            return Err(Error::approval(
                "reviewed readiness executable size or file type does not match",
            ));
        }
        let mut digest = DigestSha256::new();
        let mut reader = file.by_ref().take(self.executable_byte_len + 1);
        let mut buffer = [0_u8; 64 * 1024];
        let mut total = 0_u64;
        loop {
            let count = reader
                .read(&mut buffer)
                .map_err(|_| Error::approval("could not read the reviewed readiness executable"))?;
            if count == 0 {
                break;
            }
            total += count as u64;
            digest.update(&buffer[..count]);
        }
        if total != self.executable_byte_len
            || format!("{:x}", digest.finalize()) != self.executable_sha256
        {
            return Err(Error::approval(
                "reviewed readiness executable identity does not match",
            ));
        }
        Ok(())
    }
}

/// A post-implementation independent-review record.  It has no mutable
/// `approved` flag: successful decoding of this closed record is the only
/// input that can make a future R2 evidence binding say the recipe is
/// approved.  The reviewer still must produce this record after reviewing the
/// exact clean implementation commit; this type binds that human gate to the
/// frozen R2 specification and approval-record bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NativeRecipeImplementationReview {
    #[serde(skip_serializing_if = "Option::is_none")]
    format_version: Option<u32>,
    implementation_commit: String,
    independent_code_review_sha256: Sha256,
    reviewer: NativeRecipeImplementationReviewer,
    verdict: NativeRecipeImplementationReviewVerdict,
    native_recipe_spec_sha256: Sha256,
    native_recipe_approval_sha256: Sha256,
    reviewed_non_build_untracked_allowlist: Vec<ReviewedNonBuildUntrackedFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_identity: Option<ReviewedRunIdentity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum NativeRecipeImplementationReviewer {
    #[serde(rename = "gpt_5_6_sol")]
    Gpt56Sol,
    #[serde(rename = "independent")]
    Independent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NativeRecipeImplementationReviewVerdict {
    Approved,
}

impl NativeRecipeImplementationReview {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 64 * 1024 {
            return Err(Error::input(
                "native implementation-review record exceeds the bounded byte limit",
            ));
        }
        let dto: NativeRecipeImplementationReviewDto =
            serde_json::from_slice(bytes).map_err(|error| {
                Error::input(format!(
                    "native implementation-review JSON is invalid: {error}"
                ))
            })?;
        match (dto.format_version, dto.reviewer, &dto.run_identity) {
            (None | Some(1), NativeRecipeImplementationReviewer::Gpt56Sol, None) => {}
            (Some(2), NativeRecipeImplementationReviewer::Independent, Some(identity)) => {
                identity.validate()?;
            }
            _ => return Err(Error::approval(
                "review format 2 requires one independent review and a complete run identity; legacy review semantics cannot be changed",
            )),
        }
        validate_native_recipe_commit(&dto.implementation_commit, "implementation_commit")?;
        let native_recipe_spec_sha256 = Sha256::try_new(
            dto.native_recipe_spec_sha256,
            "native implementation-review native_recipe_spec_sha256",
        )?;
        let native_recipe_approval_sha256 = Sha256::try_new(
            dto.native_recipe_approval_sha256,
            "native implementation-review native_recipe_approval_sha256",
        )?;
        let independent_code_review_sha256 = Sha256::try_new(
            dto.independent_code_review_sha256,
            "native implementation-review independent_code_review_sha256",
        )?;
        if native_recipe_spec_sha256.as_str() != R2_NATIVE_RECIPE_SPEC_SHA256
            || native_recipe_approval_sha256.as_str() != R2_NATIVE_RECIPE_APPROVAL_SHA256
        {
            return Err(Error::input(
                "native implementation-review record does not bind the exact approved R2 specification and approval record",
            ));
        }
        let mut reviewed_non_build_untracked_allowlist = Vec::new();
        if dto.reviewed_non_build_untracked_allowlist.len() > 64 {
            return Err(Error::input(
                "native implementation-review untracked allowlist exceeds its bounded record",
            ));
        }
        for entry in dto.reviewed_non_build_untracked_allowlist {
            let file = ReviewedNonBuildUntrackedFile::try_new(
                entry.relative_path,
                Sha256::try_new(
                    entry.sha256,
                    "native implementation-review untracked allowlist sha256",
                )?,
                "native implementation-review untracked allowlist path",
            )?;
            if reviewed_non_build_untracked_allowlist.last().is_some_and(
                |previous: &ReviewedNonBuildUntrackedFile| {
                    previous.relative_path() >= file.relative_path()
                },
            ) {
                return Err(Error::input(
                    "native implementation-review untracked-file allowlist must be unique and canonical-order",
                ));
            }
            reviewed_non_build_untracked_allowlist.push(file);
        }
        Ok(Self {
            format_version: dto.format_version,
            implementation_commit: dto.implementation_commit,
            independent_code_review_sha256,
            reviewer: dto.reviewer,
            verdict: dto.verdict,
            native_recipe_spec_sha256,
            native_recipe_approval_sha256,
            reviewed_non_build_untracked_allowlist,
            run_identity: dto.run_identity,
        })
    }

    pub(crate) fn run_identity(&self) -> Option<&ReviewedRunIdentity> {
        self.run_identity.as_ref()
    }

    pub(crate) fn implementation_commit(&self) -> &str {
        &self.implementation_commit
    }

    pub(crate) fn independent_code_review_sha256(&self) -> &Sha256 {
        &self.independent_code_review_sha256
    }

    pub(crate) fn native_recipe_spec_sha256(&self) -> &Sha256 {
        &self.native_recipe_spec_sha256
    }

    pub(crate) fn native_recipe_approval_sha256(&self) -> &Sha256 {
        &self.native_recipe_approval_sha256
    }

    pub(crate) fn reviewed_non_build_untracked_allowlist(
        &self,
    ) -> &[ReviewedNonBuildUntrackedFile] {
        &self.reviewed_non_build_untracked_allowlist
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeRecipeImplementationReviewDto {
    #[serde(default)]
    format_version: Option<u32>,
    #[serde(default)]
    run_identity: Option<ReviewedRunIdentity>,
    implementation_commit: String,
    independent_code_review_sha256: String,
    reviewer: NativeRecipeImplementationReviewer,
    verdict: NativeRecipeImplementationReviewVerdict,
    native_recipe_spec_sha256: String,
    native_recipe_approval_sha256: String,
    reviewed_non_build_untracked_allowlist: Vec<ReviewedNonBuildUntrackedFileDto>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewedNonBuildUntrackedFileDto {
    relative_path: String,
    sha256: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256 as DigestSha256};
    use std::{fs, path::Path};

    // Uses approved fixture bytes with a synthetic runner; no native process runs.
    fn fixture() -> (Value, InputManifest, ReferenceProfile) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json")).unwrap(),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
                .unwrap(),
            &inputs,
        )
        .unwrap();
        let record = json!({
            "format_version": 2,
            "implementation_commit": "a".repeat(40),
            "independent_code_review_sha256": "b".repeat(64),
            "reviewer": "independent",
            "verdict": "approved",
            "native_recipe_spec_sha256": R2_NATIVE_RECIPE_SPEC_SHA256,
            "native_recipe_approval_sha256": R2_NATIVE_RECIPE_APPROVAL_SHA256,
            "reviewed_non_build_untracked_allowlist": [],
            "run_identity": {
                "input_manifest_sha256": inputs.original_bytes_sha256().as_str(),
                "profile_sha256": profile.profile_sha256().as_str(),
                "native_tool_sha256": inputs.ngspice().executable_sha256().as_str(),
                "executable_sha256": format!("{:x}", DigestSha256::digest(b"runner")),
                "executable_byte_len": 6,
            }
        });
        (record, inputs, profile)
    }

    #[test]
    fn single_review_roundtrips_and_checks_exact_run_inputs() {
        let (record, inputs, profile) = fixture();
        let parsed =
            NativeRecipeImplementationReview::parse(&serde_json::to_vec(&record).unwrap()).unwrap();
        parsed
            .run_identity()
            .unwrap()
            .verify_inputs(&inputs, &profile)
            .unwrap();
        assert_eq!(
            NativeRecipeImplementationReview::parse(&serde_json::to_vec(&parsed).unwrap()).unwrap(),
            parsed
        );
        for field in [
            "input_manifest_sha256",
            "profile_sha256",
            "native_tool_sha256",
        ] {
            let mut changed = record.clone();
            changed["run_identity"][field] = json!("c".repeat(64));
            let parsed =
                NativeRecipeImplementationReview::parse(&serde_json::to_vec(&changed).unwrap())
                    .unwrap();
            assert!(
                parsed
                    .run_identity()
                    .unwrap()
                    .verify_inputs(&inputs, &profile)
                    .is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn single_review_rejects_missing_unknown_and_weakened_contract_fields() {
        let (record, _, _) = fixture();
        for field in [
            "format_version",
            "run_identity",
            "independent_code_review_sha256",
            "implementation_commit",
        ] {
            let mut changed = record.clone();
            changed.as_object_mut().unwrap().remove(field);
            assert!(
                NativeRecipeImplementationReview::parse(&serde_json::to_vec(&changed).unwrap())
                    .is_err(),
                "{field}"
            );
        }
        for (field, value) in [
            ("format_version", json!(3)),
            ("reviewer", json!("gpt_5_6_sol")),
            ("verdict", json!("pending")),
            ("implementation_commit", json!("HEAD")),
            ("native_recipe_spec_sha256", json!("c".repeat(64))),
            ("native_recipe_approval_sha256", json!("c".repeat(64))),
            ("skip_checks", json!(true)),
        ] {
            let mut changed = record.clone();
            changed[field] = value;
            assert!(
                NativeRecipeImplementationReview::parse(&serde_json::to_vec(&changed).unwrap())
                    .is_err(),
                "{field}"
            );
        }
        for (field, value) in [
            ("executable_byte_len", json!(0)),
            ("executable_byte_len", json!(64 * 1024 * 1024 + 1)),
            ("executable_sha256", json!("not-a-digest")),
            ("skip_checks", json!(true)),
        ] {
            let mut changed = record.clone();
            changed["run_identity"][field] = value;
            assert!(
                NativeRecipeImplementationReview::parse(&serde_json::to_vec(&changed).unwrap())
                    .is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn single_review_checks_runner_bytes_and_refuses_links_and_nonregular_files() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (record, _, _) = fixture();
        let parsed =
            NativeRecipeImplementationReview::parse(&serde_json::to_vec(&record).unwrap()).unwrap();
        let identity = parsed.run_identity().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("review-identity-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("runner");
        fs::write(&path, b"runner").unwrap();
        identity.verify_executable(&path).unwrap();
        fs::write(&path, b"edited").unwrap();
        assert!(identity.verify_executable(&path).is_err());
        fs::write(&path, b"runner plus bytes").unwrap();
        assert!(identity.verify_executable(&path).is_err());
        assert!(identity.verify_executable(&root).is_err());
        #[cfg(unix)]
        {
            fs::write(&path, b"runner").unwrap();
            std::os::unix::fs::symlink(&path, root.join("link")).unwrap();
            assert!(identity.verify_executable(&root.join("link")).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_review_stays_legacy_without_accepting_an_independent_role_silently() {
        let (mut record, _, _) = fixture();
        record.as_object_mut().unwrap().remove("format_version");
        record.as_object_mut().unwrap().remove("run_identity");
        assert!(
            NativeRecipeImplementationReview::parse(&serde_json::to_vec(&record).unwrap()).is_err()
        );
        record["reviewer"] = json!("gpt_5_6_sol");
        let parsed =
            NativeRecipeImplementationReview::parse(&serde_json::to_vec(&record).unwrap()).unwrap();
        assert!(parsed.run_identity().is_none());
        assert_eq!(serde_json::to_value(parsed).unwrap(), record);
    }
}
