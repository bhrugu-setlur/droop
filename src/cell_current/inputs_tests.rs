// Purpose: Verifies cell-current input validation and bounded fake Git admission behavior.

use super::super::types::{
    GitBlobOidSha1, GitFileMode, ProceduralReview, ProceduralReviewerRole, R2NativeToolIdentity,
    R2RuntimeInputIdentity, R3ReadinessFailureCode, R3RequirementsApproval,
    R3SpecificationIdentity, RelativePath, ReportPath, Result, Sha256 as FixedSha256,
    TrackedFileIdentity,
};
use super::super::{
    load_inputs, parse_inputs,
    types::{
        dto, Cell, CellFunction, IncludeKind, InputManifest, InputSnapshot, Process,
        StoragePreparation,
    },
    verify_inputs, verify_snapshot_inputs, Error,
};
use super::{load_inputs_with_verifier, test_manifest_for_events, InputFileVerifier};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(unix)]
// Serializes disposable process tests so fixed wall-clock bounds are tested without mutual load.
fn r3_git_process_test_guard() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn rejects_duplicate_version_field_before_paths_are_opened() {
    let valid = valid_manifest_bytes_for_test();
    assert!(parse_inputs(&valid).is_ok());
    let json = std::str::from_utf8(&valid).unwrap();
    let duplicate = json.replacen("{", "{\"format_version\":1,", 1);
    let error = parse_inputs(duplicate.as_bytes()).unwrap_err();
    assert!(matches!(error, Error::Input(ref message)
            if message.contains("duplicate field") && message.contains("format_version")));
}

#[test]
fn parses_strict_reference_profile_and_hashes_original_bytes() {
    let inputs = test_manifest_for_events();
    let bytes = profile_bytes(&inputs);
    let profile = super::parse_profile(&bytes, &inputs).expect("valid profile parses");

    assert_eq!(
        profile.input_manifest_sha256().as_str(),
        inputs.original_bytes_sha256().as_str()
    );
    assert_eq!(
        profile.profile_sha256().as_str(),
        sha256(&bytes),
        "profile identity must hash the original profile bytes"
    );
    assert!(profile.is_provisional());
    assert_eq!(
        profile.ngspice_command_header(),
        "ngspice-47, Build synthetic"
    );
}

#[test]
// Verifies the compiled approval constants match the newly installed reviewed amendment.
fn r3_fixed_approval_identity_matches_staged_amendment() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let approval = super::load_r3_requirements_approval()
        .expect("the staged amended R3 approval and specification identities load");

    assert_eq!(approval.r3_specification().byte_len(), 299_143);
    assert_eq!(
        approval.r3_specification().sha256().as_str(),
        "e65f7ceb3ec2a77d7dad610a961d129c393b97111411a296260768d714567691"
    );
    assert_eq!(
        approval
            .procedural_reviews()
            .iter()
            .map(|review| {
                (
                    review.reviewer_role().as_str(),
                    review.artifact_byte_len(),
                    review.artifact_sha256().as_str(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (
                "claude_opus",
                2_493,
                "0cac7e5c535a6b77479ebeeb92f881ba476fdac98174edd9ba6e3b26da1179e4",
            ),
            (
                "codex",
                731,
                "5ff9f590f17c296f82c3ebe5ebc995c7ca1b82d415b09fa072d635f3b46440ac",
            ),
            (
                "gpt_5_6_sol",
                1_022,
                "4ad5683a067bcbd0575d29ac2da42fc270e24d5a5ea94a426f6a7e9be7a55200",
            ),
        ]
    );
}

#[test]
// Loads only the fixed typed R3 governance identities and approved native-tool record.
fn r3_requirements_approval_loads_only_the_fixed_typed_governance_set() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = TestRoot::new("r3-approval-valid");
    write_r3_governance_fixture(root.path());

    let approval = super::load_r3_requirements_approval_for_test(root.path())
        .expect("the exact temporary R3 governance fixture loads");

    assert_eq!(
        approval.r3_specification().relative_path().as_str(),
        "docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md"
    );
    assert_eq!(
        approval.r3_specification().byte_len(),
        299_143,
        "the fixed R3 specification identity retains its raw-byte length"
    );
    assert_eq!(
        approval
            .r2_native_recipe_specification()
            .git_blob_oid_sha1()
            .as_str(),
        "b2a95ee0c9e0c9edc7d1f6eace3295d91cecc7ac"
    );
    assert_eq!(
        approval.r2_native_recipe_specification().sha256().as_str(),
        "78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a"
    );
    assert_eq!(
        approval
            .r2_input_manifest()
            .tracked_file()
            .relative_path()
            .as_str(),
        "fixtures/cell-current/input-manifest-r2.json"
    );
    assert_eq!(approval.r2_input_manifest().format_version(), 2);
    assert_eq!(
        approval
            .r2_reference_profile()
            .tracked_file()
            .git_blob_oid_sha1()
            .as_str(),
        "42ef0295f005e5b5e1a7f2ec70bc9c22dbf0c242"
    );
    assert_eq!(approval.r2_reference_profile().format_version(), 1);
    assert_eq!(
        approval.r2_native_tool().absolute_path(),
        "/opt/homebrew/bin/ngspice"
    );
    assert_eq!(
        approval.r2_native_tool().argv(),
        [
            "/opt/homebrew/bin/ngspice",
            "-n",
            "-D",
            "ngbehavior=hsa",
            "-b",
            "deck.cir",
        ]
    );
    assert_eq!(
        approval
            .procedural_reviews()
            .iter()
            .map(|review| review.reviewer_role().as_str())
            .collect::<Vec<_>>(),
        vec!["claude_opus", "codex", "gpt_5_6_sol"]
    );
}

#[test]
fn r3_fixed_admission_inputs_retain_the_six_fixed_sources_and_exact_limits() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = TestRoot::new("r3-fixed-admission-inputs");
    write_r3_governance_fixture(root.path());

    let mut retained = super::retain_r3_fixed_admission_inputs_for_test(root.path())
        .expect("the fixed six-source descriptor bundle loads");

    assert_eq!(
        retained.retained_relative_paths_for_test(),
        [
            "docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md",
            "fixtures/cell-current/native-readiness-r3-approval.json",
            "docs/superpowers/specs/2026-08-29-cell-current-native-recipe.md",
            "docs/benchmarks/results/2026-08-29-cell-current-native-recipe-approval.md",
            "fixtures/cell-current/input-manifest-r2.json",
            "fixtures/cell-current/reference-profile-r2-provisional.json",
        ]
    );
    assert_eq!(
            serde_json::to_string(retained.r2_readiness_limits()).unwrap(),
            "{\"per_stream_byte_cap\":1048576,\"raw_byte_cap\":1048576,\"artifact_byte_cap\":1048576,\"attempt_byte_cap\":1073741824,\"maximum_samples\":1000000,\"per_child_wall_timeout_s\":30,\"total_attempt_wall_timeout_s\":22680,\"term_grace_s\":2,\"post_kill_reap_s\":10,\"maximum_child_invocations\":756}"
        );
    retained
        .recheck()
        .expect("unchanged fixed source descriptors recheck before any label work");
}

#[test]
fn r3_fixed_admission_inputs_recheck_rejects_in_place_source_mutation() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = TestRoot::new("r3-fixed-admission-mutation");
    write_r3_governance_fixture(root.path());

    let mut retained = super::retain_r3_fixed_admission_inputs_for_test(root.path())
        .expect("the original fixed sources load");
    let manifest = root
        .path()
        .join("fixtures/cell-current/input-manifest-r2.json");
    let mut changed = fs::read(&manifest).expect("read fixed manifest");
    changed[0] ^= 1;
    fs::write(&manifest, changed).expect("mutate fixed manifest in place");

    assert!(
        retained.recheck().is_err(),
        "a held descriptor must reject a same-length in-place source mutation"
    );
}

#[test]
fn r3_fixed_admission_inputs_recheck_detects_path_replacement_after_retention() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = TestRoot::new("r3-fixed-admission-replacement");
    write_r3_governance_fixture(root.path());

    let mut retained = super::retain_r3_fixed_admission_inputs_for_test(root.path())
        .expect("the original fixed sources load");
    let specification = root
        .path()
        .join("docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md");
    let moved = root.path().join("retained-original-r3-specification.md");
    fs::rename(&specification, &moved).expect("move the originally opened source");
    fs::copy(&moved, &specification).expect("replace the canonical path with equal bytes");

    assert!(
        retained.recheck().is_err(),
        "the retained descriptor must not accept an equal-byte path replacement"
    );
}

#[cfg(unix)]
#[test]
fn r3_fixed_admission_inputs_reject_fifo_without_blocking() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    use std::{
        ffi::CString,
        os::unix::ffi::OsStrExt,
        time::{Duration, Instant},
    };

    let root = TestRoot::new("r3-fixed-admission-fifo");
    write_r3_governance_fixture(root.path());
    let manifest = root
        .path()
        .join("fixtures/cell-current/input-manifest-r2.json");
    fs::remove_file(&manifest).expect("remove the regular manifest fixture");
    let fifo = CString::new(manifest.as_os_str().as_bytes()).expect("FIFO path has no NUL");
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);

    let started = Instant::now();
    assert!(
        super::retain_r3_fixed_admission_inputs_for_test(root.path()).is_err(),
        "a FIFO cannot be an R3 fixed admission source"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the no-follow nonblocking descriptor open must reject a FIFO promptly"
    );
}

#[test]
fn r3_native_tool_production_expectation_is_exact() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let approval = super::load_r3_requirements_approval()
        .expect("the final R3 approval loads before native binding");
    let expectation = super::R3NativeToolExpectation::from_approval(&approval)
        .expect("the parsed approval produces the one fixed native-tool expectation");

    assert_eq!(
        approval.r2_native_tool().argv(),
        super::R3_NATIVE_TOOL_ARGV,
        "the parsed approval retains the exact fixed six-string child argv"
    );

    assert_eq!(
        expectation.launcher_absolute_path,
        PathBuf::from("/opt/homebrew/bin/ngspice")
    );
    assert_eq!(
        expectation.launcher_payload,
        b"../Cellar/ngspice/47/bin/ngspice"
    );
    assert_eq!(
        expectation.target_absolute_path,
        PathBuf::from("/opt/homebrew/Cellar/ngspice/47/bin/ngspice")
    );
    assert_eq!(expectation.target_permission_bits, 0o555);
    assert_eq!(expectation.target_byte_len, 5_045_168);
    assert_eq!(
        expectation.target_sha256.as_str(),
        "5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_retains_and_rechecks_fake_launcher_target_without_execution() {
    let root = TestRoot::new("r3-native-tool-valid");
    let fixture = write_r3_native_tool_fixture(root.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);

    retained
        .recheck()
        .expect("the unchanged fake launcher/target binding rechecks");
    assert_r3_native_tool_descriptors_are_cloexec(&retained);
}

#[cfg(unix)]
#[test]
fn r3_native_tool_uses_the_observed_launcher_payload_for_target_retention() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};

    let root = TestRoot::new("r3-native-tool-observed-payload");
    let fixture = write_r3_native_tool_fixture(root.path());
    let observed_payload = b"../Cellar/ngspice/47/bin/tool___";
    assert_eq!(
        observed_payload.len(),
        super::R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len(),
        "the alternate test launcher payload keeps the frozen 32-byte wire length"
    );
    let observed_target = fixture.target.with_file_name("tool___");
    fs::rename(&fixture.target, &observed_target)
        .expect("move the fake target to the observed launcher leaf");
    fs::remove_file(&fixture.launcher).expect("remove the default fake launcher link");
    symlink(
        std::ffi::OsStr::from_bytes(observed_payload),
        &fixture.launcher,
    )
    .expect("write the alternate fixed-length fake launcher payload");

    let mut expectation = super::R3NativeToolExpectation::for_test(
        fixture.launcher.clone(),
        observed_target.clone(),
        fixture.bytes.len() as u64,
        fixture.target_sha256.clone(),
    )
    .expect("the alternate fake launcher and target paths are descriptor-walked");
    expectation.launcher_payload = observed_payload.to_vec();
    let mut retained = super::R3NativeToolLauncherTarget::retain(expectation)
        .expect("the observed launcher payload selects its actual target leaf");

    assert_eq!(
        retained.target_identity.file_type,
        libc::S_IFREG as u32,
        "the retained target identity explicitly records the regular-file type"
    );
    assert_eq!(
        retained.target_identity.absolute_path, observed_target,
        "the retained target identity records the observed launcher-selected path"
    );
    retained
        .recheck()
        .expect("the fresh recheck reuses the fresh observed launcher payload");
}

#[cfg(unix)]
#[test]
fn r3_native_tool_rejects_unsafe_observed_launcher_payloads() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};

    let mut control = TEST_NATIVE_LAUNCHER_PAYLOAD.as_bytes().to_vec();
    control[3] = b'\x01';
    let mut above_root = b"../".repeat(10);
    above_root.extend_from_slice(b"xx");
    for (case, payload) in [
        (
            "absolute",
            fixed_length_native_launcher_payload(b"/absolute/"),
        ),
        (
            "dot",
            fixed_length_native_launcher_payload(b"../Cellar/ngspice/47/bin/./"),
        ),
        ("control", control),
        ("above-root", above_root),
    ] {
        assert_eq!(
            payload.len(),
            super::R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len(),
            "the {case} case reaches descriptor-relative payload parsing at the fixed length"
        );
        let root = TestRoot::new(&format!("r3-native-tool-unsafe-payload-{case}"));
        let fixture = write_r3_native_tool_fixture(root.path());
        fs::remove_file(&fixture.launcher).expect("remove the default fake launcher link");
        symlink(std::ffi::OsStr::from_bytes(&payload), &fixture.launcher)
            .expect("write the unsafe fake launcher payload");
        let mut expectation = super::R3NativeToolExpectation::for_test(
            fixture.launcher.clone(),
            fixture.target.clone(),
            fixture.bytes.len() as u64,
            fixture.target_sha256.clone(),
        )
        .expect("the fake paths are descriptor-walked");
        expectation.launcher_payload = payload;
        assert!(
            super::R3NativeToolLauncherTarget::retain(expectation).is_err(),
            "an unsafe observed launcher payload ({case}) cannot select a native target"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_native_tool_rejects_launcher_payloads_longer_than_the_fixed_readlink_buffer() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};

    let root = TestRoot::new("r3-native-tool-readlink-buffer");
    let fixture = write_r3_native_tool_fixture(root.path());
    let payload = b"../Cellar/ngspice/47/bin/ngspiceX";
    assert_eq!(
        payload.len(),
        33,
        "the oversized payload fills the stack buffer"
    );
    fs::remove_file(&fixture.launcher).expect("remove the default fake launcher link");
    symlink(std::ffi::OsStr::from_bytes(payload), &fixture.launcher)
        .expect("write a 33-byte launcher payload");
    let expectation = super::R3NativeToolExpectation::for_test(
        fixture.launcher.clone(),
        fixture.target.clone(),
        fixture.bytes.len() as u64,
        fixture.target_sha256.clone(),
    )
    .expect("the fake paths are descriptor-walked");
    let (parent, name) = super::open_r3_native_launcher_parent(&expectation)
        .expect("open the fake launcher parent without following its leaf");

    assert!(
        super::r3_native_readlinkat(&parent, &name, "test launcher").is_err(),
        "a launcher payload longer than the exact 32-byte layout is rejected"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_rejects_target_ancestor_symlink_and_non_symlink_launcher_leaf() {
    use std::os::unix::fs::symlink;

    let ancestor = TestRoot::new("r3-native-tool-target-ancestor-symlink");
    let fixture = write_r3_native_tool_fixture(ancestor.path());
    let cellar = ancestor.path().join("homebrew/Cellar");
    let moved_cellar = ancestor.path().join("moved-Cellar");
    fs::rename(&cellar, &moved_cellar).expect("move the fake target ancestor");
    symlink(&moved_cellar, &cellar).expect("replace the fake target ancestor with a symlink");
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a target ancestor symlink cannot participate in descriptor-relative resolution"
    );

    let ordinary = TestRoot::new("r3-native-tool-ordinary-launcher");
    let fixture = write_r3_native_tool_fixture(ordinary.path());
    fs::remove_file(&fixture.launcher).expect("remove the fake launcher symlink");
    fs::write(&fixture.launcher, b"not a launcher symlink")
        .expect("replace the launcher leaf with a regular file");
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a regular launcher leaf cannot replace the required symbolic link"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_recheck_rejects_launcher_replacement_and_payload_change() {
    use std::os::unix::fs::symlink;

    let replacement = TestRoot::new("r3-native-tool-launcher-replacement");
    let fixture = write_r3_native_tool_fixture(replacement.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);
    let moved = replacement.path().join("retained-launcher");
    fs::rename(&fixture.launcher, &moved).expect("move the retained launcher link");
    symlink(TEST_NATIVE_LAUNCHER_PAYLOAD, &fixture.launcher)
        .expect("replace the launcher with equal payload bytes");
    assert!(
        retained.recheck().is_err(),
        "an equal-payload launcher replacement changes its retained lstat identity"
    );

    let changed = TestRoot::new("r3-native-tool-launcher-payload");
    let fixture = write_r3_native_tool_fixture(changed.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);
    fs::remove_file(&fixture.launcher).expect("remove the original launcher link");
    symlink("../Cellar/ngspice/47/bin/other", &fixture.launcher)
        .expect("write a launcher link with the wrong raw payload");
    assert!(
        retained.recheck().is_err(),
        "a changed launcher payload is not an approved target resolution"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_recheck_rejects_target_mutation_and_equal_byte_replacement() {
    let mutation = TestRoot::new("r3-native-tool-target-mutation");
    let fixture = write_r3_native_tool_fixture(mutation.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);
    let mut changed = fixture.bytes.clone();
    changed[0] ^= 1;
    set_test_native_target_mode(&fixture.target, 0o755);
    fs::write(&fixture.target, changed).expect("mutate the held target in place");
    set_test_native_target_mode(&fixture.target, 0o555);
    assert!(
        retained.recheck().is_err(),
        "a same-length in-place target mutation changes the streamed digest"
    );

    let replacement = TestRoot::new("r3-native-tool-target-replacement");
    let fixture = write_r3_native_tool_fixture(replacement.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);
    let moved = replacement.path().join("retained-native-target");
    fs::rename(&fixture.target, &moved).expect("move the retained target file");
    fs::write(&fixture.target, &fixture.bytes).expect("replace the target with equal raw bytes");
    set_test_native_target_mode(&fixture.target, 0o555);
    assert!(
        retained.recheck().is_err(),
        "an equal-byte target replacement changes the fresh path descriptor identity"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_recheck_rejects_target_mode_and_length_changes() {
    let mode = TestRoot::new("r3-native-tool-recheck-mode");
    let fixture = write_r3_native_tool_fixture(mode.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);
    set_test_native_target_mode(&fixture.target, 0o755);
    assert!(
        retained.recheck().is_err(),
        "a retained target mode change is refused before any later workflow action"
    );

    let length = TestRoot::new("r3-native-tool-recheck-length");
    let fixture = write_r3_native_tool_fixture(length.path());
    let mut retained = retain_r3_native_tool_fixture(&fixture);
    set_test_native_target_mode(&fixture.target, 0o755);
    fs::write(&fixture.target, &fixture.bytes[..fixture.bytes.len() - 1])
        .expect("shorten the fake target after descriptor retention");
    set_test_native_target_mode(&fixture.target, 0o555);
    assert!(
        retained.recheck().is_err(),
        "a retained target length change is refused before any later workflow action"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_rejects_special_leaves_mode_length_and_hash_without_blocking() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
        time::{Duration, Instant},
    };

    let symlinked = TestRoot::new("r3-native-tool-target-symlink");
    let fixture = write_r3_native_tool_fixture(symlinked.path());
    fs::remove_file(&fixture.target).expect("remove regular target before symlink case");
    let outside = symlinked.path().join("outside-target");
    fs::write(&outside, &fixture.bytes).expect("write outside target bytes");
    symlink(&outside, &fixture.target).expect("replace target leaf with symlink");
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a target symlink cannot pass the no-follow leaf open"
    );

    let fifo = TestRoot::new("r3-native-tool-target-fifo");
    let fixture = write_r3_native_tool_fixture(fifo.path());
    fs::remove_file(&fixture.target).expect("remove regular target before FIFO case");
    let fifo_name = CString::new(fixture.target.as_os_str().as_bytes())
        .expect("fake FIFO target path has no NUL");
    assert_eq!(unsafe { libc::mkfifo(fifo_name.as_ptr(), 0o600) }, 0);
    let started = Instant::now();
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a target FIFO is not an executable regular file"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the native target leaf open must stay nonblocking for a FIFO"
    );

    let mode = TestRoot::new("r3-native-tool-target-mode");
    let fixture = write_r3_native_tool_fixture(mode.path());
    set_test_native_target_mode(&fixture.target, 0o755);
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a target mode other than exact 0555 is refused"
    );

    let length = TestRoot::new("r3-native-tool-target-length");
    let fixture = write_r3_native_tool_fixture(length.path());
    set_test_native_target_mode(&fixture.target, 0o755);
    fs::write(&fixture.target, &fixture.bytes[..fixture.bytes.len() - 1])
        .expect("shorten fake target by one byte");
    set_test_native_target_mode(&fixture.target, 0o555);
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a target length below the frozen exact length is refused"
    );

    let hash = TestRoot::new("r3-native-tool-target-hash");
    let fixture = write_r3_native_tool_fixture(hash.path());
    let mut changed = fixture.bytes.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    set_test_native_target_mode(&fixture.target, 0o755);
    fs::write(&fixture.target, changed).expect("change fake target digest at fixed length");
    set_test_native_target_mode(&fixture.target, 0o555);
    assert!(
        retain_r3_native_tool_fixture_result(&fixture).is_err(),
        "a target SHA-256 mismatch is refused"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_tool_recheck_requires_fd_cloexec() {
    use std::os::unix::io::AsRawFd;

    for role in ["launcher parent", "target parent", "target file"] {
        let root = TestRoot::new(&format!("r3-native-tool-cloexec-{role}"));
        let fixture = write_r3_native_tool_fixture(root.path());
        let mut retained = retain_r3_native_tool_fixture(&fixture);
        assert_r3_native_tool_descriptors_are_cloexec(&retained);

        let descriptor = match role {
            "launcher parent" => retained.launcher_parent.directory.as_raw_fd(),
            "target parent" => retained.target_parent.directory.as_raw_fd(),
            "target file" => retained.target_file.as_raw_fd(),
            _ => unreachable!("the test enumerates all retained native descriptor roles"),
        };
        let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFD) };
        assert!(flags >= 0, "read retained {role} descriptor flags");
        assert_eq!(
            unsafe { libc::fcntl(descriptor, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
            0,
            "clear FD_CLOEXEC only in this fake test"
        );
        assert!(
            retained.recheck().is_err(),
            "a retained native {role} descriptor without FD_CLOEXEC is refused"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_repository_anchor_rejects_release_executable_without_exact_0755_mode() {
    use std::os::unix::fs::PermissionsExt;

    let root = TestRoot::new("r3-release-executable-wrong-mode");
    write_r3_release_anchor_fixture(root.path());
    let executable = r3_release_executable(root.path());
    let mut permissions = fs::metadata(&executable)
        .expect("inspect fake release executable permissions")
        .permissions();
    permissions.set_mode(0o744);
    fs::set_permissions(&executable, permissions)
        .expect("make fake release executable executable but not exact 0755");

    assert!(
        super::resolve_r3_repository_anchor_for_test(&executable).is_err(),
        "a release executable with an executable but nonexact mode cannot select the R3 anchor"
    );
}

#[cfg(unix)]
#[test]
fn r3_repository_anchor_rejects_release_executable_above_the_64_mib_cap() {
    let root = TestRoot::new("r3-release-executable-over-cap");
    write_r3_release_anchor_fixture(root.path());
    let executable = r3_release_executable(root.path());
    fs::OpenOptions::new()
        .write(true)
        .open(&executable)
        .expect("open fake release executable for sparse length change")
        .set_len(super::R3_RELEASE_EXECUTABLE_MAX_BYTES + 1)
        .expect("extend fake release executable beyond the R3 cap");

    assert!(
        super::resolve_r3_repository_anchor_for_test(&executable).is_err(),
        "a release executable above the fixed 64 MiB cap cannot select the R3 anchor"
    );

    let empty = TestRoot::new("r3-release-executable-empty");
    write_r3_release_anchor_fixture(empty.path());
    let empty_executable = r3_release_executable(empty.path());
    fs::write(&empty_executable, []).expect("truncate fake release executable to zero bytes");
    set_test_release_executable_mode(&empty_executable, 0o755);
    assert!(
        super::resolve_r3_repository_anchor_for_test(&empty_executable).is_err(),
        "a zero-length release executable cannot select the R3 anchor"
    );
}

#[cfg(unix)]
#[test]
fn r3_repository_anchor_rejects_special_release_executable_leaves_without_blocking() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
        time::{Duration, Instant},
    };

    let symlinked = TestRoot::new("r3-release-executable-symlink");
    write_r3_release_anchor_fixture(symlinked.path());
    let executable = r3_release_executable(symlinked.path());
    fs::remove_file(&executable).expect("remove the fake regular release executable");
    let outside = symlinked.path().join("outside-release-executable");
    fs::write(&outside, b"outside release executable")
        .expect("write an outside regular file for the symlink case");
    set_test_release_executable_mode(&outside, 0o755);
    symlink(&outside, &executable).expect("replace the release executable leaf with a symlink");
    assert!(
        super::resolve_r3_repository_anchor_for_test(&executable).is_err(),
        "a symbolic-link release executable leaf cannot select the R3 anchor"
    );

    let fifo = TestRoot::new("r3-release-executable-fifo");
    write_r3_release_anchor_fixture(fifo.path());
    let executable = r3_release_executable(fifo.path());
    fs::remove_file(&executable).expect("remove the fake regular release executable");
    let fifo_name = CString::new(executable.as_os_str().as_bytes())
        .expect("fake release-executable FIFO path has no NUL");
    assert_eq!(unsafe { libc::mkfifo(fifo_name.as_ptr(), 0o755) }, 0);
    let started = Instant::now();
    assert!(
        super::resolve_r3_repository_anchor_for_test(&executable).is_err(),
        "a FIFO cannot be the R3 release executable"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the no-follow nonblocking release-executable open must reject a FIFO promptly"
    );
}

#[cfg(unix)]
#[test]
fn r3_repository_anchor_requires_fd_cloexec_on_all_release_descriptors() {
    use std::os::unix::io::AsRawFd;

    for role in [
        "repository",
        "target",
        "release",
        "file",
        "worktree_git",
        "common_git",
    ] {
        let root = TestRoot::new(&format!("r3-release-anchor-cloexec-{role}"));
        write_r3_release_anchor_fixture(root.path());
        let anchor =
            super::resolve_r3_repository_anchor_for_test(&r3_release_executable(root.path()))
                .expect("the fake exact release layout anchors before close-on-exec mutation");
        let descriptor = match role {
            "repository" => anchor.repository.directory.as_raw_fd(),
            "target" => anchor._target.directory.as_raw_fd(),
            "release" => anchor._release.directory.as_raw_fd(),
            "file" => anchor._release_executable.as_raw_fd(),
            "worktree_git" => anchor._worktree_git.directory.as_raw_fd(),
            "common_git" => anchor._common_git.directory.as_raw_fd(),
            _ => unreachable!("the test enumerates all release-anchor descriptor roles"),
        };
        let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFD) };
        assert!(flags >= 0, "read retained {role} descriptor flags");
        assert_eq!(
            unsafe { libc::fcntl(descriptor, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
            0,
            "clear FD_CLOEXEC only in this fake test"
        );
        assert!(
            anchor.require_release_descriptors_cloexec().is_err(),
            "a retained R3 release-anchor {role} descriptor without FD_CLOEXEC is refused"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_release_executable_retains_and_rechecks_fake_identity_without_admission() {
    let root = TestRoot::new("r3-release-executable-valid");
    let fixture = write_r3_release_executable_fixture(root.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);

    assert_eq!(retained.identity.file_type, libc::S_IFREG as u32);
    assert_eq!(retained.identity.file_mode, 33_261);
    assert_eq!(
        retained.identity.descriptor.byte_len,
        fixture.bytes.len() as u64
    );
    assert_eq!(retained.identity.absolute_path, fixture.executable);
    assert_eq!(retained.identity.sha256, fixture.sha256);
    retained
        .recheck()
        .expect("the unchanged release executable rechecks by descriptors only");
    assert_r3_release_executable_descriptors_are_cloexec(&retained);
}

#[cfg(unix)]
#[test]
fn r3_release_executable_recheck_rejects_same_inode_mutation_and_equal_byte_replacement() {
    use std::os::unix::fs::MetadataExt;

    let mutation = TestRoot::new("r3-release-executable-mutation");
    let fixture = write_r3_release_executable_fixture(mutation.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let original_inode = fs::metadata(&fixture.executable)
        .expect("inspect the fake retained release executable")
        .ino();
    let mut changed = fixture.bytes.clone();
    changed[0] ^= 1;
    fs::write(&fixture.executable, changed).expect("mutate the held release executable in place");
    assert_eq!(
        fs::metadata(&fixture.executable)
            .expect("inspect the fake in-place-mutated release executable")
            .ino(),
        original_inode,
        "the mutation case keeps the held executable inode"
    );
    assert!(
        retained.recheck().is_err(),
        "a same-inode release-executable mutation changes its streamed identity"
    );

    let replacement = TestRoot::new("r3-release-executable-replacement");
    let fixture = write_r3_release_executable_fixture(replacement.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let original_inode = fs::metadata(&fixture.executable)
        .expect("inspect the fake retained release executable")
        .ino();
    let moved = replacement.path().join("retained-release-executable");
    fs::rename(&fixture.executable, &moved)
        .expect("move the retained release executable away from its fixed path");
    fs::write(&fixture.executable, &fixture.bytes)
        .expect("replace the release executable with equal bytes");
    set_test_release_executable_mode(&fixture.executable, 0o755);
    assert_ne!(
        fs::metadata(&fixture.executable)
            .expect("inspect the equal-byte replacement release executable")
            .ino(),
        original_inode,
        "the replacement case uses a different fixed-path executable inode"
    );
    assert!(
        retained.recheck().is_err(),
        "an equal-byte release-executable replacement changes the fresh path descriptor"
    );

    let ancestor = TestRoot::new("r3-release-executable-target-replacement");
    let fixture = write_r3_release_executable_fixture(ancestor.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let target = ancestor.path().join("target");
    let original_target_inode = fs::metadata(&target)
        .expect("inspect the fake retained target directory")
        .ino();
    let moved_target = ancestor.path().join("retained-target-directory");
    fs::rename(&target, &moved_target)
        .expect("move the retained target directory away from its fixed path");
    fs::create_dir_all(target.join("release"))
        .expect("create a replacement target/release directory hierarchy");
    fs::write(target.join("release/cell_current"), &fixture.bytes)
        .expect("write an equal-byte release executable below replacement ancestors");
    set_test_release_executable_mode(&target.join("release/cell_current"), 0o755);
    assert_ne!(
        fs::metadata(&target)
            .expect("inspect the replacement target directory")
            .ino(),
        original_target_inode,
        "the ancestor replacement case uses a different target-directory inode"
    );
    assert!(
        retained.recheck().is_err(),
        "a replaced target ancestor changes the fresh no-follow descriptor hierarchy"
    );
}

#[cfg(unix)]
#[test]
fn r3_release_executable_recheck_rejects_replaced_and_symlinked_release_and_repository_ancestors() {
    use std::os::unix::{fs::symlink, fs::MetadataExt};

    let release_replacement = TestRoot::new("r3-release-executable-release-replacement");
    let fixture = write_r3_release_executable_fixture(release_replacement.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let release = release_replacement.path().join("target/release");
    let original_release_inode = fs::metadata(&release)
        .expect("inspect the fake retained release directory")
        .ino();
    let moved_release = release_replacement
        .path()
        .join("retained-release-directory");
    fs::rename(&release, &moved_release)
        .expect("move the retained release directory away from its fixed path");
    fs::create_dir_all(&release).expect("create a replacement release directory");
    fs::write(release.join("cell_current"), &fixture.bytes)
        .expect("write an equal-byte release executable below replacement release directory");
    set_test_release_executable_mode(&release.join("cell_current"), 0o755);
    assert_ne!(
        fs::metadata(&release)
            .expect("inspect the replacement release directory")
            .ino(),
        original_release_inode,
        "the release-ancestor replacement uses a different release-directory inode"
    );
    assert!(
        retained.recheck().is_err(),
        "a replaced release ancestor changes the fresh no-follow descriptor hierarchy"
    );

    let release_symlink = TestRoot::new("r3-release-executable-release-symlink");
    let fixture = write_r3_release_executable_fixture(release_symlink.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let release = release_symlink.path().join("target/release");
    let moved_release = release_symlink.path().join("retained-release-directory");
    fs::rename(&release, &moved_release)
        .expect("move the retained release directory away before symlinking it");
    symlink(&moved_release, &release)
        .expect("replace the fake release ancestor with a symbolic link");
    assert!(
        retained.recheck().is_err(),
        "a symlinked release ancestor cannot recheck the descriptor hierarchy"
    );
    drop(retained);
    fs::remove_file(&release).expect("remove the fake release symlink before test cleanup");
    fs::rename(&moved_release, &release)
        .expect("restore the fake release directory before test cleanup");

    let repository_replacement = TestRoot::new("r3-release-executable-repository-replacement");
    let fixture = write_r3_release_executable_fixture(repository_replacement.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let repository = repository_replacement.path().to_path_buf();
    let original_repository_inode = fs::metadata(&repository)
        .expect("inspect the fake retained repository directory")
        .ino();
    let moved_repository = repository.with_file_name("retained-r3-release-repository");
    fs::rename(&repository, &moved_repository)
        .expect("move the retained repository away from its fixed path");
    let _replacement = write_r3_release_executable_fixture(&repository);
    assert_ne!(
        fs::metadata(&repository)
            .expect("inspect the replacement repository directory")
            .ino(),
        original_repository_inode,
        "the repository-ancestor replacement uses a different repository inode"
    );
    assert!(
        retained.recheck().is_err(),
        "a replaced repository ancestor changes the fresh no-follow descriptor hierarchy"
    );
    drop(retained);
    fs::remove_dir_all(&moved_repository)
        .expect("remove the moved retained repository before test cleanup");

    let repository_symlink = TestRoot::new("r3-release-executable-repository-symlink");
    let fixture = write_r3_release_executable_fixture(repository_symlink.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let repository = repository_symlink.path().to_path_buf();
    let moved_repository = repository.with_file_name("retained-r3-release-repository-link");
    fs::rename(&repository, &moved_repository)
        .expect("move the retained repository away before symlinking it");
    symlink(&moved_repository, &repository)
        .expect("replace the fake repository ancestor with a symbolic link");
    assert!(
        retained.recheck().is_err(),
        "a symlinked repository ancestor cannot recheck the descriptor hierarchy"
    );
    drop(retained);
    fs::remove_file(&repository).expect("remove the fake repository symlink before test cleanup");
    fs::rename(&moved_repository, &repository)
        .expect("restore the fake repository directory before test cleanup");
}

#[cfg(unix)]
#[test]
fn r3_release_executable_recheck_rejects_mode_length_and_digest_changes() {
    let mode = TestRoot::new("r3-release-executable-recheck-mode");
    let fixture = write_r3_release_executable_fixture(mode.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    set_test_release_executable_mode(&fixture.executable, 0o744);
    assert!(
        retained.recheck().is_err(),
        "a release executable with a changed mode cannot recheck"
    );

    let length = TestRoot::new("r3-release-executable-recheck-length");
    let fixture = write_r3_release_executable_fixture(length.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    fs::OpenOptions::new()
        .write(true)
        .open(&fixture.executable)
        .expect("open fake release executable for length change")
        .set_len(fixture.bytes.len() as u64 + 1)
        .expect("extend fake release executable after retention");
    assert!(
        retained.recheck().is_err(),
        "a release executable with a changed length cannot recheck"
    );

    let digest = TestRoot::new("r3-release-executable-recheck-digest");
    let fixture = write_r3_release_executable_fixture(digest.path());
    let mut retained = retain_r3_release_executable_fixture(&fixture);
    let mut changed = fixture.bytes.clone();
    let final_byte = changed.len() - 1;
    changed[final_byte] ^= 1;
    fs::write(&fixture.executable, changed)
        .expect("change fake release executable digest at fixed length");
    assert!(
        retained.recheck().is_err(),
        "a release executable with a changed digest cannot recheck"
    );
}

#[cfg(unix)]
#[test]
fn r3_release_executable_recheck_requires_fd_cloexec() {
    use std::os::unix::io::AsRawFd;

    for role in ["repository", "target", "release", "file"] {
        let root = TestRoot::new(&format!("r3-release-executable-cloexec-{role}"));
        let fixture = write_r3_release_executable_fixture(root.path());
        let mut retained = retain_r3_release_executable_fixture(&fixture);
        assert_r3_release_executable_descriptors_are_cloexec(&retained);

        let descriptor = match role {
            "repository" => retained.repository.directory.as_raw_fd(),
            "target" => retained.target.directory.as_raw_fd(),
            "release" => retained.release.directory.as_raw_fd(),
            "file" => retained.file.as_raw_fd(),
            _ => unreachable!("the test enumerates all release-executable descriptor roles"),
        };
        let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFD) };
        assert!(flags >= 0, "read retained {role} descriptor flags");
        assert_eq!(
            unsafe { libc::fcntl(descriptor, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
            0,
            "clear FD_CLOEXEC only in this fake test"
        );
        assert!(
            retained.recheck().is_err(),
            "a retained release-executable {role} descriptor without FD_CLOEXEC is refused"
        );
    }
}

#[test]
fn r3_provisioned_source_policy_binds_the_exact_static_table_and_root_digest() {
    let policy = super::r3_provisioned_source_policy()
        .expect("the fixed R3 provisioned-source policy is internally valid");

    assert_eq!(
        policy.provisioned_root_literal,
        ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate-r3/"
    );
    assert_eq!(policy.entries.len(), 12);
    assert_eq!(policy.total_byte_len, 15_390_653);
    assert_eq!(
        policy.root_content_sha256.as_str(),
        "190754a95f54c3089de2e4ee48fff5d90f1c10f32498b2f7c5e20ac7892c9c6a"
    );
    assert_eq!(
        super::R3_PROVISIONED_SOURCE_ROOT_DIGEST_DOMAIN,
        b"powerscope.cell_current.r3.native_source_candidate_root.v1\0"
    );
    assert_eq!(
        policy
            .entries
            .iter()
            .map(|entry| (
                entry.relative_path.as_str(),
                entry.byte_len,
                entry.sha256.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
                813,
                "1099e3641c46d241852db47974540b3ad161e20e01b74f2fd5cc152627011909"
            ),
            (
                "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
                953,
                "1e2261e7a2f4e20b2ecbde8d1f16fe2071281487a83aa03846bb9f68b61ad30d"
            ),
            (
                "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
                1719,
                "269a52c37a62358e0cb9f4bf38a8d93896621c70fbe2615b39ba05afdffb97ea"
            ),
            (
                "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
                3504,
                "9b06a4257c1be90d1b1722511b7017bef75f6c70f35c876cf0857fb62968f9bb"
            ),
            (
                "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
                3421,
                "e758b3843d313bd4e8c2584fe583f9fc679541d84f5b3e2110a377da1d384c5f"
            ),
            (
                "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice",
                962,
                "24a3b29d7d7f26f99098811c31eb5497950a3aed520ab83768a96f35467fe818"
            ),
            (
                "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice",
                66384,
                "0c03b2e5727c414942f1d2b27e19a68724fb84be90b2c73b361ad41779311130"
            ),
            (
                "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice",
                1109307,
                "3d706d50cf2e57175aea78bcf27e4ee07d9f750b154a4b06e6090531364a831b"
            ),
            (
                "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice",
                1039,
                "05e258ab6724c8276cc058f6dba732e8024c5f0bb79ff3131ca219143491d631"
            ),
            (
                "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice",
                88134,
                "69401f9b657f9ebb20d201d39e3fbf36b68628307d6fa982168fa51db3e77b03"
            ),
            (
                "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice",
                1314282,
                "f575eef5caea7f9638fa7e1b0078aedcf6d8513f5499b5bb79399186557881f2"
            ),
            (
                "orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib",
                12800135,
                "ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9"
            ),
        ]
    );
    assert_eq!(
        super::r3_provisioned_source_root_content_sha256(&policy.entries)
            .expect("the exact static source table has a bounded root-content preimage"),
        policy.root_content_sha256
    );
}

#[cfg(unix)]
#[test]
fn r3_provisioned_source_root_retains_and_rechecks_the_exact_fake_tree_without_admission() {
    let root = TestRoot::new("r3-provisioned-source-root-valid");
    let fixture = write_r3_provisioned_source_fixture(root.path());
    let mut retained = retain_r3_provisioned_source_fixture(&fixture);

    assert_eq!(retained.files.len(), fixture.entries.len());
    assert_eq!(retained.policy.entries, fixture.policy.entries);
    retained
        .recheck()
        .expect("the unchanged fake provisioned root rechecks without admission side effects");
    assert_r3_provisioned_source_descriptors_are_cloexec(&retained);
}

#[cfg(unix)]
#[test]
fn r3_provisioned_source_root_rejects_missing_extra_and_unsafe_tree_entries() {
    let missing = TestRoot::new("r3-provisioned-source-root-missing");
    let fixture = write_r3_provisioned_source_fixture(missing.path());
    fs::remove_file(fixture.entry_path(0)).expect("remove an expected fake provisioned source");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "a missing expected provisioned source is refused"
    );

    let extra_file = TestRoot::new("r3-provisioned-source-root-extra-file");
    let fixture = write_r3_provisioned_source_fixture(extra_file.path());
    fs::write(
        fixture.provisioned_root.join("unexpected.spice"),
        b"extra\n",
    )
    .expect("write an extra fake provisioned source");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "an extra regular file is refused"
    );

    let extra_directory = TestRoot::new("r3-provisioned-source-root-extra-directory");
    let fixture = write_r3_provisioned_source_fixture(extra_directory.path());
    fs::create_dir(fixture.provisioned_root.join("unexpected-directory"))
        .expect("create an extra fake provisioned directory");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "an extra directory is refused"
    );

    let unsafe_name = TestRoot::new("r3-provisioned-source-root-unsafe-name");
    let fixture = write_r3_provisioned_source_fixture(unsafe_name.path());
    fs::write(
        fixture.provisioned_root.join("unsafe name.spice"),
        b"unsafe\n",
    )
    .expect("write an unsafe fake provisioned name");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "a nonportable provisioned-tree name is refused"
    );

    let oversized_name = TestRoot::new("r3-provisioned-source-root-oversized-name");
    let fixture = write_r3_provisioned_source_fixture(oversized_name.path());
    fs::write(
        fixture.provisioned_root.join("a".repeat(241)),
        b"oversized\n",
    )
    .expect("write a fake provisioned entry over the fixed component bound");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "an oversized source-tree entry is rejected during descriptor-relative enumeration"
    );

    assert!(
        !super::r3_is_safe_provisioned_source_component_bytes(&[
            0xff, b's', b'p', b'i', b'c', b'e'
        ]),
        "the raw directory-entry validator rejects non-UTF-8 names before string decoding"
    );
    assert!(
            !super::r3_is_safe_provisioned_source_component_bytes(&vec![b'a'; 241]),
            "the raw directory-entry validator bounds a portable source-name component before it can be collected"
        );
}

#[cfg(unix)]
#[test]
fn r3_provisioned_source_root_rejects_symlinked_hardlinked_and_special_entries_without_blocking() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
        time::{Duration, Instant},
    };

    let symlinked = TestRoot::new("r3-provisioned-source-root-symlink");
    let fixture = write_r3_provisioned_source_fixture(symlinked.path());
    let expected = fixture.entry_path(0);
    let outside = symlinked.path().join("outside-source.spice");
    fs::write(&outside, &fixture.entries[0].1)
        .expect("write outside bytes for the fake provisioned symlink attack");
    fs::remove_file(&expected).expect("remove the fake expected source before symlinking it");
    symlink(&outside, &expected).expect("replace an expected source with a symlink");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "a symlinked expected provisioned source is refused"
    );

    let hardlinked = TestRoot::new("r3-provisioned-source-root-hardlink");
    let fixture = write_r3_provisioned_source_fixture(hardlinked.path());
    let expected = fixture.entry_path(0);
    let outside = hardlinked.path().join("outside-linked-source.spice");
    fs::write(&outside, &fixture.entries[0].1)
        .expect("write outside bytes for the fake provisioned hard-link attack");
    fs::remove_file(&expected).expect("remove the fake expected source before hard-linking it");
    fs::hard_link(&outside, &expected).expect("replace an expected source with a hard link");
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "a hard-linked expected provisioned source is refused"
    );

    let fifo = TestRoot::new("r3-provisioned-source-root-fifo");
    let fixture = write_r3_provisioned_source_fixture(fifo.path());
    let expected = fixture.entry_path(0);
    fs::remove_file(&expected).expect("remove the fake expected source before making a FIFO");
    let fifo_name = CString::new(expected.as_os_str().as_bytes())
        .expect("the fake provisioned FIFO path has no NUL");
    assert_eq!(unsafe { libc::mkfifo(fifo_name.as_ptr(), 0o600) }, 0);
    let started = Instant::now();
    assert!(
        retain_r3_provisioned_source_fixture_result(&fixture).is_err(),
        "a FIFO expected provisioned source is refused"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the no-follow nonblocking provisioned-source check must reject a FIFO promptly"
    );
}

#[cfg(unix)]
#[test]
fn r3_provisioned_source_root_recheck_rejects_mutation_replacement_and_root_changes() {
    use std::os::unix::{fs::symlink, fs::MetadataExt};

    let mutation = TestRoot::new("r3-provisioned-source-root-mutation");
    let fixture = write_r3_provisioned_source_fixture(mutation.path());
    let mut retained = retain_r3_provisioned_source_fixture(&fixture);
    let expected = fixture.entry_path(0);
    let original_inode = fs::metadata(&expected)
        .expect("inspect the fake retained provisioned source")
        .ino();
    let mut changed = fixture.entries[0].1.clone();
    changed[0] ^= 1;
    fs::write(&expected, changed).expect("mutate a retained provisioned source in place");
    assert_eq!(
        fs::metadata(&expected)
            .expect("inspect the fake in-place-mutated provisioned source")
            .ino(),
        original_inode,
        "the mutation case keeps the retained source inode"
    );
    assert!(
        retained.recheck().is_err(),
        "a same-inode provisioned-source mutation changes its held streamed identity"
    );

    let replacement = TestRoot::new("r3-provisioned-source-root-replacement");
    let fixture = write_r3_provisioned_source_fixture(replacement.path());
    let mut retained = retain_r3_provisioned_source_fixture(&fixture);
    let expected = fixture.entry_path(0);
    let original_inode = fs::metadata(&expected)
        .expect("inspect the fake retained provisioned source")
        .ino();
    let moved = replacement.path().join("retained-provisioned-source.spice");
    fs::rename(&expected, &moved)
        .expect("move a retained provisioned source away from its fixed path");
    fs::write(&expected, &fixture.entries[0].1)
        .expect("replace the provisioned source with equal bytes");
    assert_ne!(
        fs::metadata(&expected)
            .expect("inspect the equal-byte replacement provisioned source")
            .ino(),
        original_inode,
        "the replacement case uses a different fixed-path source inode"
    );
    assert!(
        retained.recheck().is_err(),
        "an equal-byte provisioned-source replacement changes the fresh descriptor identity"
    );

    let root_replacement = TestRoot::new("r3-provisioned-source-root-directory-replacement");
    let fixture = write_r3_provisioned_source_fixture(root_replacement.path());
    let mut retained = retain_r3_provisioned_source_fixture(&fixture);
    let original_root_inode = fs::metadata(&fixture.provisioned_root)
        .expect("inspect the fake retained provisioned root")
        .ino();
    let moved_root = root_replacement.path().join("retained-provisioned-root");
    fs::rename(&fixture.provisioned_root, &moved_root)
        .expect("move the retained provisioned root away from its fixed path");
    let replacement = write_r3_provisioned_source_fixture(root_replacement.path());
    assert_ne!(
        fs::metadata(&replacement.provisioned_root)
            .expect("inspect the replacement provisioned root")
            .ino(),
        original_root_inode,
        "the provisioned-root replacement uses a different root inode"
    );
    assert!(
        retained.recheck().is_err(),
        "a replaced provisioned root changes the fresh descriptor identity"
    );
    drop(retained);
    fs::remove_dir_all(&moved_root).expect("remove the moved provisioned root before test cleanup");

    let root_symlink = TestRoot::new("r3-provisioned-source-root-directory-symlink");
    let fixture = write_r3_provisioned_source_fixture(root_symlink.path());
    let mut retained = retain_r3_provisioned_source_fixture(&fixture);
    let moved_root = root_symlink.path().join("retained-provisioned-root-link");
    fs::rename(&fixture.provisioned_root, &moved_root)
        .expect("move the retained provisioned root before symlinking it");
    symlink(&moved_root, &fixture.provisioned_root)
        .expect("replace the fake provisioned root with a symbolic link");
    assert!(
        retained.recheck().is_err(),
        "a symlinked provisioned root cannot recheck through a no-follow path"
    );
    drop(retained);
    fs::remove_file(&fixture.provisioned_root)
        .expect("remove the fake provisioned-root symlink before test cleanup");
    fs::rename(&moved_root, &fixture.provisioned_root)
        .expect("restore the fake provisioned root before test cleanup");
}

#[cfg(unix)]
#[test]
fn r3_provisioned_source_root_recheck_rejects_replaced_and_symlinked_nested_directories() {
    use std::os::unix::fs::symlink;

    for relative_directory in ["hd/cells", "pr/cells"] {
        let replacement = TestRoot::new(&format!(
            "r3-provisioned-source-nested-directory-replacement-{}",
            relative_directory.replace('/', "-")
        ));
        let fixture = write_r3_provisioned_source_fixture(replacement.path());
        let mut retained = retain_r3_provisioned_source_fixture(&fixture);
        let directory = fixture.provisioned_root.join(relative_directory);
        let moved = replacement
            .path()
            .join(format!("retained-{}", relative_directory.replace('/', "-")));
        fs::rename(&directory, &moved)
            .expect("move the retained nested source directory out of its fixed path");
        for (relative_path, bytes) in &fixture.entries {
            if relative_path.starts_with(&format!("{relative_directory}/")) {
                let destination = fixture.provisioned_root.join(relative_path);
                fs::create_dir_all(
                    destination
                        .parent()
                        .expect("a fake nested source has a parent directory"),
                )
                .expect("recreate the replacement nested source directory");
                fs::write(destination, bytes)
                    .expect("write equal bytes into the replacement nested source directory");
            }
        }
        assert!(
                retained.recheck().is_err(),
                "an equal-content replacement of {relative_directory} changes its retained directory identity"
            );
        drop(retained);
        fs::remove_dir_all(&moved)
            .expect("remove the moved nested source directory before test cleanup");

        let symlinked = TestRoot::new(&format!(
            "r3-provisioned-source-nested-directory-symlink-{}",
            relative_directory.replace('/', "-")
        ));
        let fixture = write_r3_provisioned_source_fixture(symlinked.path());
        let mut retained = retain_r3_provisioned_source_fixture(&fixture);
        let directory = fixture.provisioned_root.join(relative_directory);
        let moved = symlinked.path().join(format!(
            "retained-{}-symlink",
            relative_directory.replace('/', "-")
        ));
        fs::rename(&directory, &moved)
            .expect("move the retained nested source directory before symlinking it");
        symlink(&moved, &directory)
            .expect("replace the fixed nested source directory with a symbolic link");
        assert!(
            retained.recheck().is_err(),
            "a symlinked {relative_directory} cannot recheck through the no-follow path"
        );
        drop(retained);
        fs::remove_file(&directory)
            .expect("remove the nested source-directory symlink before test cleanup");
        fs::rename(&moved, &directory)
            .expect("restore the nested source directory before test cleanup");
    }
}

#[cfg(unix)]
#[test]
fn r3_provisioned_source_root_recheck_requires_fd_cloexec_on_every_retained_descriptor() {
    use std::os::unix::io::AsRawFd;

    let seed = TestRoot::new("r3-provisioned-source-root-cloexec-count");
    let fixture = write_r3_provisioned_source_fixture(seed.path());
    let retained = retain_r3_provisioned_source_fixture(&fixture);
    let descriptor_count = 2 + retained.directories.len() + retained.files.len();
    drop(retained);

    for descriptor_index in 0..descriptor_count {
        let root = TestRoot::new(&format!(
            "r3-provisioned-source-root-cloexec-{descriptor_index}"
        ));
        let fixture = write_r3_provisioned_source_fixture(root.path());
        let mut retained = retain_r3_provisioned_source_fixture(&fixture);
        let descriptor = if descriptor_index == 0 {
            retained.repository.directory.as_raw_fd()
        } else if descriptor_index == 1 {
            retained.root.directory.as_raw_fd()
        } else if descriptor_index < 2 + retained.directories.len() {
            retained.directories[descriptor_index - 2]
                .directory
                .directory
                .as_raw_fd()
        } else {
            retained.files[descriptor_index - 2 - retained.directories.len()]
                .file
                .as_raw_fd()
        };
        let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFD) };
        assert!(flags >= 0, "read retained provisioned descriptor flags");
        assert_eq!(
            unsafe { libc::fcntl(descriptor, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
            0,
            "clear FD_CLOEXEC only in this fake test"
        );
        assert!(
            retained.recheck().is_err(),
            "each retained provisioned-root descriptor without FD_CLOEXEC is refused"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_binding_uses_exact_canonical_seven_field_json() {
    let binding = super::NativeSourceProvisioningBindingV1 {
        audited_source_origin_root_relative_path: "audit/".to_owned(),
        provisioned_source_root_relative_path: "candidate/".to_owned(),
        source_entry_count: 12,
        source_total_byte_len: 15_390_653,
        post_provision_content_sha256: FixedSha256::try_new(
            "190754a95f54c3089de2e4ee48fff5d90f1c10f32498b2f7c5e20ac7892c9c6a".to_owned(),
            "test-only R3 native-source provisioning binding SHA-256",
        )
        .expect("the fixed fake binding digest is lowercase hexadecimal"),
        post_provision_root_directory_identity: super::R3DirectoryIdentity {
            device: 17,
            inode: 23,
        },
        state: super::R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE.to_owned(),
    };
    let expected = br#"{"audited_source_origin_root_relative_path":"audit/","provisioned_source_root_relative_path":"candidate/","source_entry_count":12,"source_total_byte_len":15390653,"post_provision_content_sha256":"190754a95f54c3089de2e4ee48fff5d90f1c10f32498b2f7c5e20ac7892c9c6a","post_provision_root_directory_identity":{"st_dev":17,"st_ino":23},"state":"provisioned_complete"}"#;

    let rendered = super::render_r3_native_source_provisioning_binding_bytes(&binding)
        .expect("the exact seven-field private binding renders canonically");
    assert_eq!(rendered, expected);
    assert_eq!(
        super::parse_r3_native_source_provisioning_binding_bytes(&rendered)
            .expect("the exact canonical private binding parses"),
        binding,
        "the strict parser preserves every declared binding field and no hidden field"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_persists_canonical_binding_then_reopens_clean_root() {
    let root = TestRoot::new("r3-native-source-provisioning-persist-and-post-proof");
    let fixture = write_r3_native_source_provisioning_fixture(root.path());
    let record_relative_path = test_r3_native_source_provisioning_binding_record_path();
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root provisions before its private binding is persisted");

    let frozen_binding = provisioned
        .persist_binding_for_test(&record_relative_path)
        .expect("the private canonical binding persists beside the fake candidate root");
    assert_eq!(
        fs::read(fixture.repository_root.join(record_relative_path.as_path()))
            .expect("read the newly persisted private binding"),
        super::render_r3_native_source_provisioning_binding_bytes(&frozen_binding)
            .expect("render the frozen canonical binding for byte comparison"),
        "the reopened record is byte-for-byte the exact canonical binding"
    );
    provisioned
        .post_provision_proof_for_test(frozen_binding, &fixture.repository_root)
        .expect(
            "the private proof rechecks the origin, drops descriptors, and reopens the clean root",
        );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_binding_rejects_noncanonical_or_eighth_field_bytes() {
    let binding = test_r3_native_source_provisioning_binding();
    let canonical = super::render_r3_native_source_provisioning_binding_bytes(&binding)
        .expect("render the exact fake canonical binding");

    let mut leading_space = vec![b' '];
    leading_space.extend_from_slice(&canonical);
    assert!(
        super::parse_r3_native_source_provisioning_binding_bytes(&leading_space).is_err(),
        "strict binding parsing rejects otherwise-valid JSON with noncanonical whitespace"
    );

    let canonical_text =
        std::str::from_utf8(&canonical).expect("the canonical fake binding is UTF-8 JSON");
    let reordered = canonical_text.replacen(
            "\"audited_source_origin_root_relative_path\":\"audit/\",\"provisioned_source_root_relative_path\":\"candidate/\",\"source_entry_count\":12,",
            "\"source_entry_count\":12,\"provisioned_source_root_relative_path\":\"candidate/\",\"audited_source_origin_root_relative_path\":\"audit/\",",
            1,
        );
    assert!(
            super::parse_r3_native_source_provisioning_binding_bytes(reordered.as_bytes())
                .is_err(),
            "strict binding parsing rejects valid JSON whose declared fields are out of canonical order"
        );

    let mut with_eighth_field: Value = serde_json::from_slice(&canonical)
        .expect("the fake canonical binding is JSON before an eighth field is injected");
    with_eighth_field["self_hash"] = json!("not-a-binding-field");
    assert!(
        super::parse_r3_native_source_provisioning_binding_bytes(
            &serde_json::to_vec(&with_eighth_field)
                .expect("serialize the fake unknown-field mutation"),
        )
        .is_err(),
        "the exact seven-field parser rejects a self-hash or any eighth field"
    );

    let mut wrong_state: Value = serde_json::from_slice(&canonical)
        .expect("the fake canonical binding is JSON before its state is changed");
    wrong_state["state"] = json!("provisioning");
    assert!(
        super::parse_r3_native_source_provisioning_binding_bytes(
            &serde_json::to_vec(&wrong_state).expect("serialize the fake state mutation"),
        )
        .is_err(),
        "only the exact provisioned_complete state is accepted"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_refuses_foreign_record_collisions_without_touching_root() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
    };

    enum Collision {
        ForeignRegular,
        Directory,
        Symlink,
        Fifo,
    }

    for (label, collision) in [
        ("foreign-regular", Collision::ForeignRegular),
        ("directory", Collision::Directory),
        ("symlink", Collision::Symlink),
        ("fifo", Collision::Fifo),
    ] {
        let root = TestRoot::new(&format!(
            "r3-native-source-provisioning-binding-collision-{label}"
        ));
        let fixture = write_r3_native_source_provisioning_fixture(root.path());
        let record_relative_path = test_r3_native_source_provisioning_binding_record_path();
        let record_path = fixture.repository_root.join(record_relative_path.as_path());
        let mut provisioned = provision_r3_native_source_fixture(&fixture)
            .expect("the fake clean root provisions before a record collision is tested");
        let foreign_bytes = b"foreign private record bytes\n";
        match collision {
            Collision::ForeignRegular => {
                fs::write(&record_path, foreign_bytes)
                    .expect("write the foreign regular record collision");
            }
            Collision::Directory => {
                fs::create_dir(&record_path).expect("create the foreign directory collision");
            }
            Collision::Symlink => {
                let target = root.path().join("foreign-record-target");
                fs::write(&target, foreign_bytes).expect("write the foreign symlink record target");
                symlink(&target, &record_path)
                    .expect("create the foreign symlink record collision");
            }
            Collision::Fifo => {
                let record = CString::new(record_path.as_os_str().as_bytes())
                    .expect("the fake record path has no interior NUL");
                assert_eq!(unsafe { libc::mkfifo(record.as_ptr(), 0o600) }, 0);
            }
        }

        assert!(
            provisioned
                .persist_binding_for_test(&record_relative_path)
                .is_err(),
            "a preexisting {label} record is refused rather than replaced"
        );
        if matches!(collision, Collision::ForeignRegular) {
            assert_eq!(
                fs::read(&record_path).expect("read foreign regular record after refusal"),
                foreign_bytes,
                "foreign private-record bytes stay untouched"
            );
        }
        provisioned
            .recheck()
            .expect("a record collision never mutates the complete fake candidate root");
    }
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_cleans_only_its_incomplete_record_after_persistence_failure() {
    let root = TestRoot::new("r3-native-source-provisioning-binding-persistence-failure");
    let fixture = write_r3_native_source_provisioning_fixture(root.path());
    let record_relative_path = test_r3_native_source_provisioning_binding_record_path();
    let record_path = fixture.repository_root.join(record_relative_path.as_path());
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root provisions before injected record persistence failure");

    assert!(
        provisioned
            .persist_binding_for_test_with_fault(
                &record_relative_path,
                super::R3ProvisioningBindingPersistenceTestFault::FailAfterRecordAndParentSync,
            )
            .is_err(),
        "the injected persistence failure is reported after the record and parent sync"
    );
    assert!(
        !record_path.exists(),
        "only the owned incomplete private record is removed after persistence failure"
    );
    assert!(
        fixture.provisioned_root.is_dir(),
        "persistence cleanup never removes the completed fake candidate root"
    );
    provisioned
        .recheck()
        .expect("the completed fake candidate root remains descriptor-valid after record cleanup");
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_post_proof_rejects_changed_root_origin_or_binding() {
    let root_changed = TestRoot::new("r3-native-source-provisioning-post-proof-root-change");
    let fixture = write_r3_native_source_provisioning_fixture(root_changed.path());
    let record_relative_path = test_r3_native_source_provisioning_binding_record_path();
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root provisions before its post-proof root mutation");
    let frozen_binding = provisioned
        .persist_binding_for_test(&record_relative_path)
        .expect("persist the fake binding before changing the candidate root");
    fs::write(
        fixture.provisioned_root.join(&fixture.entries[0].0),
        b"changed root bytes\n",
    )
    .expect("change one fake provisioned source after persistence");
    assert!(
        provisioned
            .post_provision_proof_for_test(frozen_binding, &fixture.repository_root)
            .is_err(),
        "post-proof rejects a changed clean root before it can be accepted"
    );

    let origin_changed = TestRoot::new("r3-native-source-provisioning-post-proof-origin-change");
    let fixture = write_r3_native_source_provisioning_fixture(origin_changed.path());
    let record_relative_path = test_r3_native_source_provisioning_binding_record_path();
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root provisions before its source-origin mutation");
    let frozen_binding = provisioned
        .persist_binding_for_test(&record_relative_path)
        .expect("persist the fake binding before changing the audited origin");
    fs::write(fixture.origin_entry_path(0), b"changed origin bytes\n")
        .expect("change one fake audited origin source after persistence");
    assert!(
        provisioned
            .post_provision_proof_for_test(frozen_binding, &fixture.repository_root)
            .is_err(),
        "post-proof rechecks every fixed audited-origin source before descriptor drop"
    );

    let binding_changed = TestRoot::new("r3-native-source-provisioning-post-proof-binding-change");
    let fixture = write_r3_native_source_provisioning_fixture(binding_changed.path());
    let record_relative_path = test_r3_native_source_provisioning_binding_record_path();
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root provisions before its frozen-binding mutation");
    let mut frozen_binding = provisioned
        .persist_binding_for_test(&record_relative_path)
        .expect("persist the fake binding before changing its frozen copy");
    frozen_binding.source_total_byte_len = frozen_binding
        .source_total_byte_len
        .checked_add(1)
        .expect("the fake source total leaves room for a binding mutation");
    assert!(
            provisioned
                .post_provision_proof_for_test(frozen_binding, &fixture.repository_root)
                .is_err(),
            "post-proof rejects a valid-shape changed frozen binding even when the clean root is unchanged"
        );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_entrypoint_refuses_without_g_and_writes_nothing() {
    let repository_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidate_root = repository_root.join(super::R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH);
    let binding_record =
        repository_root.join(super::R3_NATIVE_SOURCE_PROVISIONING_BINDING_RELATIVE_PATH);
    assert!(
        !candidate_root.exists() && !binding_record.exists(),
        "the real one-time preparation inputs must start absent for this no-write refusal test"
    );

    let error =
        super::NativeSourceProvisioningV1::provision_persist_and_post_prove_from_manifest_dir()
            .expect_err("the unavailable bounded Git G proof must refuse before preparation");
    assert!(
        matches!(error, Error::Approval(message)
                if message == super::R3_NATIVE_SOURCE_PROVISIONING_G_INTEGRATION_REFUSAL),
        "the refusal has one exact private approval-error identity"
    );
    assert!(
            !candidate_root.exists() && !binding_record.exists(),
            "the G-proof refusal opens or creates neither the clean candidate root nor its binding record"
        );
}

#[cfg(unix)]
#[test]
#[ignore = "withheld until the bounded Git G-proof runner and separately reviewed one-time preparation exist"]
fn r3_native_source_provisioning_real_once() {
    let error =
        super::NativeSourceProvisioningV1::provision_persist_and_post_prove_from_manifest_dir()
            .expect_err("the unavailable bounded Git G proof must refuse before preparation");
    assert!(
        matches!(error, Error::Approval(message)
                if message == super::R3_NATIVE_SOURCE_PROVISIONING_G_INTEGRATION_REFUSAL),
        "the withheld real harness must remain a no-write G-proof refusal"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_copies_only_the_exact_fake_origin_entries() {
    let root = TestRoot::new("r3-native-source-provisioning-success");
    let fixture = write_r3_native_source_provisioning_fixture(root.path());
    let origin_extra = fixture.origin_root.join("unlisted-audit-note.txt");
    fs::write(&origin_extra, b"the known-dirty origin remains untouched\n")
        .expect("write an unlisted audited-origin file");

    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the exact fake audited origin provisions one clean descriptor-bound tree");

    // Intentionally destructure every private binding field without `..`:
    // this keeps the fake-only test aligned with the exact private durable
    // schema while leaving the capability nonpublic.
    let super::NativeSourceProvisioningBindingV1 {
        audited_source_origin_root_relative_path,
        provisioned_source_root_relative_path,
        source_entry_count,
        source_total_byte_len,
        post_provision_content_sha256,
        post_provision_root_directory_identity,
        state,
    } = &provisioned.binding;
    assert_eq!(
        audited_source_origin_root_relative_path,
        &fixture.audited_origin_literal
    );
    assert_eq!(
        provisioned_source_root_relative_path,
        &fixture.policy.provisioned_root_literal
    );
    assert_eq!(*source_entry_count, fixture.entries.len());
    assert_eq!(*source_total_byte_len, fixture.policy.total_byte_len);
    assert_eq!(
        post_provision_content_sha256,
        &fixture.policy.root_content_sha256
    );
    assert_eq!(
        post_provision_root_directory_identity,
        &provisioned.provisioned_root.root_identity
    );
    assert_eq!(
        state,
        super::R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE,
        "the exact seventh future binding field records provisioned_complete"
    );
    for (relative_path, bytes) in &fixture.entries {
        assert_eq!(
            fs::read(fixture.provisioned_root.join(relative_path))
                .expect("read the exact copied fake source"),
            *bytes,
            "the provisioned root copies each table-bound source byte-for-byte"
        );
    }
    assert_eq!(
        fs::read(&origin_extra).expect("read the unlisted audited-origin file after provisioning"),
        b"the known-dirty origin remains untouched\n",
        "provisioning does not enumerate, copy, clean, or mutate extra origin entries"
    );
    assert!(
        !fixture
            .provisioned_root
            .join("unlisted-audit-note.txt")
            .exists(),
        "an unlisted audited-origin entry is not copied into the closed clean root"
    );
    provisioned
        .recheck()
        .expect("the newly provisioned tree retains and freshly rechecks without admission");
    assert_r3_provisioned_source_descriptors_are_cloexec(&provisioned.provisioned_root);
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_recheck_rejects_output_mutation_and_replacement() {
    let mutation = TestRoot::new("r3-native-source-provisioning-output-mutation");
    let fixture = write_r3_native_source_provisioning_fixture(mutation.path());
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root is provisioned before its retained recheck is attacked");
    let output = fixture.provisioned_root.join(&fixture.entries[0].0);
    let mut changed = fixture.entries[0].1.clone();
    changed[0] ^= 1;
    fs::write(&output, changed).expect("mutate the retained fake provisioned output in place");
    assert!(
        provisioned.recheck().is_err(),
        "the provisioning capability rejects a same-inode provisioned-output mutation"
    );

    let replacement = TestRoot::new("r3-native-source-provisioning-output-replacement");
    let fixture = write_r3_native_source_provisioning_fixture(replacement.path());
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root is provisioned before its fixed-path output is replaced");
    let output = fixture.provisioned_root.join(&fixture.entries[0].0);
    let moved = replacement.path().join("moved-provisioned-output.spice");
    fs::rename(&output, &moved).expect("move the retained fake provisioned output away");
    fs::write(&output, &fixture.entries[0].1)
        .expect("write equal bytes into a replacement fake provisioned output");
    assert!(
        provisioned.recheck().is_err(),
        "the provisioning capability rejects an equal-byte replacement at its fixed output path"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_recheck_rejects_audited_origin_binding_mutation() {
    let root = TestRoot::new("r3-native-source-provisioning-origin-binding-mutation");
    let fixture = write_r3_native_source_provisioning_fixture(root.path());
    let mut provisioned = provision_r3_native_source_fixture(&fixture)
        .expect("the fake clean root is provisioned before its private binding is mutated");
    provisioned.binding.audited_source_origin_root_relative_path =
        "other-audited-origin/".to_owned();

    assert!(
            provisioned.recheck().is_err(),
            "the provisioning capability rejects a changed audited-origin binding even though the clean root is unchanged"
        );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_requires_an_absent_destination_before_origin_use() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
    };

    enum ExistingDestination {
        DirectoryWithChild,
        RegularFile,
        Symlink,
        Fifo,
    }

    for (label, existing) in [
        ("directory", ExistingDestination::DirectoryWithChild),
        ("regular", ExistingDestination::RegularFile),
        ("symlink", ExistingDestination::Symlink),
        ("fifo", ExistingDestination::Fifo),
    ] {
        let root = TestRoot::new(&format!(
            "r3-native-source-provisioning-destination-{label}"
        ));
        let fixture = write_r3_native_source_provisioning_fixture(root.path());
        let origin_first = fixture.origin_entry_path(0);
        let origin_before =
            fs::read(&origin_first).expect("read the fixed fake origin before refusal");
        match existing {
            ExistingDestination::DirectoryWithChild => {
                fs::create_dir(&fixture.provisioned_root)
                    .expect("create a preexisting fake clean root");
                fs::write(fixture.provisioned_root.join("foreign"), b"foreign\n")
                    .expect("write a preexisting clean-root child");
            }
            ExistingDestination::RegularFile => {
                fs::write(&fixture.provisioned_root, b"not a directory\n")
                    .expect("write a wrong-type destination");
            }
            ExistingDestination::Symlink => {
                let target = root.path().join("foreign-destination");
                fs::create_dir(&target).expect("create a fake symlink target");
                symlink(&target, &fixture.provisioned_root)
                    .expect("replace the required absent destination with a symlink");
            }
            ExistingDestination::Fifo => {
                let destination = CString::new(fixture.provisioned_root.as_os_str().as_bytes())
                    .expect("the fake destination path has no NUL");
                assert_eq!(unsafe { libc::mkfifo(destination.as_ptr(), 0o600) }, 0);
            }
        }

        assert!(
            provision_r3_native_source_fixture(&fixture).is_err(),
            "a present {label} destination is refused rather than merged, reused, or changed"
        );
        assert_eq!(
            fs::read(&origin_first).expect("read the fake origin after destination refusal"),
            origin_before,
            "the destination precheck precedes any source mutation"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_rejects_symlinked_hardlinked_and_fifo_origin_sources() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
        time::{Duration, Instant},
    };

    let symlinked = TestRoot::new("r3-native-source-provisioning-origin-symlink");
    let fixture = write_r3_native_source_provisioning_fixture(symlinked.path());
    let origin = fixture.origin_entry_path(0);
    let outside = symlinked.path().join("outside-origin.spice");
    fs::write(&outside, &fixture.entries[0].1).expect("write fake outside origin bytes");
    fs::remove_file(&origin).expect("remove the expected fake origin source before symlinking it");
    symlink(&outside, &origin).expect("replace the expected origin source with a symlink");
    assert!(
        provision_r3_native_source_fixture(&fixture).is_err(),
        "a symlinked exact origin entry is refused before a clean root is created"
    );
    assert!(
        !fixture.provisioned_root.exists(),
        "a rejected origin source leaves the fixed clean root absent"
    );

    let hardlinked = TestRoot::new("r3-native-source-provisioning-origin-hardlink");
    let fixture = write_r3_native_source_provisioning_fixture(hardlinked.path());
    let origin = fixture.origin_entry_path(0);
    let outside = hardlinked.path().join("outside-origin-hardlink.spice");
    fs::write(&outside, &fixture.entries[0].1).expect("write fake hard-link origin bytes");
    fs::remove_file(&origin).expect("remove the expected fake origin before hard-linking it");
    fs::hard_link(&outside, &origin).expect("replace the expected origin source with a hard link");
    assert!(
        provision_r3_native_source_fixture(&fixture).is_err(),
        "a hard-linked exact origin entry is refused before a clean root is created"
    );

    let fifo = TestRoot::new("r3-native-source-provisioning-origin-fifo");
    let fixture = write_r3_native_source_provisioning_fixture(fifo.path());
    let origin = fixture.origin_entry_path(0);
    fs::remove_file(&origin).expect("remove the expected fake origin before making a FIFO");
    let origin =
        CString::new(origin.as_os_str().as_bytes()).expect("the fake FIFO origin path has no NUL");
    assert_eq!(unsafe { libc::mkfifo(origin.as_ptr(), 0o600) }, 0);
    let started = Instant::now();
    assert!(
        provision_r3_native_source_fixture(&fixture).is_err(),
        "a FIFO exact origin entry is refused"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the origin no-follow nonblocking validation must reject a FIFO promptly"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_cleans_an_owned_mid_copy_failure() {
    let root = TestRoot::new("r3-native-source-provisioning-mid-copy-cleanup");
    let fixture = write_r3_native_source_provisioning_fixture(root.path());

    assert!(
        provision_r3_native_source_fixture_with_fault(
            &fixture,
            super::R3ProvisioningTestFault::FailAfterCopiedEntry(1),
        )
        .is_err(),
        "the injected post-copy failure is returned after cleanup"
    );
    assert!(
        !fixture.provisioned_root.exists(),
        "a failed partially copied root is descriptor-removed and proven absent"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_provisioning_refuses_cleanup_after_owned_root_replacement() {
    let root = TestRoot::new("r3-native-source-provisioning-cleanup-replacement");
    let fixture = write_r3_native_source_provisioning_fixture(root.path());

    assert!(
        provision_r3_native_source_fixture_with_fault(
            &fixture,
            super::R3ProvisioningTestFault::ReplaceRootAfterCopiedEntry(1),
        )
        .is_err(),
        "a root replacement makes owned-root cleanup fail closed"
    );
    assert_eq!(
        fs::read(fixture.provisioned_root.join("foreign-replacement"))
            .expect("read the attacker replacement left untouched by refused cleanup"),
        b"foreign replacement\n",
        "cleanup does not remove a replacement root after its held identity no longer matches"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_policy_has_the_exact_seven_private_fields() {
    let policy = super::NativeSourceSnapshotPolicyV1::fixed()
        .expect("the reviewed production snapshot policy is internally consistent");
    // Intentionally destructure every field without `..`: R3 §2.6 prose
    // says six, but its ordered policy list has these seven fields.
    let super::NativeSourceSnapshotPolicyV1 {
        provisioned_source_root_relative_path,
        source_root_content_sha256,
        source_snapshot_root_relative_path,
        source_entry_count,
        snapshot_total_byte_len,
        required_state_at_admission,
        required_cleanup_outcome,
    } = policy;
    assert_eq!(
        provisioned_source_root_relative_path,
        ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate-r3/"
    );
    assert_eq!(
        source_root_content_sha256.as_str(),
        "190754a95f54c3089de2e4ee48fff5d90f1c10f32498b2f7c5e20ac7892c9c6a"
    );
    assert_eq!(
        source_snapshot_root_relative_path,
        "scratch/cell-current/readiness-2-source-snapshot/"
    );
    assert_eq!(source_entry_count, 12);
    assert_eq!(snapshot_total_byte_len, 15_390_653);
    assert_eq!(required_state_at_admission, "complete");
    assert_eq!(required_cleanup_outcome, "removed_and_rechecked_absent");
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_copies_the_closed_fake_tree_and_rechecks() {
    let root = TestRoot::new("r3-native-source-snapshot-success");
    let fixture = write_r3_native_source_snapshot_fixture(root.path());
    let mut snapshot = create_r3_native_source_snapshot_fixture(&fixture)
        .expect("the exact fake provisioned tree creates one descriptor-held snapshot");

    // Intentionally destructure every field without `..`: this locks the
    // exact private nine-field R3 §2.6 binding order without a wire form.
    let super::NativeSourceSnapshotBindingV1 {
        provisioned_source_root_relative_path,
        post_provision_root_directory_identity,
        source_root_content_sha256,
        source_snapshot_root_relative_path,
        snapshot_directory_identity,
        source_entry_count,
        snapshot_total_byte_len,
        snapshot_content_sha256,
        state,
    } = &snapshot.binding;
    assert_eq!(
        provisioned_source_root_relative_path,
        &fixture.provisioned_policy.provisioned_root_literal
    );
    assert_eq!(
        post_provision_root_directory_identity,
        &snapshot.provisioned_root.root_identity
    );
    assert_eq!(
        source_root_content_sha256,
        &fixture.provisioned_policy.root_content_sha256
    );
    assert_eq!(
        source_snapshot_root_relative_path,
        &fixture.snapshot_policy.source_snapshot_root_relative_path
    );
    assert_eq!(
        snapshot_directory_identity,
        &snapshot.snapshot_root.root_identity
    );
    assert_eq!(*source_entry_count, fixture.entries.len());
    assert_eq!(
        *snapshot_total_byte_len,
        fixture.provisioned_policy.total_byte_len
    );
    assert_eq!(
        snapshot_content_sha256,
        &fixture.provisioned_policy.root_content_sha256
    );
    assert_eq!(state, super::R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE);
    assert_eq!(
        snapshot.provisioned_root.root_identity.device, snapshot.snapshot_parent_identity.device,
        "the source root and descriptor-held scratch/cell-current parent share one device"
    );
    for (relative_path, bytes) in &fixture.entries {
        assert_eq!(
            fs::read(fixture.snapshot_root_path.join(relative_path))
                .expect("read the rehashed fake snapshot entry"),
            *bytes,
            "the snapshot preserves every fixed-table byte in table order"
        );
    }
    snapshot
        .recheck()
        .expect("the newly created fake snapshot retains and freshly rechecks");
    assert_r3_native_source_snapshot_descriptors_are_cloexec(&snapshot);
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_refuses_every_preexisting_destination_without_source_use() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink, fs::FileTypeExt},
    };

    enum ExistingSnapshot {
        Directory,
        RegularFile,
        Symlink,
        DanglingSymlink,
        Fifo,
    }

    const PREEXISTING_SNAPSHOT_DESTINATION_ERROR: &str =
        "descriptor-opened R3 source snapshot root must be absent before R3 source provisioning";

    for (label, existing) in [
        ("directory", ExistingSnapshot::Directory),
        ("regular-file", ExistingSnapshot::RegularFile),
        ("symlink", ExistingSnapshot::Symlink),
        ("dangling-symlink", ExistingSnapshot::DanglingSymlink),
        ("fifo", ExistingSnapshot::Fifo),
    ] {
        let root = TestRoot::new(&format!("r3-native-source-snapshot-preexisting-{label}"));
        let fixture = write_r3_native_source_snapshot_fixture(root.path());
        let source = retain_r3_native_source_snapshot_fixture_source(&fixture)
            .expect("retain a valid fake provisioned source before mutating it");
        let source_path = fixture.provisioned_entry_path(0);
        let mut source_mutation = fixture.entries[0].1.clone();
        source_mutation[0] ^= 1;
        fs::write(&source_path, &source_mutation)
            .expect("mutate the retained fake provisioned source before destination refusal");
        match existing {
            ExistingSnapshot::Directory => {
                fs::create_dir(&fixture.snapshot_root_path)
                    .expect("create a foreign snapshot directory");
                fs::write(fixture.snapshot_root_path.join("foreign"), b"foreign\n")
                    .expect("write a foreign snapshot child");
            }
            ExistingSnapshot::RegularFile => {
                fs::write(&fixture.snapshot_root_path, b"foreign snapshot\n")
                    .expect("create a foreign snapshot file");
            }
            ExistingSnapshot::Symlink => {
                let target = root.path().join("foreign-snapshot-target");
                fs::create_dir(&target).expect("create a foreign snapshot symlink target");
                symlink(&target, &fixture.snapshot_root_path)
                    .expect("create a foreign snapshot symlink");
            }
            ExistingSnapshot::DanglingSymlink => {
                symlink("missing-snapshot-target", &fixture.snapshot_root_path)
                    .expect("create a dangling foreign snapshot symlink");
            }
            ExistingSnapshot::Fifo => {
                let path = CString::new(fixture.snapshot_root_path.as_os_str().as_bytes())
                    .expect("the fake snapshot path has no interior NUL");
                assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
            }
        }

        let error = match super::NativeSourceSnapshotV1::create_for_test(
                source,
                fixture.snapshot_policy.clone(),
            ) {
                Ok(_) => panic!(
                    "the preexisting snapshot destination must refuse before the mutated source rechecks"
                ),
                Err(error) => error,
            };
        assert!(
                matches!(error, Error::Approval(message)
                    if message == PREEXISTING_SNAPSHOT_DESTINATION_ERROR),
                "a preexisting {label} reports the exact destination precondition rather than the retained source mutation"
            );
        assert_eq!(
            fs::read(&source_path).expect(
                "read the intentionally mutated fake provisioned input after snapshot refusal"
            ),
            source_mutation,
            "destination refusal neither rechecks nor changes the already-mutated retained source"
        );
        let metadata = fs::symlink_metadata(&fixture.snapshot_root_path)
            .expect("the preexisting snapshot object remains untouched");
        match existing {
            ExistingSnapshot::Directory => assert!(metadata.is_dir()),
            ExistingSnapshot::RegularFile => assert!(metadata.is_file()),
            ExistingSnapshot::Symlink | ExistingSnapshot::DanglingSymlink => {
                assert!(metadata.file_type().is_symlink())
            }
            ExistingSnapshot::Fifo => assert!(metadata.file_type().is_fifo()),
        }
    }
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_rejects_changed_or_replaced_provisioned_source() {
    let mutation = TestRoot::new("r3-native-source-snapshot-source-mutation");
    let fixture = write_r3_native_source_snapshot_fixture(mutation.path());
    let source = retain_r3_native_source_snapshot_fixture_source(&fixture)
        .expect("retain the fake provisioned tree before mutating it");
    let source_path = fixture.provisioned_entry_path(0);
    let mut changed = fixture.entries[0].1.clone();
    changed[0] ^= 1;
    fs::write(&source_path, changed).expect("mutate the retained fake provisioned source");
    assert!(
        super::NativeSourceSnapshotV1::create_for_test(source, fixture.snapshot_policy.clone())
            .is_err(),
        "a same-inode provisioned-source mutation prevents snapshot creation"
    );
    assert!(
        !fixture.snapshot_root_path.exists(),
        "a changed source leaves the snapshot root absent"
    );

    let replacement = TestRoot::new("r3-native-source-snapshot-source-replacement");
    let fixture = write_r3_native_source_snapshot_fixture(replacement.path());
    let source = retain_r3_native_source_snapshot_fixture_source(&fixture)
        .expect("retain the fake provisioned tree before replacing one exact source");
    let source_path = fixture.provisioned_entry_path(0);
    let moved = replacement.path().join("moved-provisioned-source.spice");
    fs::rename(&source_path, &moved).expect("move the retained fake provisioned source");
    fs::write(&source_path, &fixture.entries[0].1)
        .expect("write equal bytes into a replacement provisioned source");
    assert!(
        super::NativeSourceSnapshotV1::create_for_test(source, fixture.snapshot_policy.clone())
            .is_err(),
        "an equal-byte provisioned-source replacement prevents snapshot creation"
    );
    assert!(
        !fixture.snapshot_root_path.exists(),
        "a replaced source leaves the snapshot root absent"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_recheck_rejects_output_mutation_extra_and_replacement() {
    let mutation = TestRoot::new("r3-native-source-snapshot-output-mutation");
    let fixture = write_r3_native_source_snapshot_fixture(mutation.path());
    let mut snapshot = create_r3_native_source_snapshot_fixture(&fixture)
        .expect("create the fake snapshot before mutating an output");
    let output = fixture.snapshot_root_path.join(&fixture.entries[0].0);
    let mut changed = fixture.entries[0].1.clone();
    changed[0] ^= 1;
    fs::write(&output, changed).expect("mutate the retained fake snapshot output");
    assert!(
        snapshot.recheck().is_err(),
        "snapshot recheck rejects a same-inode output mutation"
    );

    let extra = TestRoot::new("r3-native-source-snapshot-output-extra");
    let fixture = write_r3_native_source_snapshot_fixture(extra.path());
    let mut snapshot = create_r3_native_source_snapshot_fixture(&fixture)
        .expect("create the fake snapshot before adding an extra output");
    fs::write(fixture.snapshot_root_path.join("extra"), b"unexpected\n")
        .expect("add an unexpected snapshot entry");
    assert!(
        snapshot.recheck().is_err(),
        "snapshot recheck rejects an extra output rather than cleaning it"
    );

    let replacement = TestRoot::new("r3-native-source-snapshot-output-replacement");
    let fixture = write_r3_native_source_snapshot_fixture(replacement.path());
    let mut snapshot = create_r3_native_source_snapshot_fixture(&fixture)
        .expect("create the fake snapshot before replacing its root");
    let moved = replacement.path().join("moved-source-snapshot");
    fs::rename(&fixture.snapshot_root_path, &moved)
        .expect("move the retained fake snapshot root away");
    fs::create_dir(&fixture.snapshot_root_path)
        .expect("create a foreign replacement snapshot root");
    fs::write(
        fixture.snapshot_root_path.join("foreign-replacement"),
        b"foreign replacement\n",
    )
    .expect("populate the foreign snapshot replacement");
    assert!(
        snapshot.recheck().is_err(),
        "snapshot recheck rejects a root replacement even before cleanup"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_owned_cleanup_returns_the_exact_terminal_state() {
    let root = TestRoot::new("r3-native-source-snapshot-cleanup-success");
    let fixture = write_r3_native_source_snapshot_fixture(root.path());
    let snapshot = create_r3_native_source_snapshot_fixture(&fixture)
        .expect("create the fake snapshot before owned cleanup");
    let binding = snapshot
        .cleanup()
        .expect("the descriptor-owned complete snapshot cleans and reopens absent");
    assert!(
        !fixture.snapshot_root_path.exists(),
        "successful snapshot cleanup syncs the parent and proves the root absent"
    );
    let super::NativeSourceSnapshotBindingV1 {
        provisioned_source_root_relative_path,
        post_provision_root_directory_identity: _,
        source_root_content_sha256,
        source_snapshot_root_relative_path,
        snapshot_directory_identity: _,
        source_entry_count,
        snapshot_total_byte_len,
        snapshot_content_sha256,
        state,
    } = binding;
    assert_eq!(
        provisioned_source_root_relative_path,
        fixture.provisioned_policy.provisioned_root_literal
    );
    assert_eq!(
        source_root_content_sha256,
        fixture.provisioned_policy.root_content_sha256
    );
    assert_eq!(
        source_snapshot_root_relative_path,
        fixture.snapshot_policy.source_snapshot_root_relative_path
    );
    assert_eq!(source_entry_count, fixture.entries.len());
    assert_eq!(
        snapshot_total_byte_len,
        fixture.provisioned_policy.total_byte_len
    );
    assert_eq!(
        snapshot_content_sha256,
        fixture.provisioned_policy.root_content_sha256
    );
    assert_eq!(
        state,
        super::R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME,
        "only a parent-synced fresh-absence result reaches the terminal cleanup state"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_terminal_cleanup_refuses_a_foreign_replacement() {
    let root = TestRoot::new("r3-native-source-snapshot-terminal-cleanup-replacement");
    let fixture = write_r3_native_source_snapshot_fixture(root.path());
    let snapshot = create_r3_native_source_snapshot_fixture(&fixture)
        .expect("create the fake snapshot before replacing it for terminal cleanup");
    let moved = root.path().join("moved-source-snapshot");
    fs::rename(&fixture.snapshot_root_path, &moved)
        .expect("move the retained fake snapshot root away");
    fs::create_dir(&fixture.snapshot_root_path)
        .expect("create a foreign replacement snapshot root");
    fs::write(
        fixture.snapshot_root_path.join("foreign-replacement"),
        b"foreign replacement\n",
    )
    .expect("populate the foreign replacement snapshot root");

    assert!(
        snapshot.cleanup().is_err(),
        "terminal cleanup refuses a changed snapshot before it can remove a foreign root"
    );
    assert_eq!(
        fs::read(fixture.snapshot_root_path.join("foreign-replacement"))
            .expect("read the foreign replacement left untouched by refused terminal cleanup"),
        b"foreign replacement\n",
        "terminal snapshot cleanup never removes a foreign replacement"
    );
}

#[cfg(unix)]
#[test]
fn r3_native_source_snapshot_cleans_only_owned_partial_trees_and_refuses_replacements() {
    let failed_copy = TestRoot::new("r3-native-source-snapshot-mid-copy-cleanup");
    let fixture = write_r3_native_source_snapshot_fixture(failed_copy.path());
    assert!(
        create_r3_native_source_snapshot_fixture_with_fault(
            &fixture,
            super::R3NativeSourceSnapshotTestFault::FailAfterCopiedEntry(1),
        )
        .is_err(),
        "an injected post-copy failure returns only after owned partial-tree cleanup"
    );
    assert!(
        !fixture.snapshot_root_path.exists(),
        "the owned partial snapshot is descriptor-removed and proven absent"
    );

    let replacement = TestRoot::new("r3-native-source-snapshot-cleanup-replacement");
    let fixture = write_r3_native_source_snapshot_fixture(replacement.path());
    assert!(
        create_r3_native_source_snapshot_fixture_with_fault(
            &fixture,
            super::R3NativeSourceSnapshotTestFault::ReplaceSnapshotAfterCopiedEntry(1),
        )
        .is_err(),
        "a replaced partial snapshot refuses cleanup rather than deleting the foreign root"
    );
    assert_eq!(
        fs::read(fixture.snapshot_root_path.join("foreign-replacement"))
            .expect("read the foreign snapshot replacement left untouched"),
        b"foreign replacement\n",
        "snapshot cleanup never removes a replacement after its owned descriptor identity changed"
    );
}

#[test]
fn r3_repository_anchor_accepts_the_exact_normal_release_layout() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = TestRoot::new("r3-repository-anchor-normal");
    write_r3_governance_fixture(root.path());

    super::resolve_r3_repository_anchor_for_test(&r3_release_executable(root.path()))
        .expect("the exact normal-checkout release layout is descriptor-anchored");

    let mut retained = super::retain_r3_fixed_admission_inputs_for_test(root.path())
        .expect("the release-derived repository anchor feeds the six fixed sources");
    retained
        .recheck()
        .expect("the joined retained bundle remains fake-only and no-label");
}

#[test]
fn r3_repository_anchor_rejects_malformed_commondir_in_a_normal_checkout() {
    let root = TestRoot::new("r3-repository-anchor-normal-commondir");
    write_r3_release_anchor_fixture(root.path());
    fs::write(root.path().join(".git/commondir"), b"one\ntwo\n")
        .expect("write malformed normal-checkout commondir");

    assert!(
        super::resolve_r3_repository_anchor_for_test(&r3_release_executable(root.path())).is_err(),
        "a present normal-checkout commondir must be parsed under the same closed pointer rules"
    );
}

#[test]
fn r3_repository_anchor_accepts_absolute_gitdir_and_relative_commondir() {
    let root = TestRoot::new("r3-repository-anchor-linked-absolute");
    write_r3_release_anchor_fixture(root.path());
    let worktree_git = root.path().join("shared-git/worktrees/linked-absolute");
    let common_git = root.path().join("shared-git");
    fs::create_dir_all(&worktree_git).expect("create fake linked-worktree gitdir");
    fs::create_dir_all(&common_git).expect("create fake common gitdir");
    fs::remove_dir_all(root.path().join(".git")).expect("replace normal .git directory");
    fs::write(
        root.path().join(".git"),
        format!("gitdir: {}\n", worktree_git.display()),
    )
    .expect("write absolute linked-worktree pointer");
    fs::write(worktree_git.join("commondir"), b"../..\n")
        .expect("write normal relative common-dir pointer");

    super::resolve_r3_repository_anchor_for_test(&r3_release_executable(root.path()))
        .expect("an absolute gitdir and Git's normal ../.. commondir are accepted");
}

#[test]
fn r3_repository_anchor_accepts_relative_gitdir_from_the_repository_root() {
    let root = TestRoot::new("r3-repository-anchor-linked-relative");
    write_r3_release_anchor_fixture(root.path());
    let worktree_git = root.path().join("linked-git/worktrees/linked-relative");
    fs::create_dir_all(&worktree_git).expect("create fake relative linked-worktree gitdir");
    fs::remove_dir_all(root.path().join(".git")).expect("replace normal .git directory");
    fs::write(
        root.path().join(".git"),
        b"gitdir: linked-git/worktrees/linked-relative\n",
    )
    .expect("write relative linked-worktree pointer");
    fs::write(worktree_git.join("commondir"), b"../..\n")
        .expect("write normal relative common-dir pointer");

    super::resolve_r3_repository_anchor_for_test(&r3_release_executable(root.path()))
        .expect("a relative gitdir is resolved only from the repository root descriptor");
}

#[test]
fn r3_repository_anchor_rejects_wrong_executable_paths_and_bad_git_pointers() {
    let wrong_path = TestRoot::new("r3-repository-anchor-wrong-path");
    write_r3_release_anchor_fixture(wrong_path.path());
    let debug = wrong_path.path().join("target/debug/cell_current");
    fs::create_dir_all(debug.parent().unwrap()).expect("create fake debug directory");
    fs::write(&debug, b"synthetic debug binary").expect("write fake debug binary");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mut permissions = fs::metadata(&debug).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&debug, permissions).unwrap();
    }
    assert!(
        super::resolve_r3_repository_anchor_for_test(&debug).is_err(),
        "a debug executable path cannot select the repository anchor"
    );

    let malformed = TestRoot::new("r3-repository-anchor-malformed-gitdir");
    write_r3_release_anchor_fixture(malformed.path());
    fs::remove_dir_all(malformed.path().join(".git")).unwrap();
    fs::write(malformed.path().join(".git"), b"gitdir: one\ngitdir: two\n").unwrap();
    assert!(
        super::resolve_r3_repository_anchor_for_test(&r3_release_executable(malformed.path()))
            .is_err(),
        "a .git file with more than one gitdir line is malformed"
    );

    let outside_checkout = TestRoot::new("r3-repository-anchor-outside-checkout");
    let repository = outside_checkout.path().join("repository");
    let outside_gitdir = outside_checkout.path().join("outside");
    fs::create_dir_all(&repository).unwrap();
    fs::create_dir_all(&outside_gitdir).unwrap();
    write_r3_release_anchor_fixture(&repository);
    fs::remove_dir_all(repository.join(".git")).unwrap();
    fs::write(repository.join(".git"), b"gitdir: ../outside\n").unwrap();
    super::resolve_r3_repository_anchor_for_test(&r3_release_executable(&repository))
        .expect("a safe relative gitdir may leave the linked checkout");

    let escaped = TestRoot::new("r3-repository-anchor-above-root-gitdir");
    write_r3_release_anchor_fixture(escaped.path());
    fs::remove_dir_all(escaped.path().join(".git")).unwrap();
    let above_root = format!(
        "gitdir: {}outside\n",
        "../".repeat(escaped.path().components().count() + 1)
    );
    fs::write(escaped.path().join(".git"), above_root).unwrap();
    assert!(
        super::resolve_r3_repository_anchor_for_test(&r3_release_executable(escaped.path()))
            .is_err(),
        "a relative gitdir cannot traverse above the filesystem root"
    );
}

#[cfg(unix)]
#[test]
fn r3_repository_anchor_rejects_symlinked_release_ancestors_and_git_entries() {
    use std::os::unix::fs::symlink;

    let target_symlink = TestRoot::new("r3-repository-anchor-target-symlink");
    write_r3_release_anchor_fixture(target_symlink.path());
    let target = target_symlink.path().join("target");
    let moved_target = target_symlink.path().join("moved-target");
    fs::rename(&target, &moved_target).unwrap();
    symlink(&moved_target, &target).unwrap();
    assert!(
        super::resolve_r3_repository_anchor_for_test(&r3_release_executable(target_symlink.path()))
            .is_err(),
        "a symlinked target ancestor cannot anchor the release executable"
    );

    let git_symlink = TestRoot::new("r3-repository-anchor-git-symlink");
    write_r3_release_anchor_fixture(git_symlink.path());
    let git = git_symlink.path().join(".git");
    let moved_git = git_symlink.path().join("moved-git");
    fs::rename(&git, &moved_git).unwrap();
    symlink(&moved_git, &git).unwrap();
    assert!(
        super::resolve_r3_repository_anchor_for_test(&r3_release_executable(git_symlink.path()))
            .is_err(),
        "a symlinked .git entry cannot select a Git layout"
    );
}

#[cfg(unix)]
#[test]
fn r3_repository_anchor_rejects_fifo_git_entry_without_blocking() {
    use std::{
        ffi::CString,
        os::unix::ffi::OsStrExt,
        time::{Duration, Instant},
    };

    let root = TestRoot::new("r3-repository-anchor-git-fifo");
    write_r3_release_anchor_fixture(root.path());
    let git = root.path().join(".git");
    fs::remove_dir_all(&git).expect("replace normal .git directory with a FIFO");
    let fifo = CString::new(git.as_os_str().as_bytes()).expect("FIFO path has no NUL");
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);

    let started = Instant::now();
    assert!(
        super::resolve_r3_repository_anchor_for_test(&r3_release_executable(root.path())).is_err(),
        "a FIFO cannot be the repository .git entry"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the no-follow nonblocking descriptor open must reject a .git FIFO promptly"
    );
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_accepts_clean_normal_and_linked_layouts_and_empty_replace() {
    for (label, linked) in [("normal", false), ("linked", true)] {
        let root = TestRoot::new(&format!("r3-git-history-clean-{label}"));
        let fixture = write_r3_git_history_fixture(root.path(), linked);
        let before = fixture.preserved_state();

        super::validate_r3_git_history_metadata(&fixture.anchor)
            .expect("clean R3 Git history metadata is accepted without a Git process");
        assert_eq!(fixture.preserved_state(), before);

        fs::create_dir_all(fixture.common_git.join("refs/replace"))
            .expect("create an empty common refs/replace directory");
        let before = fixture.preserved_state();
        super::validate_r3_git_history_metadata(&fixture.anchor)
            .expect("an empty common refs/replace directory is allowed");
        assert_eq!(fixture.preserved_state(), before);
    }
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_freshly_rechecks_every_optional_path_state() {
    enum LateMutation {
        CreateMissingRefs,
        CreateMissingReplace,
        CreateMissingPackedRefs,
        CreateMissingInfo,
        CreateMissingCommonGrafts,
        CreateMissingCommonShallow,
        CreateMissingWorktreeGrafts,
        CreateMissingWorktreeShallow,
        AddEntryToEmptyReplace,
        ReplaceEmptyReplace,
    }

    for (label, mutation) in [
        ("missing-refs", LateMutation::CreateMissingRefs),
        ("missing-replace", LateMutation::CreateMissingReplace),
        ("missing-packed-refs", LateMutation::CreateMissingPackedRefs),
        ("missing-info", LateMutation::CreateMissingInfo),
        (
            "missing-common-grafts",
            LateMutation::CreateMissingCommonGrafts,
        ),
        (
            "missing-common-shallow",
            LateMutation::CreateMissingCommonShallow,
        ),
        (
            "missing-worktree-grafts",
            LateMutation::CreateMissingWorktreeGrafts,
        ),
        (
            "missing-worktree-shallow",
            LateMutation::CreateMissingWorktreeShallow,
        ),
        ("empty-replace-entry", LateMutation::AddEntryToEmptyReplace),
        (
            "empty-replace-replacement",
            LateMutation::ReplaceEmptyReplace,
        ),
    ] {
        let linked = matches!(
            mutation,
            LateMutation::CreateMissingWorktreeGrafts | LateMutation::CreateMissingWorktreeShallow
        );
        let root = TestRoot::new(&format!("r3-git-history-fresh-state-{label}"));
        let fixture = write_r3_git_history_fixture(root.path(), linked);
        let refs = fixture.common_git.join("refs");
        let replace = refs.join("replace");
        match mutation {
            LateMutation::CreateMissingRefs => {
                fs::remove_dir_all(&refs)
                    .expect("make the common refs directory absent before the initial scan");
            }
            LateMutation::AddEntryToEmptyReplace | LateMutation::ReplaceEmptyReplace => {
                fs::create_dir_all(&replace)
                    .expect("make the common refs/replace directory initially empty");
            }
            _ => {}
        }
        let release_before = fs::read(&fixture.release_executable)
            .expect("read the unchanged fake release executable before the fresh recheck");
        let marker_before = fs::read(&fixture.worktree_marker)
            .expect("read the unchanged fake worktree marker before the fresh recheck");
        let index_before = fs::read(&fixture.index)
            .expect("read the unchanged fake Git index before the fresh recheck");
        let observed = super::r3_capture_git_history_metadata_state(&fixture.anchor)
            .expect("the initial fake metadata state is admissible");

        let changed_path = match mutation {
            LateMutation::CreateMissingRefs => {
                fs::create_dir(&refs).expect("create refs only after the initial scan");
                refs.clone()
            }
            LateMutation::CreateMissingReplace => {
                fs::create_dir(&replace).expect("create refs/replace only after the initial scan");
                replace.clone()
            }
            LateMutation::CreateMissingPackedRefs => {
                let path = fixture.common_git.join("packed-refs");
                fs::write(
                    &path,
                    b"0123456789012345678901234567890123456789 refs/heads/main\n",
                )
                .expect("create packed-refs only after the initial scan");
                path
            }
            LateMutation::CreateMissingInfo => {
                let path = fixture.common_git.join("info");
                fs::create_dir(&path).expect("create info only after the initial scan");
                path
            }
            LateMutation::CreateMissingCommonGrafts => {
                let path = fixture.common_git.join("info/grafts");
                fs::create_dir_all(path.parent().expect("grafts has an info parent"))
                    .expect("create the common info parent after the initial scan");
                fs::write(&path, b"late common graft\n")
                    .expect("create common grafts only after the initial scan");
                path
            }
            LateMutation::CreateMissingCommonShallow => {
                let path = fixture.common_git.join("shallow");
                fs::write(&path, b"late common shallow boundary\n")
                    .expect("create common shallow only after the initial scan");
                path
            }
            LateMutation::CreateMissingWorktreeGrafts => {
                let path = fixture.worktree_git.join("info/grafts");
                fs::create_dir_all(path.parent().expect("grafts has an info parent"))
                    .expect("create the worktree info parent after the initial scan");
                fs::write(&path, b"late worktree graft\n")
                    .expect("create worktree grafts only after the initial scan");
                path
            }
            LateMutation::CreateMissingWorktreeShallow => {
                let path = fixture.worktree_git.join("shallow");
                fs::write(&path, b"late worktree shallow boundary\n")
                    .expect("create worktree shallow only after the initial scan");
                path
            }
            LateMutation::AddEntryToEmptyReplace => {
                let path = replace.join("late-replacement");
                fs::write(&path, b"late replacement\n")
                    .expect("add a replacement entry only after the initial scan");
                path
            }
            LateMutation::ReplaceEmptyReplace => {
                let moved = fixture.common_git.join("moved-empty-replace");
                fs::rename(&replace, &moved)
                    .expect("move the initially empty refs/replace directory aside");
                fs::create_dir(&replace).expect("replace refs/replace only after the initial scan");
                replace.clone()
            }
        };
        let changed_before = test_r3_git_history_object_state(&changed_path);
        let refusal = super::r3_recheck_git_history_metadata_state(&fixture.anchor, &observed)
            .map_err(super::R3GitHistoryMetadataRefusal::from_error)
            .expect_err("a fresh scan must refuse every changed optional metadata state");
        assert_eq!(
            refusal.code,
            R3ReadinessFailureCode::GitHistoryRewriteMetadata,
            "{label} maps through the one private reviewed refusal code"
        );
        assert_eq!(
            test_r3_git_history_object_state(&changed_path),
            changed_before,
            "the fresh recheck never changes the hostile {label} object"
        );
        assert_eq!(
            fs::read(&fixture.release_executable).expect("read unchanged release executable"),
            release_before,
            "the fresh recheck never changes the release executable"
        );
        assert_eq!(
            fs::read(&fixture.worktree_marker).expect("read unchanged worktree marker"),
            marker_before,
            "the fresh recheck never changes worktree bytes"
        );
        assert_eq!(
            fs::read(&fixture.index).expect("read unchanged Git index"),
            index_before,
            "the fresh recheck never changes Git index bytes"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_refuses_every_replace_entry_without_mutating_the_fixture() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
    };

    enum ReplaceEntry {
        Regular,
        Directory,
        Symlink,
        Fifo,
    }

    for (label, entry) in [
        ("regular", ReplaceEntry::Regular),
        ("directory", ReplaceEntry::Directory),
        ("symlink", ReplaceEntry::Symlink),
        ("fifo", ReplaceEntry::Fifo),
    ] {
        let root = TestRoot::new(&format!("r3-git-history-replace-{label}"));
        let fixture = write_r3_git_history_fixture(root.path(), false);
        let replace = fixture.common_git.join("refs/replace");
        fs::create_dir_all(&replace).expect("create the fake refs/replace directory");
        let entry_path = replace.join("foreign");
        match entry {
            ReplaceEntry::Regular => {
                fs::write(&entry_path, b"replacement entry\n").expect("write a replacement entry");
            }
            ReplaceEntry::Directory => {
                fs::create_dir(&entry_path).expect("create a replacement directory entry");
            }
            ReplaceEntry::Symlink => {
                symlink("missing-replacement-target", &entry_path)
                    .expect("create a replacement symlink entry");
            }
            ReplaceEntry::Fifo => {
                let name = CString::new(entry_path.as_os_str().as_bytes())
                    .expect("fake replacement FIFO path has no interior NUL");
                assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
            }
        }
        let entry_before = test_r3_git_history_object_state(&entry_path);
        assert_r3_git_history_metadata_refusal_preserves_fixture(&fixture);
        assert!(
            fs::symlink_metadata(&entry_path).is_ok(),
            "the rejected replacement {label} entry remains untouched"
        );
        assert_eq!(
            test_r3_git_history_object_state(&entry_path),
            entry_before,
            "the rejected replacement {label} entry remains byte-for-byte and identity unchanged"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_refuses_a_non_utf8_replace_entry_at_the_bounded_byte_seam() {
    // APFS rejects this pathname before any descriptor-based validator can
    // inspect it. Feed the exact byte slice into the same first-non-dot
    // predicate used by the real `readdir` visitor.
    let refusal = super::r3_require_git_replace_entry_absent(&[b'x', 0xff])
        .map_err(super::R3GitHistoryMetadataRefusal::from_error)
        .expect_err("a non-UTF-8 refs/replace entry must carry the typed refusal");
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHistoryRewriteMetadata
    );
    assert!(
        !refusal.detail.is_empty()
            && refusal.detail.len() <= super::MAX_R3_GIT_HISTORY_METADATA_DETAIL_BYTES,
        "the private typed refusal keeps bounded diagnostic detail"
    );
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_validates_packed_refs_and_refuses_hostile_forms() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
    };

    for (label, bytes) in [
            (
                "no-header-without-peeled-record",
                b"0123456789012345678901234567890123456789 refs/heads/main\n".as_slice(),
            ),
            (
                "peeled-capability-with-one-peeled-record",
                b"# pack-refs with: peeled\n0123456789012345678901234567890123456789 refs/tags/v1\n^abcdefabcdefabcdefabcdefabcdefabcdefabcd\n"
                    .as_slice(),
            ),
            (
                "peeled-and-fully-peeled-capabilities",
                b"# pack-refs with: peeled fully-peeled sorted\n0123456789012345678901234567890123456789 refs/heads/main\n^abcdefabcdefabcdefabcdefabcdefabcdefabcd\n"
                    .as_slice(),
            ),
        ] {
            let valid = TestRoot::new(&format!("r3-git-history-packed-valid-{label}"));
            let fixture = write_r3_git_history_fixture(valid.path(), false);
            fs::write(fixture.common_git.join("packed-refs"), bytes)
                .expect("write syntactically valid packed refs");
            let before = fixture.preserved_state();
            super::validate_r3_git_history_metadata(&fixture.anchor)
                .expect("a valid bounded packed-refs file is accepted");
            assert_eq!(fixture.preserved_state(), before);
        }

    enum PackedRefsCase {
        Malformed,
        Oversized,
        Symlink,
        Fifo,
        ReplacementReference,
        TrailingDotReference,
        UndeclaredPeeledRecord,
        FullyPeeledWithoutPeeled,
        MultiplePeeledRecords,
        MalformedPeeledRecord,
    }

    for (label, case) in [
        ("malformed", PackedRefsCase::Malformed),
        ("oversized", PackedRefsCase::Oversized),
        ("symlink", PackedRefsCase::Symlink),
        ("fifo", PackedRefsCase::Fifo),
        ("replace-reference", PackedRefsCase::ReplacementReference),
        (
            "trailing-dot-reference",
            PackedRefsCase::TrailingDotReference,
        ),
        ("undeclared-peeled", PackedRefsCase::UndeclaredPeeledRecord),
        (
            "fully-peeled-without-peeled",
            PackedRefsCase::FullyPeeledWithoutPeeled,
        ),
        ("multiple-peeled", PackedRefsCase::MultiplePeeledRecords),
        ("malformed-peeled", PackedRefsCase::MalformedPeeledRecord),
    ] {
        let root = TestRoot::new(&format!("r3-git-history-packed-{label}"));
        let fixture = write_r3_git_history_fixture(root.path(), false);
        let packed = fixture.common_git.join("packed-refs");
        match case {
            PackedRefsCase::Malformed => {
                fs::write(&packed, b"malformed packed refs\n")
                    .expect("write a malformed packed-refs line");
            }
            PackedRefsCase::Oversized => {
                fs::File::create(&packed)
                    .expect("create a sparse oversized packed-refs file")
                    .set_len(super::MAX_R3_GIT_PACKED_REFS_BYTES as u64 + 1)
                    .expect("extend packed-refs beyond its fixed byte cap");
            }
            PackedRefsCase::Symlink => {
                symlink("missing-packed-refs-target", &packed)
                    .expect("create a packed-refs symlink");
            }
            PackedRefsCase::Fifo => {
                let name = CString::new(packed.as_os_str().as_bytes())
                    .expect("fake packed-refs FIFO path has no interior NUL");
                assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
            }
            PackedRefsCase::ReplacementReference => {
                fs::write(
                        &packed,
                        b"0123456789012345678901234567890123456789 refs/replace/abcdefabcdefabcdefabcdefabcdefabcdefabcd\n",
                    )
                    .expect("write a replacement packed ref");
            }
            PackedRefsCase::TrailingDotReference => {
                fs::write(
                    &packed,
                    b"0123456789012345678901234567890123456789 refs/heads/trailing.\n",
                )
                .expect("write a trailing-dot packed ref");
            }
            PackedRefsCase::UndeclaredPeeledRecord => {
                fs::write(
                        &packed,
                        b"0123456789012345678901234567890123456789 refs/tags/v1\n^abcdefabcdefabcdefabcdefabcdefabcdefabcd\n",
                    )
                    .expect("write a packed ref with an undeclared peeled record");
            }
            PackedRefsCase::FullyPeeledWithoutPeeled => {
                fs::write(
                        &packed,
                        b"# pack-refs with: fully-peeled\n0123456789012345678901234567890123456789 refs/heads/main\n",
                    )
                    .expect("write an internally inconsistent packed-refs header");
            }
            PackedRefsCase::MultiplePeeledRecords => {
                fs::write(
                        &packed,
                        b"# pack-refs with: peeled\n0123456789012345678901234567890123456789 refs/tags/v1\n^abcdefabcdefabcdefabcdefabcdefabcdefabcd\n^0123456789012345678901234567890123456789\n",
                    )
                    .expect("write a packed ref with multiple peeled records");
            }
            PackedRefsCase::MalformedPeeledRecord => {
                fs::write(
                        &packed,
                        b"# pack-refs with: peeled\n0123456789012345678901234567890123456789 refs/tags/v1\n^not-a-sha1\n",
                    )
                    .expect("write a packed ref with a malformed peeled record");
            }
        }
        let packed_before = test_r3_git_history_object_state(&packed);
        assert_r3_git_history_metadata_refusal_preserves_fixture(&fixture);
        assert!(
            fs::symlink_metadata(&packed).is_ok(),
            "the rejected packed-refs {label} object remains untouched"
        );
        assert_eq!(
            test_r3_git_history_object_state(&packed),
            packed_before,
            "the rejected packed-refs {label} object remains byte-for-byte and identity unchanged"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_refuses_grafts_and_shallow_in_each_distinct_git_directory() {
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, fs::symlink},
    };

    enum PresentMetadata {
        Regular,
        Directory,
        Symlink,
        Fifo,
    }

    for (location, entry_name, present) in [
        ("worktree", "grafts", PresentMetadata::Regular),
        ("common", "grafts", PresentMetadata::Directory),
        ("worktree", "shallow", PresentMetadata::Symlink),
        ("common", "shallow", PresentMetadata::Fifo),
    ] {
        let root = TestRoot::new(&format!("r3-git-history-{location}-{entry_name}"));
        let fixture = write_r3_git_history_fixture(root.path(), true);
        let git_directory = match location {
            "worktree" => &fixture.worktree_git,
            "common" => &fixture.common_git,
            _ => unreachable!("the test enumerates both distinct Git directories"),
        };
        let path = if entry_name == "grafts" {
            git_directory.join("info/grafts")
        } else {
            git_directory.join(entry_name)
        };
        fs::create_dir_all(path.parent().expect("metadata path has a parent"))
            .expect("create the fake metadata parent");
        match present {
            PresentMetadata::Regular => {
                fs::write(&path, b"historical graft\n").expect("write a fake graft record");
            }
            PresentMetadata::Directory => {
                fs::create_dir(&path).expect("create a directory at the graft path");
            }
            PresentMetadata::Symlink => {
                symlink("missing-shallow-target", &path)
                    .expect("create a shallow metadata symlink");
            }
            PresentMetadata::Fifo => {
                let name = CString::new(path.as_os_str().as_bytes())
                    .expect("fake shallow FIFO path has no interior NUL");
                assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
            }
        }
        assert_r3_git_history_metadata_refusal_preserves_fixture(&fixture);
        assert!(
            fs::symlink_metadata(&path).is_ok(),
            "the rejected {location} {entry_name} metadata remains untouched"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_history_metadata_rechecks_retained_descriptors_without_mutating_repository_state() {
    use std::os::unix::{fs::MetadataExt, io::AsRawFd};

    let mutation = TestRoot::new("r3-git-history-packed-mutation");
    let fixture = write_r3_git_history_fixture(mutation.path(), false);
    let packed = fixture.common_git.join("packed-refs");
    let valid = b"0123456789012345678901234567890123456789 refs/heads/main\n";
    fs::write(&packed, valid).expect("write initially valid packed refs");
    super::validate_r3_git_history_metadata(&fixture.anchor)
        .expect("the initial packed-refs descriptor state is valid");
    let inode = fs::metadata(&packed)
        .expect("inspect the retained packed-refs path")
        .ino();
    let mut malformed = valid.to_vec();
    malformed[0] = b'!';
    fs::write(&packed, &malformed).expect("mutate packed-refs in place between checks");
    assert_eq!(
        fs::metadata(&packed)
            .expect("inspect the mutated packed-refs path")
            .ino(),
        inode,
        "the packed-refs mutation keeps its filesystem object"
    );
    assert_r3_git_history_metadata_refusal_preserves_fixture(&fixture);

    let replacement = TestRoot::new("r3-git-history-common-directory-replacement");
    let fixture = write_r3_git_history_fixture(replacement.path(), false);
    super::validate_r3_git_history_metadata(&fixture.anchor)
        .expect("the initial common Git descriptor state is valid");
    let moved = replacement.path().join("moved-common-git");
    fs::rename(&fixture.common_git, &moved)
        .expect("move the retained common Git directory away from its fixed path");
    fs::create_dir(&fixture.common_git).expect("create a foreign replacement common Git directory");
    fs::write(fixture.common_git.join("foreign"), b"foreign replacement\n")
        .expect("write a foreign replacement marker");
    let refusal = super::validate_r3_git_history_metadata(&fixture.anchor)
        .expect_err("a replaced common Git path must differ from its retained descriptor");
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHistoryRewriteMetadata
    );
    assert_eq!(
        fs::read(moved.join("index")).expect("read the moved retained index"),
        b"synthetic index\n"
    );
    assert_eq!(
        fs::read(moved.join("refs/heads/main")).expect("read the moved unrelated ref"),
        b"synthetic unrelated ref\n"
    );
    assert_eq!(
        fs::read(fixture.common_git.join("foreign"))
            .expect("read the foreign replacement left untouched"),
        b"foreign replacement\n"
    );
    assert_eq!(
        fs::read(&fixture.worktree_marker).expect("read the unchanged worktree marker"),
        b"synthetic worktree\n"
    );

    let cloexec = TestRoot::new("r3-git-history-cloexec");
    let fixture = write_r3_git_history_fixture(cloexec.path(), false);
    let state = fixture.preserved_state();
    let descriptor = fixture.anchor._common_git.directory.as_raw_fd();
    let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFD) };
    assert!(flags >= 0, "read retained common Git descriptor flags");
    assert_eq!(
        unsafe { libc::fcntl(descriptor, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
        0,
        "clear FD_CLOEXEC only for this fake descriptor test"
    );
    let refusal = super::validate_r3_git_history_metadata(&fixture.anchor)
        .expect_err("a retained Git descriptor without FD_CLOEXEC is refused");
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHistoryRewriteMetadata
    );
    assert_eq!(fixture.preserved_state(), state);
}

#[test]
// Rejects noncanonical approval encodings and caller-selected governance fields.
fn r3_requirements_approval_rejects_noncanonical_and_caller_selected_forms() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let root = TestRoot::new("r3-approval-canonical");
    write_r3_governance_fixture(root.path());
    let original = r3_approval_bytes(root.path());
    let original_text = std::str::from_utf8(&original).expect("fixture is UTF-8");
    let duplicate = original_text.replacen(
        "\"format_version\":1,",
        "\"format_version\":1,\"format_version\":1,",
        1,
    );
    let reordered = original_text.replacen(
            "{\"format_version\":1,\"record_type\":\"powerscope.cell_current.r3.requirements_approval\",",
            "{\"record_type\":\"powerscope.cell_current.r3.requirements_approval\",\"format_version\":1,",
            1,
        );
    let nested_reordered = original_text.replacen(
            "\"r3_specification\":{\"relative_path\":\"docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md\",\"byte_len\":299143,",
            "\"r3_specification\":{\"byte_len\":299143,\"relative_path\":\"docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md\",",
            1,
        );
    let missing_verdict = original_text.replacen(",\"verdict\":\"approve_r3_requirements\"", "", 1);

    let mut cases = vec![
        (
            "leading whitespace",
            [b" ".as_slice(), original.as_slice()].concat(),
        ),
        ("trailing whitespace", [original.as_slice(), b"\n"].concat()),
        ("trailing data", [original.as_slice(), b"x"].concat()),
        ("duplicate", duplicate.into_bytes()),
        ("reordered", reordered.into_bytes()),
        ("nested reordered", nested_reordered.into_bytes()),
        ("missing", missing_verdict.into_bytes()),
    ];
    for forbidden_field in ["self_sha256", "approval_path", "approval_ref", "approved"] {
        cases.push((
            forbidden_field,
            format!(
                "{},\"{forbidden_field}\":true}}",
                original_text
                    .strip_suffix('}')
                    .expect("fixture is an object")
            )
            .into_bytes(),
        ));
    }

    for (name, bytes) in cases {
        write_r3_approval_bytes(root.path(), &bytes);
        assert!(
            super::load_r3_requirements_approval_for_test(root.path()).is_err(),
            "{name} approval form must be rejected"
        );
    }

    write_r3_approval_bytes(root.path(), &vec![b'x'; 64 * 1024 + 1]);
    assert!(
        super::load_r3_requirements_approval_for_test(root.path()).is_err(),
        "the fixed approval record is bounded before JSON parsing"
    );
}

#[test]
fn r3_requirements_approval_verifies_fixed_descriptor_identities() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let changed = TestRoot::new("r3-approval-changed-governance");
    write_r3_governance_fixture(changed.path());
    let r2_spec = changed
        .path()
        .join("docs/superpowers/specs/2026-08-29-cell-current-native-recipe.md");
    fs::write(&r2_spec, b"changed R2 governing document").unwrap();
    assert!(
        super::load_r3_requirements_approval_for_test(changed.path()).is_err(),
        "the descriptor-derived raw length, SHA-256, and Git SHA-1 blob identity must agree"
    );

    let wrong_native_tool = TestRoot::new("r3-approval-wrong-native-tool");
    write_r3_governance_fixture(wrong_native_tool.path());
    let wrong_tool = String::from_utf8(r3_approval_bytes(wrong_native_tool.path()))
        .unwrap()
        .replacen("\"deck.cir\"", "\"caller-deck.cir\"", 1);
    write_r3_approval_bytes(wrong_native_tool.path(), wrong_tool.as_bytes());
    assert!(
        super::load_r3_requirements_approval_for_test(wrong_native_tool.path()).is_err(),
        "the fixed six-element native argv admits no caller replacement"
    );

    let wrong_review = TestRoot::new("r3-approval-wrong-review");
    write_r3_governance_fixture(wrong_review.path());
    let wrong_role = String::from_utf8(r3_approval_bytes(wrong_review.path()))
        .unwrap()
        .replacen("\"claude_opus\"", "\"caller_selected\"", 1);
    write_r3_approval_bytes(wrong_review.path(), wrong_role.as_bytes());
    assert!(
        super::load_r3_requirements_approval_for_test(wrong_review.path()).is_err(),
        "the three procedural reviews have a fixed closed order"
    );

    let wrong_mode = TestRoot::new("r3-approval-wrong-mode");
    write_r3_governance_fixture(wrong_mode.path());
    let wrong_mode_record = String::from_utf8(r3_approval_bytes(wrong_mode.path()))
        .unwrap()
        .replacen("\"file_mode\":33188", "\"file_mode\":33261", 1);
    write_r3_approval_bytes(wrong_mode.path(), wrong_mode_record.as_bytes());
    assert!(
        super::load_r3_requirements_approval_for_test(wrong_mode.path()).is_err(),
        "a mode outside the fixed non-executable Git mode is rejected"
    );

    let wrong_runtime_format = TestRoot::new("r3-approval-wrong-runtime-format");
    write_r3_governance_fixture(wrong_runtime_format.path());
    let wrong_runtime_format_record =
        String::from_utf8(r3_approval_bytes(wrong_runtime_format.path()))
            .unwrap()
            .replacen("\"format_version\":2", "\"format_version\":3", 1);
    write_r3_approval_bytes(
        wrong_runtime_format.path(),
        wrong_runtime_format_record.as_bytes(),
    );
    assert!(
        super::load_r3_requirements_approval_for_test(wrong_runtime_format.path()).is_err(),
        "the fixed runtime JSON format values are part of the closed approval identity"
    );

    let missing_fixed_path = TestRoot::new("r3-approval-missing-fixed-path");
    let alternative = missing_fixed_path.path().join("alternative/approval.json");
    fs::create_dir_all(alternative.parent().unwrap()).unwrap();
    fs::write(
        alternative,
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures/cell-current/native-readiness-r3-approval.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        super::load_r3_requirements_approval_for_test(missing_fixed_path.path()).is_err(),
        "a valid record at another path is not an approval route"
    );

    #[cfg(unix)]
    {
        let symlinked = TestRoot::new("r3-approval-symlink");
        write_r3_governance_fixture(symlinked.path());
        let profile = symlinked
            .path()
            .join("fixtures/cell-current/reference-profile-r2-provisional.json");
        let target = symlinked.path().join("outside-profile.json");
        fs::rename(&profile, &target).unwrap();
        std::os::unix::fs::symlink(&target, &profile).unwrap();
        assert!(
            super::load_r3_requirements_approval_for_test(symlinked.path()).is_err(),
            "a fixed identity must be opened as a no-follow regular file"
        );
    }
}

#[test]
fn r3_approval_assembly_requires_the_private_loader_witness() {
    fn requires_private_loader_witness(
        _: fn(
            &super::R3ApprovalLoaderWitness,
            R3SpecificationIdentity,
            TrackedFileIdentity,
            TrackedFileIdentity,
            R2RuntimeInputIdentity,
            R2RuntimeInputIdentity,
            R2NativeToolIdentity,
            [ProceduralReview; 3],
        ) -> R3RequirementsApproval,
    ) {
    }

    requires_private_loader_witness(R3RequirementsApproval::new);
}

#[test]
fn r3_nested_identity_constructors_require_the_private_loader_witness() {
    fn requires_r3_specification_witness(
        _: fn(
            &super::R3ApprovalLoaderWitness,
            String,
            u64,
            FixedSha256,
        ) -> Result<R3SpecificationIdentity>,
    ) {
    }
    fn requires_tracked_file_witness(
        _: fn(
            &super::R3ApprovalLoaderWitness,
            String,
            GitBlobOidSha1,
            GitFileMode,
            u64,
            FixedSha256,
            u64,
            &str,
        ) -> Result<TrackedFileIdentity>,
    ) {
    }
    fn requires_runtime_input_witness(
        _: fn(
            &super::R3ApprovalLoaderWitness,
            TrackedFileIdentity,
            u32,
        ) -> Result<R2RuntimeInputIdentity>,
    ) {
    }
    fn requires_native_tool_witness(
        _: fn(
            &super::R3ApprovalLoaderWitness,
            String,
            FixedSha256,
            String,
            String,
            [String; 6],
        ) -> Result<R2NativeToolIdentity>,
    ) {
    }
    fn requires_procedural_review_witness(
        _: fn(
            &super::R3ApprovalLoaderWitness,
            ProceduralReviewerRole,
            u64,
            FixedSha256,
            &str,
        ) -> Result<ProceduralReview>,
    ) {
    }

    requires_r3_specification_witness(R3SpecificationIdentity::try_new);
    requires_tracked_file_witness(TrackedFileIdentity::try_new);
    requires_runtime_input_witness(R2RuntimeInputIdentity::try_new);
    requires_native_tool_witness(R2NativeToolIdentity::try_new);
    requires_procedural_review_witness(ProceduralReview::try_new);
}

#[test]
fn r3_git_blob_sha1_hashes_git_blob_preimages_not_raw_bytes() {
    let empty_blob = GitBlobOidSha1::from_blob_bytes(b"");
    assert_eq!(
        empty_blob.as_str(),
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
        "the known empty Git blob object includes the blob header"
    );
    assert_ne!(
        empty_blob.as_str(),
        "da39a3ee5e6b4b0d3255bfef95601890afd80709",
        "the raw SHA-1 of empty bytes is not its Git blob object ID"
    );
}

#[test]
fn rejects_unknown_missing_and_duplicate_profile_fields_at_each_boundary() {
    let inputs = test_manifest_for_events();

    let mut unknown = profile_value(&inputs);
    unknown
        .as_object_mut()
        .unwrap()
        .insert("unexpected".into(), Value::Bool(true));
    assert!(
        profile_error(&serde_json::to_vec(&unknown).unwrap(), &inputs).contains("unknown field")
    );

    let mut nested_unknown = profile_value(&inputs);
    nested_unknown["levels"][0]
        .as_object_mut()
        .unwrap()
        .insert("unexpected".into(), Value::Bool(true));
    assert!(
        profile_error(&serde_json::to_vec(&nested_unknown).unwrap(), &inputs)
            .contains("unknown field")
    );

    let mut nested_missing = profile_value(&inputs);
    nested_missing["event_grids"][0]["analysis_window"]
        .as_object_mut()
        .unwrap()
        .remove("end_s");
    assert!(
        profile_error(&serde_json::to_vec(&nested_missing).unwrap(), &inputs)
            .contains("missing field")
    );

    let valid = String::from_utf8(profile_bytes(&inputs)).unwrap();
    let duplicate = valid.replacen(
        "\"format_version\":1,",
        "\"format_version\":1,\"format_version\":1,",
        1,
    );
    assert!(profile_error(duplicate.as_bytes(), &inputs).contains("duplicate field"));

    let mut self_hash = profile_value(&inputs);
    self_hash["profile_sha256"] = Value::String(hash('a'));
    assert!(
        profile_error(&serde_json::to_vec(&self_hash).unwrap(), &inputs).contains("unknown field")
    );

    let mut missing = profile_value(&inputs);
    missing
        .as_object_mut()
        .unwrap()
        .remove("input_manifest_sha256");
    assert!(
        profile_error(&serde_json::to_vec(&missing).unwrap(), &inputs).contains("missing field")
    );
}

#[test]
fn rejects_profile_byte_boundary_and_unsupported_authority_values() {
    let inputs = test_manifest_for_events();
    let valid = profile_bytes(&inputs);

    let mut trailing = valid.clone();
    trailing.extend_from_slice(b" trailing");
    assert!(profile_error(&trailing, &inputs).contains("trailing"));

    assert!(profile_error(&[0xff, 0xfe], &inputs).contains("not UTF-8"));

    let oversized = vec![b' '; super::MAX_PROFILE_BYTES + 1];
    assert!(profile_error(&oversized, &inputs).contains("byte bound"));

    let mut wrong_version = profile_value(&inputs);
    wrong_version["format_version"] = json!(2);
    assert!(
        profile_error(&serde_json::to_vec(&wrong_version).unwrap(), &inputs)
            .contains("format_version")
    );

    let mut non_authorizing = profile_value(&inputs);
    non_authorizing["provisional"] = json!(false);
    assert!(
        profile_error(&serde_json::to_vec(&non_authorizing).unwrap(), &inputs)
            .contains("provisional")
    );
}

#[test]
fn requires_canonical_profile_event_grid_and_level_order() {
    let inputs = test_manifest_for_events();

    let mut reordered_grid = profile_value(&inputs);
    reordered_grid["event_grids"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    assert!(
        profile_error(&serde_json::to_vec(&reordered_grid).unwrap(), &inputs)
            .contains("event_grids")
    );

    let mut repeated_grid = profile_value(&inputs);
    repeated_grid["event_grids"][1]["event_id"] = json!(0);
    assert!(
        profile_error(&serde_json::to_vec(&repeated_grid).unwrap(), &inputs)
            .contains("event_grids")
    );

    let mut missing_grid = profile_value(&inputs);
    missing_grid["event_grids"].as_array_mut().unwrap().pop();
    assert!(
        profile_error(&serde_json::to_vec(&missing_grid).unwrap(), &inputs).contains("event_grids")
    );

    let mut reordered_level = profile_value(&inputs);
    reordered_level["levels"].as_array_mut().unwrap().swap(0, 1);
    assert!(
        profile_error(&serde_json::to_vec(&reordered_level).unwrap(), &inputs).contains("levels")
    );

    let mut repeated_level = profile_value(&inputs);
    repeated_level["levels"][1]["level"] = json!(0);
    assert!(
        profile_error(&serde_json::to_vec(&repeated_level).unwrap(), &inputs).contains("levels")
    );

    let mut missing_level = profile_value(&inputs);
    missing_level["levels"].as_array_mut().unwrap().pop();
    assert!(
        profile_error(&serde_json::to_vec(&missing_level).unwrap(), &inputs).contains("levels")
    );
}

#[test]
fn rejects_profile_identity_finite_window_and_limit_errors() {
    let inputs = test_manifest_for_events();

    let mut wrong_input_hash = profile_value(&inputs);
    wrong_input_hash["input_manifest_sha256"] = Value::String(hash('0'));
    assert!(
        profile_error(&serde_json::to_vec(&wrong_input_hash).unwrap(), &inputs)
            .contains("original input manifest bytes")
    );

    let mut nonfinite = String::from_utf8(profile_bytes(&inputs)).unwrap();
    let marker = "\"relative_tolerance\":";
    let value_start = nonfinite
        .find(marker)
        .expect("profile has relative tolerance")
        + marker.len();
    let value_end = value_start
        + nonfinite[value_start..]
            .find(',')
            .expect("relative tolerance is followed by another level field");
    nonfinite.replace_range(value_start..value_end, "1e999");
    assert!(profile_error(nonfinite.as_bytes(), &inputs).contains("invalid"));

    let mut reversed_window = profile_value(&inputs);
    reversed_window["event_grids"][0]["analysis_window"]["start_s"] = json!(1.0);
    assert!(
        profile_error(&serde_json::to_vec(&reversed_window).unwrap(), &inputs).contains("window")
    );

    let mut zero_step = profile_value(&inputs);
    zero_step["levels"][0]["maximum_timestep_s"] = json!(0.0);
    assert!(
        profile_error(&serde_json::to_vec(&zero_step).unwrap(), &inputs)
            .contains("maximum_timestep_s")
    );

    let mut bad_settling = profile_value(&inputs);
    bad_settling["settling_limits"]["maximum_low_output_v"] = json!(1.7);
    bad_settling["settling_limits"]["minimum_high_output_v"] = json!(1.6);
    assert!(
        profile_error(&serde_json::to_vec(&bad_settling).unwrap(), &inputs)
            .contains("maximum_low_output_v")
    );

    let mut zero_budget = profile_value(&inputs);
    zero_budget["control_numerical_budgets"]["total_energy_difference_j"] = json!(0.0);
    assert!(
        profile_error(&serde_json::to_vec(&zero_budget).unwrap(), &inputs)
            .contains("total_energy_difference_j")
    );
}

#[test]
fn profile_hash_is_bound_to_original_bytes_not_reserialized_json() {
    let inputs = test_manifest_for_events();
    let compact = profile_bytes(&inputs);
    let padded = format!("\n{}\n", String::from_utf8(compact.clone()).unwrap());

    let compact_profile = super::parse_profile(&compact, &inputs).unwrap();
    let padded_profile = super::parse_profile(padded.as_bytes(), &inputs).unwrap();
    assert_ne!(
        compact_profile.profile_sha256().as_str(),
        padded_profile.profile_sha256().as_str()
    );
    assert_eq!(
        compact_profile.input_manifest_sha256().as_str(),
        padded_profile.input_manifest_sha256().as_str()
    );
}

#[test]
fn records_the_hash_of_original_manifest_bytes() {
    let compact = valid_manifest_bytes_for_test();
    let padded = format!("\n{}\n", std::str::from_utf8(&compact).unwrap());

    let compact_manifest = parse_inputs(&compact).expect("compact manifest parses");
    let padded_manifest = parse_inputs(padded.as_bytes()).expect("padded manifest parses");

    assert_ne!(
        compact_manifest.original_bytes_sha256().as_str(),
        padded_manifest.original_bytes_sha256().as_str()
    );
}

#[test]
fn exact_r2_manifest_is_a_distinct_parseable_input_identity() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current/input-manifest-r2.json");
    let bytes = fs::read(path).expect("the approved R2 input fixture exists");
    let manifest = parse_inputs(&bytes).expect("the approved R2 input fixture parses");
    assert_eq!(manifest.format_version(), 2);
}

#[test]
fn r2_manifest_rejects_every_changed_pinned_ngspice_identity_field() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current/input-manifest-r2.json");
    let bytes = fs::read(path).expect("the approved R2 input fixture exists");

    for (field, value) in [
        ("executable_sha256", serde_json::json!("0".repeat(64))),
        ("version", serde_json::json!("46")),
        ("build", serde_json::json!("KLU CIDER-1.b1 XSPICE changed")),
    ] {
        let mut changed: serde_json::Value =
            serde_json::from_slice(&bytes).expect("the approved R2 input fixture is JSON");
        changed["ngspice"][field] = value;
        let changed = serde_json::to_vec(&changed).expect("changed R2 manifest serializes");

        assert!(
            parse_inputs(&changed).is_err(),
            "R2 must reject a changed pinned ngspice {field} before readiness admission"
        );
    }
}

#[test]
fn exact_r2_profile_binds_the_exact_r2_manifest_bytes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_bytes = fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
        .expect("the approved R2 input fixture exists");
    let manifest = parse_inputs(&manifest_bytes).expect("the approved R2 input fixture parses");
    let profile_bytes =
        fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
            .expect("the approved R2 profile fixture exists");
    let profile = super::parse_profile(&profile_bytes, &manifest)
        .expect("the approved R2 profile binds the exact R2 manifest bytes");
    assert_eq!(
        profile.input_manifest_sha256().as_str(),
        manifest.original_bytes_sha256().as_str()
    );
}

#[test]
fn r2_pinned_pm3_and_tt_wrapper_bytes_derive_the_diagnostic_bins_and_include_order() {
    if crate::cell_current::private_inputs_missing() {
        return;
    }
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let candidate_root = project_root
        .join(".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate");
    let manifest = parse_inputs(
        &fs::read(project_root.join("fixtures/cell-current/input-manifest-r2.json"))
            .expect("R2 input fixture exists"),
    )
    .expect("R2 input fixture parses");

    for (path, expected_model, expected_width_max, expected_u0) in [
        (
            "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice",
            "sky130_fd_pr__nfet_01v8__model.58",
            1.26e-6,
            2.859_798_223e-2,
        ),
        (
            "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice",
            "sky130_fd_pr__pfet_01v8_hvt__model.76",
            1.12e-6,
            1.250_342_728e-2,
        ),
    ] {
        let bytes = fs::read(candidate_root.join(path))
            .unwrap_or_else(|error| panic!("read pinned PM3 source {path}: {error}"));
        let source = manifest
            .sources()
            .iter()
            .find(|source| source.relative_path().as_str() == path)
            .expect("R2 manifest names the PM3 child");
        assert_eq!(sha256(&bytes), source.sha256().as_str());
        let text = std::str::from_utf8(&bytes).expect("pinned PM3 source is UTF-8 ASCII");
        assert!(
            text.lines().any(|line| {
                line.contains(".param")
                    && line.contains("l = 1")
                    && line.contains("w = 1")
                    && line.contains("nf = 1.0")
            }),
            "the pinned PM3 default binds nf=1"
        );
        assert!(
            text.lines().any(|line| line.contains("nf = {nf}")),
            "the PM3 subcircuit passes its default nf to the internal MOS"
        );

        let matching = source_model_cards(text)
            .into_iter()
            .filter(|(_, card)| {
                let lmin = source_model_parameter(card, "lmin");
                let lmax = source_model_parameter(card, "lmax");
                let wmin = source_model_parameter(card, "wmin");
                let wmax = source_model_parameter(card, "wmax");
                1.0e-6 >= lmin && 1.0e-6 < lmax && 1.0e-6 >= wmin && 1.0e-6 < wmax
            })
            .collect::<Vec<_>>();
        assert_eq!(
            matching.len(),
            1,
            "HSA bin pruning must be unique at l=w=1 um"
        );
        let (selected_name, selected_card) = matching[0];
        assert_eq!(selected_name, expected_model);
        assert_ne!(selected_name.rsplit('.').next(), Some("0"));
        assert_eq!(source_model_parameter(selected_card, "lmin"), 1.0e-6);
        assert_eq!(source_model_parameter(selected_card, "lmax"), 2.0e-6);
        assert_eq!(source_model_parameter(selected_card, "wmin"), 1.0e-6);
        assert_eq!(
            source_model_parameter(selected_card, "wmax"),
            expected_width_max
        );
        assert_eq!(source_model_parameter(selected_card, "version"), 4.5);
        assert_eq!(source_model_parameter(selected_card, "tnom"), 30.0);
        assert_eq!(source_model_parameter(selected_card, "u0"), expected_u0);
    }

    let wrapper = fs::read(project_root.join(
            ".superpowers/sdd/2026-08-28-cell-current-validation/task-8-unblock/source-audit-downloads/pr-sky130-lib-bb8c.spice",
        ))
        .expect("the pinned PR TT-wrapper fixture exists");
    assert_eq!(
        sha256(&wrapper),
        "f5fbc01dce8a14735355c44c28eb3c99befe8cf73e42cb07bece86dcf8472c48"
    );
    let tt = std::str::from_utf8(&wrapper)
        .expect("pinned TT wrapper is UTF-8 ASCII")
        .split_once(".lib tt\n")
        .and_then(|(_, tail)| tail.split_once(".endl\n").map(|(section, _)| section))
        .expect("pinned wrapper contains a complete TT section");
    let positions = manifest.include_recipe()[..4]
        .iter()
        .map(|entry| {
            let wrapper_path = entry
                .relative_path()
                .as_str()
                .replacen("pr/cells/", "../cells/", 1);
            tt.find(&format!(".include \"{wrapper_path}\""))
                .expect("every selected direct PR include occurs in the TT wrapper")
        })
        .collect::<Vec<_>>();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "R2 retains the selected direct-source relative order from the pinned TT wrapper"
    );
}

#[test]
fn native_source_closure_rejects_transmission_line_devices() {
    super::verify_spice_source_has_no_transmission_line_device(
        "safe.spice",
        b"* comment\n.subckt safe a y\nX1 a y safe_child\n.ends safe\n",
    )
    .expect("ordinary subcircuit source has no transmission-line device");

    let error = super::verify_spice_source_has_no_transmission_line_device(
        "unsafe.spice",
        b"TLINE in_p in_n out_p out_n Z0=50 TD=1n\n",
    )
    .expect_err("a transmission-line device can alter the transient step cap");
    assert!(error.to_string().contains("transmission-line device"));
}

#[test]
fn rejects_unknown_missing_and_unsupported_manifest_fields() {
    let mut unknown = manifest_value(valid_manifest_dto());
    unknown
        .as_object_mut()
        .unwrap()
        .insert("unexpected".into(), serde_json::Value::Bool(true));
    assert!(input_error(&serde_json::to_vec(&unknown).unwrap()).contains("unknown field"));

    let mut missing = manifest_value(valid_manifest_dto());
    missing.as_object_mut().unwrap().remove("format_version");
    assert!(input_error(&serde_json::to_vec(&missing).unwrap()).contains("missing field"));

    let mut unsupported = valid_manifest_dto();
    unsupported.format_version = 3;
    assert!(input_error(&manifest_bytes(unsupported)).contains("unsupported"));
}

#[test]
fn requires_explicit_adapter_availability_consistent_with_requirement() {
    let mut no_adapter = manifest_value(valid_manifest_dto());
    no_adapter["adapter_required"] = json!(false);
    no_adapter["approved_adapter_sha256"] = json!({"availability": "unavailable"});
    assert!(
        parse_inputs(&serde_json::to_vec(&no_adapter).unwrap()).is_ok(),
        "a direct source candidate must explicitly say that no adapter is required"
    );

    let mut adapter_required = manifest_value(valid_manifest_dto());
    adapter_required["adapter_required"] = json!(true);
    adapter_required["approved_adapter_sha256"] = json!({
        "availability": "available",
        "sha256": hash('f')
    });
    assert!(
        parse_inputs(&serde_json::to_vec(&adapter_required).unwrap()).is_ok(),
        "an adapter-required candidate must carry its reviewed adapter identity"
    );

    let mut false_with_hash = adapter_required.clone();
    false_with_hash["adapter_required"] = json!(false);
    assert!(parse_inputs(&serde_json::to_vec(&false_with_hash).unwrap()).is_err());

    let mut true_without_hash = no_adapter.clone();
    true_without_hash["adapter_required"] = json!(true);
    assert!(parse_inputs(&serde_json::to_vec(&true_without_hash).unwrap()).is_err());

    let mut missing_required = no_adapter.clone();
    missing_required
        .as_object_mut()
        .unwrap()
        .remove("adapter_required");
    assert!(input_error(&serde_json::to_vec(&missing_required).unwrap()).contains("missing"));

    let mut missing_availability = no_adapter.clone();
    missing_availability
        .as_object_mut()
        .unwrap()
        .remove("approved_adapter_sha256");
    assert!(input_error(&serde_json::to_vec(&missing_availability).unwrap()).contains("missing"));

    let mut unknown_availability_field = no_adapter;
    unknown_availability_field["approved_adapter_sha256"]["unexpected"] = json!(true);
    assert!(
        input_error(&serde_json::to_vec(&unknown_availability_field).unwrap())
            .contains("unknown field")
    );
}

#[test]
fn review_requires_explicit_q_before_but_allows_null() {
    let mut missing = manifest_value(valid_manifest_dto());
    for event in missing["events"]
        .as_array_mut()
        .expect("valid fixture has event records")
    {
        event
            .as_object_mut()
            .expect("event is an object")
            .remove("q_before");
    }
    assert!(matches!(
        parse_inputs(&serde_json::to_vec(&missing).unwrap()),
        Err(Error::Input(message))
            if message.contains("missing field") && message.contains("q_before")
    ));

    let explicit_null = manifest_value(valid_manifest_dto());
    assert!(explicit_null["events"]
        .as_array()
        .unwrap()
        .iter()
        .all(|event| event.as_object().unwrap().contains_key("q_before")));
    assert!(explicit_null["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["cell"] != "sky130_fd_sc_hd__edfxtp_1")
        .all(|event| event["q_before"].is_null()));
    assert!(parse_inputs(&serde_json::to_vec(&explicit_null).unwrap()).is_ok());

    let duplicate = String::from_utf8(valid_manifest_bytes_for_test())
        .unwrap()
        .replacen(
            "\"q_before\":null",
            "\"q_before\":null,\"q_before\":null",
            1,
        );
    let error = input_error(duplicate.as_bytes());
    assert!(error.contains("duplicate field") && error.contains("q_before"));
}

#[test]
fn review_requires_explicit_include_section_but_allows_null() {
    let mut missing = manifest_value(valid_manifest_dto());
    let missing_recipe = missing["include_recipe"][0]
        .as_object_mut()
        .expect("include recipe entry is an object");
    missing_recipe.insert(
        "directive".into(),
        serde_json::Value::String("include".into()),
    );
    missing_recipe.remove("section");
    assert!(matches!(
        parse_inputs(&serde_json::to_vec(&missing).unwrap()),
        Err(Error::Input(message))
            if message.contains("missing field") && message.contains("section")
    ));

    let mut explicit_null = manifest_value(valid_manifest_dto());
    let explicit_recipe = explicit_null["include_recipe"][0]
        .as_object_mut()
        .expect("include recipe entry is an object");
    explicit_recipe.insert(
        "directive".into(),
        serde_json::Value::String("include".into()),
    );
    explicit_recipe.insert("section".into(), serde_json::Value::Null);
    assert!(parse_inputs(&serde_json::to_vec(&explicit_null).unwrap()).is_ok());

    let duplicate = String::from_utf8(valid_manifest_bytes_for_test())
        .unwrap()
        .replacen(
            "\"section\":\"tt\"",
            "\"section\":\"tt\",\"section\":\"tt\"",
            1,
        );
    let error = input_error(duplicate.as_bytes());
    assert!(error.contains("duplicate field") && error.contains("section"));
}

#[test]
fn review_rejects_unapproved_design_identity() {
    let mut dto = valid_manifest_dto();
    dto.design_sha256 = hash('0');
    assert!(matches!(
        parse_inputs(&manifest_bytes(dto)),
        Err(Error::Input(message)) if message.contains("approved R2 design")
    ));
}

#[test]
fn rejects_repeated_records_and_missing_include_declarations() {
    let mut repeated_source = valid_manifest_dto();
    repeated_source
        .sources
        .push(repeated_source.sources[0].clone());
    assert!(input_error(&manifest_bytes(repeated_source)).contains("repeat"));

    let mut repeated_cell = valid_manifest_dto();
    repeated_cell.cells[1].cell = Cell::Inv1;
    assert!(input_error(&manifest_bytes(repeated_cell)).contains("repeat"));

    let mut missing_cell = valid_manifest_dto();
    missing_cell.cells.pop();
    assert!(input_error(&manifest_bytes(missing_cell)).contains("exactly the five"));

    let mut wrong_function = valid_manifest_dto();
    wrong_function.cells[0].function = CellFunction::ClockBufferA;
    assert!(input_error(&manifest_bytes(wrong_function)).contains("function"));

    let mut missing_include = valid_manifest_dto();
    missing_include.sources[0]
        .include_dependencies
        .push("missing.sp".into());
    assert!(input_error(&manifest_bytes(missing_include)).contains("missing include"));
}

#[test]
fn rejects_invalid_quantities_units_and_cell_variants() {
    let mut zero_voltage = valid_manifest_dto();
    zero_voltage.cells[0].supply_v = 0.0;
    assert!(input_error(&manifest_bytes(zero_voltage)).contains("operating point"));

    let mut out_of_range = valid_manifest_dto();
    out_of_range.cells[0].rise_slew_thresholds.high_fraction = 1.0;
    assert!(input_error(&manifest_bytes(out_of_range)).contains("below one"));

    let mut unit_mismatch = valid_manifest_dto();
    unit_mismatch.cells[0].units.time.original_unit = "ns".into();
    unit_mismatch.cells[0].units.time.si_scale = 1.0;
    assert!(input_error(&manifest_bytes(unit_mismatch)).contains("SI scale"));

    let wrong_variant = String::from_utf8(valid_manifest_bytes_for_test())
        .unwrap()
        .replacen("sky130_fd_sc_hd__inv_1", "sky130_fd_sc_hd__inv_2", 1);
    assert!(input_error(wrong_variant.as_bytes()).contains("unknown variant"));

    let nonfinite = String::from_utf8(valid_manifest_bytes_for_test())
        .unwrap()
        .replacen("\"supply_v\":1.8", "\"supply_v\":1e999", 1);
    assert!(input_error(nonfinite.as_bytes()).contains("invalid"));
}

#[test]
fn derives_non_liberty_units_without_invented_source_coordinates() {
    let manifest = manifest_value(valid_manifest_dto());
    for cell in manifest["cells"]
        .as_array()
        .expect("valid fixture has cell records")
    {
        let units = cell["units"]
            .as_object()
            .expect("valid fixture has unit evidence");
        assert!(!units.contains_key("temperature"));
        assert!(!units.contains_key("charge"));
        assert!(!units.contains_key("energy"));

        let coordinates = cell["metadata_coordinates"]
            .as_object()
            .expect("valid fixture has metadata coordinates");
        assert!(!coordinates.contains_key("temperature_unit"));
        assert!(!coordinates.contains_key("charge_unit"));
        assert!(!coordinates.contains_key("energy_unit"));
    }
    assert!(parse_inputs(&serde_json::to_vec(&manifest).unwrap()).is_ok());

    let mut invented = manifest;
    invented["cells"][0]["units"]
        .as_object_mut()
        .unwrap()
        .insert(
            "energy".into(),
            serde_json::json!({"original_unit":"j","si_scale":1.0}),
        );
    assert!(input_error(&serde_json::to_vec(&invented).unwrap()).contains("unknown field"));
}

#[test]
fn validates_the_complete_canonical_event_catalogue() {
    let manifest = parse_inputs(&valid_manifest_bytes_for_test()).unwrap();
    assert_eq!(manifest.events().len(), 84);

    let mut duplicate_id = valid_manifest_dto();
    duplicate_id.events[83].id = 0;
    assert!(input_error(&manifest_bytes(duplicate_id)).contains("repeat"));

    let mut wrong_identity = valid_manifest_dto();
    wrong_identity.events[0].cell = Cell::Nand2_1;
    assert!(input_error(&manifest_bytes(wrong_identity)).contains("canonical"));

    let mut wrong_state = valid_manifest_dto();
    wrong_state.events[0].before[0].bit = super::super::types::Bit::High;
    assert!(input_error(&manifest_bytes(wrong_state)).contains("canonical"));

    let mut wrong_order = valid_manifest_dto();
    wrong_order.events.swap(0, 1);
    assert!(input_error(&manifest_bytes(wrong_order)).contains("canonical"));

    let mut missing = valid_manifest_dto();
    missing.events.pop();
    assert!(input_error(&manifest_bytes(missing)).contains("exactly 84"));

    let mut extra = valid_manifest_dto();
    extra.events.push(extra.events[0].clone());
    assert!(input_error(&manifest_bytes(extra)).contains("exactly 84"));
}

#[test]
fn parse_failure_opens_no_source_files() {
    let json = String::from_utf8(valid_manifest_bytes_for_test()).unwrap();
    let duplicate = json.replacen("{", "{\"format_version\":1,", 1);
    let mut verifier = CountingVerifier::default();
    assert!(
        load_inputs_with_verifier(duplicate.as_bytes(), Path::new("unused"), &mut verifier)
            .is_err()
    );
    assert_eq!(verifier.opens, 0);
}

#[test]
fn verifies_hashes_include_closure_and_rejects_symlink_inputs() {
    let root = TestRoot::new("verify");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    let manifest = parse_inputs(&manifest_for_source_files(files.clone())).unwrap();
    verify_inputs(&manifest, root.path()).unwrap();

    let mut wrong_hash = valid_manifest_dto();
    apply_source_hashes(&mut wrong_hash, &files);
    wrong_hash.sources[0].sha256 = hash('0');
    let wrong_hash = parse_inputs(&manifest_bytes(wrong_hash)).unwrap();
    assert!(
        matches!(verify_inputs(&wrong_hash, root.path()), Err(Error::Input(message))
            if message.contains("sha256"))
    );

    let symlink_root = TestRoot::new("symlink");
    write_source_files(symlink_root.path(), &files);
    let real = symlink_root.path().join("real-cells.sp");
    fs::rename(symlink_root.path().join("cells.sp"), &real).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, symlink_root.path().join("cells.sp")).unwrap();
    #[cfg(unix)]
    assert!(
        matches!(verify_inputs(&manifest, symlink_root.path()), Err(Error::Input(message))
            if message.contains("symlink"))
    );
}

#[test]
fn rejects_missing_or_executable_source_includes() {
    let root = TestRoot::new("includes");
    let missing = standard_source_files("cells.sp", "missing.sp");
    write_source_files(root.path(), &missing);
    let missing_manifest = parse_inputs(&manifest_for_source_files(missing)).unwrap();
    assert!(
        matches!(verify_inputs(&missing_manifest, root.path()), Err(Error::Input(message))
            if message.contains("undeclared"))
    );

    let control_root = TestRoot::new("control");
    let mut control = standard_source_files("cells.sp", "models.sp");
    control[0].1 = b".control\necho forbidden\n.endc\n".to_vec();
    write_source_files(control_root.path(), &control);
    let control_manifest = parse_inputs(&manifest_for_source_files(control)).unwrap();
    assert!(
        matches!(verify_inputs(&control_manifest, control_root.path()), Err(Error::Input(message))
            if message.contains("control"))
    );
}

#[test]
fn review_rejects_unchecked_include_aliases() {
    for (name, directive) in [("inc", ".inc"), ("incpslt", ".incpslt")] {
        let root = TestRoot::new(&format!("unchecked-{name}"));
        let mut files = standard_source_files("cells.sp", "models.sp");
        files[1].1 = format!(".lib tt\n{directive} ../../outside.sp\n.endl tt\n").into_bytes();
        write_source_files(root.path(), &files);

        let mut dto = valid_manifest_dto();
        dto.sources[1].include_dependencies.clear();
        apply_source_hashes(&mut dto, &files);
        let manifest = parse_inputs(&manifest_bytes(dto)).unwrap();
        assert!(matches!(
            verify_inputs(&manifest, root.path()),
            Err(Error::Input(message)) if message.contains("unsupported include alias")
        ));
    }
}

#[test]
fn rejects_unsupported_source_include_syntax() {
    let root = TestRoot::new("unsupported-include");
    let mut files = standard_source_files("cells.sp", "models.sp");
    files[0].1 = String::from_utf8(files[0].1.clone())
        .unwrap()
        .replacen(".lib \"models.sp\"\n+ tt", ".include \"models.sp\" tt", 1)
        .into_bytes();
    write_source_files(root.path(), &files);
    let manifest = parse_inputs(&manifest_for_source_files(files)).unwrap();
    assert!(
        matches!(verify_inputs(&manifest, root.path()), Err(Error::Input(message))
            if message.contains("unsupported .include syntax"))
    );
}

#[test]
fn load_inputs_copies_unchanged_sources_to_a_private_snapshot_and_rechecks() {
    let root = TestRoot::new("snapshot");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    let manifest = load_inputs(&manifest_for_source_files(files.clone()), root.path()).unwrap();
    let snapshot = manifest.snapshot_root().expect("load creates a snapshot");
    assert_ne!(snapshot, root.path());
    assert_eq!(
        snapshot
            .parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str()),
        Some(".powerscope-cell-current-inputs")
    );
    assert_eq!(fs::read(snapshot.join("cells.sp")).unwrap(), files[0].1);
    verify_snapshot_inputs(&manifest).unwrap();
    fs::write(snapshot.join("cells.sp"), b"changed").unwrap();
    assert!(
        matches!(verify_snapshot_inputs(&manifest), Err(Error::Input(message))
            if message.contains("sha256"))
    );
}

#[test]
fn test_builds_remove_a_created_snapshot_after_its_last_manifest_copy() {
    let root = TestRoot::new("snapshot-test-cleanup");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    let manifest = load_inputs(&manifest_for_source_files(files), root.path()).unwrap();
    let snapshot = manifest.snapshot_root().unwrap().to_path_buf();
    let copy = manifest.clone();
    drop(manifest);
    assert!(snapshot.join("cells.sp").is_file());
    verify_snapshot_inputs(&copy).unwrap();
    drop(copy);
    assert!(!snapshot.exists());
    assert!(root.path().join(".powerscope-cell-current-inputs").is_dir());
    assert!(root.path().join("cells.sp").is_file());
}

#[test]
fn test_builds_keep_a_wrapped_existing_snapshot_root() {
    let root = TestRoot::new("snapshot-test-wrapped");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    drop(InputSnapshot::new(root.path().to_path_buf()));
    assert!(root.path().join("cells.sp").is_file());
}

#[cfg(unix)]
#[test]
fn rejects_snapshot_destination_redirection() {
    let root = TestRoot::new("snapshot-redirection");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    let redirected_to = TestRoot::new("snapshot-redirection-target");
    std::os::unix::fs::symlink(
        redirected_to.path(),
        root.path().join(".powerscope-cell-current-inputs"),
    )
    .unwrap();

    assert!(matches!(
        load_inputs(&manifest_for_source_files(files), root.path()),
        Err(Error::Input(message)) if message.contains("private input snapshot parent")
    ));
}

#[test]
fn accepts_internal_parent_include_paths_without_rewriting_source_bytes() {
    let root = TestRoot::new("internal-parent");
    let files = standard_source_files("cells/cells.sp", "../models.sp");
    write_source_files(root.path(), &files);
    let mut dto = valid_manifest_dto();
    dto.sources[0].relative_path = "cells/cells.sp".into();
    dto.sources[0].include_dependencies = vec!["models.sp".into()];
    for cell in &mut dto.cells {
        cell.metadata_coordinates.subcircuit.relative_path = "cells/cells.sp".into();
        cell.metadata_coordinates.port_order.relative_path = "cells/cells.sp".into();
    }
    apply_source_hashes(&mut dto, &files);
    let manifest = load_inputs(&manifest_bytes(dto), root.path()).unwrap();
    let snapshot = manifest.snapshot_root().unwrap();
    assert!(
        String::from_utf8(fs::read(snapshot.join("cells/cells.sp")).unwrap())
            .unwrap()
            .contains("../models.sp")
    );
}

#[test]
fn rejects_zero_or_overflowing_run_limits_and_out_of_bounds_coordinates() {
    let mut zero_limit = valid_manifest_dto();
    zero_limit.phase_limits.readiness.maximum_child_invocations = 0;
    assert!(input_error(&manifest_bytes(zero_limit)).contains("must be positive"));

    let mut wrong_phase_inventory = valid_manifest_dto();
    wrong_phase_inventory
        .phase_limits
        .calibration
        .maximum_child_invocations = 756;
    assert!(input_error(&manifest_bytes(wrong_phase_inventory)).contains("exact Task 2 inventory"));

    let mut overflowing_limit = valid_manifest_dto();
    overflowing_limit.phase_limits.readiness.per_stream_byte_cap = u64::MAX;
    overflowing_limit
        .phase_limits
        .readiness
        .maximum_child_invocations = 756;
    assert!(input_error(&manifest_bytes(overflowing_limit)).contains("product overflows"));

    let root = TestRoot::new("coordinate");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    let mut out_of_bounds = valid_manifest_dto();
    apply_source_hashes(&mut out_of_bounds, &files);
    out_of_bounds.cells[0]
        .metadata_coordinates
        .capacitance_unit
        .line = 1000;
    let manifest = parse_inputs(&manifest_bytes(out_of_bounds)).unwrap();
    assert!(
        matches!(verify_inputs(&manifest, root.path()), Err(Error::Input(message))
            if message.contains("beyond source"))
    );
}

#[test]
fn rejects_nonregular_sources_and_pinned_port_order_mismatches() {
    let root = TestRoot::new("nonregular");
    let files = standard_source_files("cells.sp", "models.sp");
    write_source_files(root.path(), &files);
    fs::remove_file(root.path().join("models.sp")).unwrap();
    fs::create_dir(root.path().join("models.sp")).unwrap();
    let manifest = parse_inputs(&manifest_for_source_files(files)).unwrap();
    assert!(
        matches!(verify_inputs(&manifest, root.path()), Err(Error::Input(message))
            if message.contains("not a regular file"))
    );

    let ports_root = TestRoot::new("ports");
    let mut ports = standard_source_files("cells.sp", "models.sp");
    let cells = String::from_utf8(ports[0].1.clone()).unwrap().replacen(
        "A VGND VNB VPB VPWR Y",
        "Y VGND VNB VPB VPWR A",
        1,
    );
    ports[0].1 = cells.into_bytes();
    write_source_files(ports_root.path(), &ports);
    let ports_manifest = parse_inputs(&manifest_for_source_files(ports)).unwrap();
    assert!(
        matches!(verify_inputs(&ports_manifest, ports_root.path()), Err(Error::Input(message))
            if message.contains("ports do not match"))
    );
}

#[test]
fn rejects_source_include_paths_that_escape_the_snapshot_root() {
    let root = TestRoot::new("escape");
    let files = standard_source_files("cells.sp", "../../escape.sp");
    write_source_files(root.path(), &files);
    let manifest = parse_inputs(&manifest_for_source_files(files)).unwrap();
    assert!(
        matches!(verify_inputs(&manifest, root.path()), Err(Error::Input(message))
            if message.contains("escapes the input snapshot root"))
    );
}

#[test]
fn portable_report_paths_reject_local_or_escaping_locations() {
    assert!(ReportPath::try_new("results/attempt.json".into()).is_ok());
    assert!(ReportPath::try_new("/tmp/attempt.json".into()).is_err());
    assert!(ReportPath::try_new("results/../attempt.json".into()).is_err());
    assert!(ReportPath::try_new("results/attempt\n.json".into()).is_err());
}

#[test]
fn portable_report_paths_reject_spice_metacharacters() {
    for character in [
        "\"", "'", "`", "$", "#", ";", ":", ",", "(", ")", "[", "]", "{", "}", "+", "=", "*", "?",
        " ", "\t", "é",
    ] {
        assert!(
            ReportPath::try_new(format!("results/attempt{character}.json")).is_err(),
            "report path with {character:?} was accepted"
        );
    }
    assert!(ReportPath::try_new("results/attempt-1.0.json".into()).is_ok());
}

#[test]
fn review_rejects_noncanonical_manifest_and_report_paths() {
    let mut dto = valid_manifest_dto();
    let mut canonical = dto.sources[1].clone();
    canonical.relative_path = "sub/model.sp".into();
    canonical.include_dependencies.clear();
    let mut alias = canonical.clone();
    alias.relative_path = "sub//model.sp".into();
    dto.sources.push(canonical);
    dto.sources.push(alias);
    assert!(matches!(
        parse_inputs(&manifest_bytes(dto)),
        Err(Error::Input(message)) if message.contains("canonical")
    ));
    assert!(ReportPath::try_new("results//attempt.json".into()).is_err());
}

#[test]
fn review_rejects_interior_dot_manifest_and_report_paths() {
    let mut dto = valid_manifest_dto();
    let mut canonical = dto.sources[1].clone();
    canonical.relative_path = "sub/model.sp".into();
    canonical.include_dependencies.clear();
    let mut alias = canonical.clone();
    alias.relative_path = "sub/./model.sp".into();
    dto.sources.push(canonical);
    dto.sources.push(alias);
    assert!(matches!(
        parse_inputs(&manifest_bytes(dto)),
        Err(Error::Input(message)) if message.contains("canonical")
    ));
    assert!(ReportPath::try_new("results/./attempt.json".into()).is_err());
}

#[test]
fn deck_facing_source_paths_reject_spice_metacharacters_at_input_validation() {
    for character in [
        "\"", "'", "`", "$", "#", ";", ":", ",", "(", ")", "[", "]", "{", "}", "+", "=", "*", "?",
        " ", "\t", "é",
    ] {
        let mut dto = valid_manifest_dto();
        let path = format!("models/tt{character}.sp");
        dto.sources[0].include_dependencies = vec![path.clone()];
        dto.sources[1].relative_path = path.clone();
        dto.include_recipe[0].relative_path = path;

        assert!(
            parse_inputs(&manifest_bytes(dto)).is_err(),
            "deck-facing source path with {character:?} was accepted"
        );
    }

    let mut safe = valid_manifest_dto();
    let path = "models/tt-model_1.0.sp".to_owned();
    safe.sources[0].include_dependencies = vec![path.clone()];
    safe.sources[1].relative_path = path.clone();
    safe.include_recipe[0].relative_path = path;
    assert!(parse_inputs(&manifest_bytes(safe)).is_ok());
}

#[test]
fn tt_section_rejects_spice_metacharacters_at_input_validation() {
    for section in [
        "tt\"", "tt'", "tt`", "tt$", "tt#", "tt;", "tt:", "tt,", "tt(", "tt)", "tt[", "tt]", "tt{",
        "tt}", "tt+", "tt=", "tt*", "tt?", "tt fast", "tt\tfast", "étt", "0tt", "tt.dot",
    ] {
        let mut dto = valid_manifest_dto();
        dto.tt_section = section.into();
        dto.include_recipe[0].section = Some(section.into());

        assert!(
            parse_inputs(&manifest_bytes(dto)).is_err(),
            "TT section {section:?} was accepted"
        );
    }

    let mut safe = valid_manifest_dto();
    safe.tt_section = "tt_47-fast".into();
    safe.include_recipe[0].section = Some("tt_47-fast".into());
    assert!(parse_inputs(&manifest_bytes(safe)).is_ok());
}

pub(crate) fn valid_manifest_bytes_for_test() -> Vec<u8> {
    manifest_bytes(valid_manifest_dto())
}

fn profile_value(inputs: &InputManifest) -> Value {
    let event_grids = inputs
        .events()
        .iter()
        .map(|event| {
            json!({
                "event_id": event.id().get(),
                "nominal_event_origin_s": 4.0e-9,
                "analysis_window": {"start_s": -2.0e-9, "end_s": 2.0e-9},
                "preparation_settle_s": 1.0e-10,
                "preparation_settling_window": {
                    "start_s": -1.5e-9,
                    "end_s": -1.0e-9
                },
                "time_grid_s": [-2.0e-9, 0.0, 2.0e-9]
            })
        })
        .collect::<Vec<_>>();
    let levels = (0..3)
        .map(|level| {
            json!({
                "level": level,
                "maximum_timestep_s": 1.0e-12 / (level as f64 + 1.0),
                "integration_method": "gear",
                "relative_tolerance": 1.0e-5,
                "absolute_tolerance_a": 1.0e-12,
                "control_agreement_current_a": 1.0e-6,
                "control_agreement_voltage_v": 1.0e-3
            })
        })
        .collect::<Vec<_>>();
    json!({
        "format_version": 1,
        "input_manifest_sha256": inputs.original_bytes_sha256().as_str(),
        "event_grids": event_grids,
        "levels": levels,
        "initial_control_recipe": {
            "state": "initial",
            "settling_window": {"start_s": -1.5e-9, "end_s": -1.0e-9},
            "require_fixed_inputs": true
        },
        "final_control_recipe": {
            "state": "final",
            "settling_window": {"start_s": 1.0e-9, "end_s": 1.5e-9},
            "require_fixed_inputs": true
        },
        "settling_limits": {
            "maximum_current_drift_a": 1.0e-6,
            "maximum_current_spread_a": 1.0e-6,
            "maximum_voltage_drift_v": 1.0e-3,
            "maximum_voltage_spread_v": 1.0e-3,
            "maximum_low_output_v": 0.2,
            "minimum_high_output_v": 1.6
        },
        "trace_limits": {"raw_byte_cap": 1048576, "maximum_samples": 10000},
        "signal_floors": {
            "noise_voltage_v": 1.0e-6,
            "current_floor_a": 1.0e-6,
            "charge_floor_c": 1.0e-15
        },
        "event_numerical_budgets": {
            "maximum_current_difference_a": 1.0e-6,
            "integrated_current_difference_c": 1.0e-15,
            "total_energy_difference_j": 1.0e-15,
            "resampling_current_difference_a": 1.0e-6
        },
        "control_numerical_budgets": {
            "max_current_difference_a": 1.0e-8,
            "integrated_current_difference_c": 1.0e-17,
            "total_energy_difference_j": 1.0e-17,
            "initial_endpoint_difference_a": 1.0e-8,
            "final_endpoint_difference_a": 1.0e-8
        },
        "provisional": true
    })
}

fn profile_bytes(inputs: &InputManifest) -> Vec<u8> {
    serde_json::to_vec(&profile_value(inputs)).expect("test profile serializes")
}

fn profile_error(bytes: &[u8], inputs: &InputManifest) -> String {
    match super::parse_profile(bytes, inputs).expect_err("test profile must be rejected") {
        Error::Input(message) => message,
        other => panic!("profile validation must return Error::Input, got {other:?}"),
    }
}

fn event_dto(event: &super::super::types::Event) -> dto::EventDto {
    dto::EventDto {
        id: event.id().get(),
        cell: event.cell(),
        changed: event.changed(),
        edge: event.edge(),
        before: event
            .before()
            .iter()
            .map(|(pin, bit)| dto::PinStateDto {
                pin: *pin,
                bit: *bit,
            })
            .collect(),
        q_before: event.q_before(),
    }
}

fn manifest_bytes(dto: dto::InputManifestDto) -> Vec<u8> {
    serde_json::to_vec(&dto).expect("test manifest serializes")
}

fn manifest_value(dto: dto::InputManifestDto) -> serde_json::Value {
    serde_json::to_value(dto).expect("test manifest becomes a JSON value")
}

fn input_error(bytes: &[u8]) -> String {
    match parse_inputs(bytes).expect_err("test manifest must be rejected") {
        Error::Input(message) => message,
        other => panic!("manifest validation must return Error::Input, got {other:?}"),
    }
}

#[derive(Default)]
struct CountingVerifier {
    opens: usize,
}

impl InputFileVerifier for CountingVerifier {
    fn read_regular_file(
        &mut self,
        _root: &Path,
        _relative_path: &RelativePath,
    ) -> Result<Vec<u8>> {
        self.opens += 1;
        Err(Error::input("counting verifier should not open a source"))
    }
}

fn valid_manifest_dto() -> dto::InputManifestDto {
    dto::InputManifestDto {
        format_version: 1,
        design_sha256: "7a076f803336e6d83fc5b029a0f49badce047ba5c65aba5c5b27d2790703749a".into(),
        calibration_grid: None,
        sources: vec![
            dto::SourceEntryDto {
                relative_path: "cells.sp".into(),
                sha256: hash('b'),
                upstream_url: "https://example.invalid/cells.sp".into(),
                upstream_commit: "synthetic-cells".into(),
                license: "Apache-2.0".into(),
                license_assumption: None,
                include_dependencies: vec!["models.sp".into()],
            },
            dto::SourceEntryDto {
                relative_path: "models.sp".into(),
                sha256: hash('c'),
                upstream_url: "https://example.invalid/models.sp".into(),
                upstream_commit: "synthetic-models".into(),
                license: "Apache-2.0".into(),
                license_assumption: None,
                include_dependencies: Vec::new(),
            },
            dto::SourceEntryDto {
                relative_path: "liberty.lib".into(),
                sha256: hash('d'),
                upstream_url: "https://example.invalid/liberty.lib".into(),
                upstream_commit: "synthetic-liberty".into(),
                license: "Apache-2.0".into(),
                license_assumption: None,
                include_dependencies: Vec::new(),
            },
        ],
        include_recipe: vec![dto::IncludeRecipeDto {
            relative_path: "models.sp".into(),
            directive: IncludeKind::Lib,
            section: Some("tt".into()),
        }],
        tt_section: "tt".into(),
        native_input_recipe: None,
        cells: [
            Cell::Inv1,
            Cell::Nand2_1,
            Cell::Mux2_2,
            Cell::Clkbuf16,
            Cell::Edfxtp1,
        ]
        .into_iter()
        .map(valid_cell)
        .collect(),
        ngspice: dto::NgspiceDto {
            executable_sha256: hash('e'),
            version: "47".into(),
            build: "synthetic".into(),
            compatibility_settings: vec![dto::CompatibilitySettingDto {
                key: "compatibility".into(),
                value: "all".into(),
            }],
        },
        adapter_required: false,
        approved_adapter_sha256: dto::AdapterSha256Dto {
            availability: dto::AdapterSha256Availability::Unavailable,
            sha256: None,
        },
        phase_limits: dto::PhaseLimitsDto {
            readiness: valid_run_limits(756),
            calibration: valid_run_limits(6_804),
            acceptance: valid_run_limits(3_024),
        },
        events: super::super::events::catalogue()
            .iter()
            .map(event_dto)
            .collect(),
        preparation_policy: dto::PreparationPolicyDto {
            one_input_change: true,
            stable_known_binary_inputs: true,
            storage_preparation: StoragePreparation::R2Section4,
        },
    }
}

fn valid_cell(cell: Cell) -> dto::CellMetadataDto {
    let (port_order, function) = match cell {
        Cell::Inv1 => (
            vec!["A", "VGND", "VNB", "VPB", "VPWR", "Y"],
            CellFunction::InverterNotA,
        ),
        Cell::Nand2_1 => (
            vec!["A", "B", "VGND", "VNB", "VPB", "VPWR", "Y"],
            CellFunction::Nand2NotAAndB,
        ),
        Cell::Mux2_2 => (
            vec!["A0", "A1", "S", "VGND", "VNB", "VPB", "VPWR", "X"],
            CellFunction::Mux2SelectA1WhenS,
        ),
        Cell::Clkbuf16 => (
            vec!["A", "VGND", "VNB", "VPB", "VPWR", "X"],
            CellFunction::ClockBufferA,
        ),
        Cell::Edfxtp1 => (
            vec!["CLK", "D", "DE", "VGND", "VNB", "VPB", "VPWR", "Q"],
            CellFunction::EnabledDffPosedgeClkWhenDe,
        ),
    };
    dto::CellMetadataDto {
        cell,
        subcircuit: cell.as_str().into(),
        port_order: port_order.into_iter().map(str::to_owned).collect(),
        function,
        metadata_coordinates: valid_metadata_coordinates(),
        supply_v: 1.8,
        temperature_c: 25.0,
        process: Process::Typical,
        units: valid_units(),
        rise_slew_thresholds: dto::SlewThresholdsDto {
            low_fraction: 0.2,
            high_fraction: 0.8,
        },
        fall_slew_thresholds: dto::SlewThresholdsDto {
            low_fraction: 0.2,
            high_fraction: 0.8,
        },
        legal_slew: dto::SlewRangeDto {
            minimum_s: 1e-12,
            maximum_s: 1e-9,
        },
        legal_load: dto::LoadRangeDto {
            minimum_f: 1e-15,
            maximum_f: 1e-12,
        },
    }
}

fn valid_metadata_coordinates() -> dto::MetadataCoordinatesDto {
    dto::MetadataCoordinatesDto {
        subcircuit: coordinate("cells.sp", 1),
        port_order: coordinate("cells.sp", 1),
        function: coordinate("liberty.lib", 1),
        supply_v: coordinate("liberty.lib", 2),
        temperature_c: coordinate("liberty.lib", 3),
        process: coordinate("liberty.lib", 4),
        time_unit: coordinate("liberty.lib", 5),
        current_unit: coordinate("liberty.lib", 6),
        voltage_unit: coordinate("liberty.lib", 7),
        capacitance_unit: coordinate("liberty.lib", 8),
        rise_slew_low_fraction: coordinate("liberty.lib", 9),
        rise_slew_high_fraction: coordinate("liberty.lib", 10),
        fall_slew_low_fraction: coordinate("liberty.lib", 11),
        fall_slew_high_fraction: coordinate("liberty.lib", 12),
        legal_slew_minimum_s: coordinate("liberty.lib", 13),
        legal_slew_maximum_s: coordinate("liberty.lib", 14),
        legal_load_minimum_f: coordinate("liberty.lib", 15),
        legal_load_maximum_f: coordinate("liberty.lib", 16),
    }
}

fn coordinate(relative_path: &str, line: u32) -> dto::SourceCoordinateDto {
    dto::SourceCoordinateDto {
        relative_path: relative_path.into(),
        line,
        column: 1,
    }
}

fn valid_units() -> dto::UnitsDto {
    dto::UnitsDto {
        time: unit("s", 1.0),
        current: unit("a", 1.0),
        voltage: unit("v", 1.0),
        capacitance: unit("f", 1.0),
    }
}

fn unit(original_unit: &str, si_scale: f64) -> dto::UnitEvidenceDto {
    dto::UnitEvidenceDto {
        original_unit: original_unit.into(),
        si_scale,
    }
}

fn valid_run_limits(maximum_child_invocations: u64) -> dto::RunLimitsDto {
    dto::RunLimitsDto {
        per_child_wall_timeout_s: 1,
        total_attempt_wall_timeout_s: 2,
        term_grace_s: 1,
        post_kill_reap_s: 1,
        per_stream_byte_cap: 1024,
        raw_byte_cap: 2048,
        maximum_samples: 16,
        artifact_byte_cap: 4096,
        attempt_byte_cap: 8192,
        maximum_child_invocations,
    }
}

fn hash(character: char) -> String {
    std::iter::repeat_n(character, 64).collect()
}

fn standard_source_files(cells_path: &str, include_path: &str) -> Vec<(String, Vec<u8>)> {
    let mut cells = format!(".lib \"{include_path}\"\n+ tt\n");
    for cell in [
        Cell::Inv1,
        Cell::Nand2_1,
        Cell::Mux2_2,
        Cell::Clkbuf16,
        Cell::Edfxtp1,
    ] {
        let metadata = valid_cell(cell);
        cells.push_str(&format!(
            ".subckt {} {}\n.ends {}\n",
            metadata.subcircuit,
            metadata.port_order.join(" "),
            metadata.subcircuit
        ));
    }
    let liberty = (1..=24)
        .map(|line| format!("synthetic liberty line {line}\n"))
        .collect::<String>()
        .into_bytes();
    vec![
        (cells_path.into(), cells.into_bytes()),
        (
            "models.sp".into(),
            b".lib tt\n* synthetic TT model\n.endl tt\n".to_vec(),
        ),
        ("liberty.lib".into(), liberty),
    ]
}

fn manifest_for_source_files(files: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut dto = valid_manifest_dto();
    apply_source_hashes(&mut dto, &files);
    manifest_bytes(dto)
}

fn apply_source_hashes(dto: &mut dto::InputManifestDto, files: &[(String, Vec<u8>)]) {
    for source in &mut dto.sources {
        let bytes = files
            .iter()
            .find(|(path, _)| path == &source.relative_path)
            .map(|(_, bytes)| bytes)
            .expect("test source exists");
        source.sha256 = sha256(bytes);
    }
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn source_model_cards(text: &str) -> Vec<(&str, &str)> {
    text.split(".model ")
        .skip(1)
        .filter_map(|card| {
            let name = card.split_whitespace().next()?;
            Some((name, card))
        })
        .collect()
}

fn source_model_parameter(card: &str, parameter: &str) -> f64 {
    let tokens = card.split_whitespace().collect::<Vec<_>>();
    let value = tokens
        .windows(3)
        .find_map(|window| (window[0] == parameter && window[1] == "=").then_some(window[2]))
        .unwrap_or_else(|| panic!("pinned model card contains {parameter}"));
    value
        .parse::<f64>()
        .unwrap_or_else(|error| panic!("parse pinned model {parameter}={value}: {error}"))
}

fn write_source_files(root: &Path, files: &[(String, Vec<u8>)]) {
    for (relative_path, bytes) in files {
        let path = root.join(relative_path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

fn write_r3_governance_fixture(root: &Path) {
    let source_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for relative_path in [
        "fixtures/cell-current/native-readiness-r3-approval.json",
        "docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md",
        "docs/superpowers/specs/2026-08-29-cell-current-native-recipe.md",
        "docs/benchmarks/results/2026-08-29-cell-current-native-recipe-approval.md",
        "fixtures/cell-current/input-manifest-r2.json",
        "fixtures/cell-current/reference-profile-r2-provisional.json",
    ] {
        let destination = root.join(relative_path);
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        fs::copy(source_root.join(relative_path), destination)
            .expect("copy a fixed R3 governance fixture into the temporary root");
    }
    write_r3_release_anchor_fixture(root);
    #[cfg(unix)]
    {
        let _ = write_r3_native_tool_fixture(root);
    }
}

#[cfg(unix)]
const TEST_NATIVE_LAUNCHER_PAYLOAD: &str = "../Cellar/ngspice/47/bin/ngspice";

#[cfg(unix)]
fn fixed_length_native_launcher_payload(prefix: &[u8]) -> Vec<u8> {
    assert!(
        prefix.len() <= super::R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len(),
        "the synthetic unsafe payload prefix leaves room for deterministic padding"
    );
    let mut payload = prefix.to_vec();
    payload.resize(super::R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len(), b'x');
    payload
}

#[cfg(unix)]
struct TestNativeToolFixture {
    launcher: PathBuf,
    target: PathBuf,
    bytes: Vec<u8>,
    target_sha256: FixedSha256,
}

#[cfg(unix)]
fn write_r3_native_tool_fixture(root: &Path) -> TestNativeToolFixture {
    use std::os::unix::fs::symlink;

    let launcher = root.join("homebrew/bin/ngspice");
    let target = root.join("homebrew/Cellar/ngspice/47/bin/ngspice");
    let bytes = (0..super::R3_NATIVE_TOOL_STREAM_BUFFER_BYTES + 17)
        .map(|index| (index % 251) as u8)
        .collect::<Vec<_>>();
    fs::create_dir_all(launcher.parent().expect("fake launcher has a parent"))
        .expect("create fake launcher parent");
    fs::create_dir_all(target.parent().expect("fake target has a parent"))
        .expect("create fake target parent");
    fs::write(&target, &bytes).expect("write fake native target bytes");
    set_test_native_target_mode(&target, 0o555);
    symlink(TEST_NATIVE_LAUNCHER_PAYLOAD, &launcher).expect("write fake native launcher symlink");
    let target_sha256 = FixedSha256::try_new(sha256(&bytes), "test-only R3 native target SHA-256")
        .expect("fake target SHA-256 is lowercase hexadecimal");
    TestNativeToolFixture {
        launcher,
        target,
        bytes,
        target_sha256,
    }
}

#[cfg(unix)]
fn retain_r3_native_tool_fixture(
    fixture: &TestNativeToolFixture,
) -> super::R3NativeToolLauncherTarget {
    retain_r3_native_tool_fixture_result(fixture)
        .expect("the unchanged fake R3 native launcher/target binding retains")
}

#[cfg(unix)]
fn retain_r3_native_tool_fixture_result(
    fixture: &TestNativeToolFixture,
) -> Result<super::R3NativeToolLauncherTarget> {
    let expectation = super::R3NativeToolExpectation::for_test(
        fixture.launcher.clone(),
        fixture.target.clone(),
        fixture.bytes.len() as u64,
        fixture.target_sha256.clone(),
    )?;
    super::R3NativeToolLauncherTarget::retain(expectation)
}

#[cfg(unix)]
fn set_test_native_target_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .expect("inspect fake native target permissions")
        .permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions).expect("set fake native target permissions");
}

#[cfg(unix)]
fn assert_r3_native_tool_descriptors_are_cloexec(retained: &super::R3NativeToolLauncherTarget) {
    use std::os::unix::io::AsRawFd;

    for descriptor in [
        &retained.launcher_parent.directory,
        &retained.target_parent.directory,
        &retained.target_file,
    ] {
        let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0, "read retained native descriptor flags");
        assert_ne!(
            flags & libc::FD_CLOEXEC,
            0,
            "every retained native-related descriptor has FD_CLOEXEC"
        );
    }
}

fn r3_release_executable(root: &Path) -> PathBuf {
    root.join("target/release/cell_current")
}

fn write_r3_release_anchor_fixture(root: &Path) {
    let executable = r3_release_executable(root);
    fs::create_dir_all(executable.parent().unwrap())
        .expect("create the fake exact release-executable directory");
    fs::write(&executable, b"synthetic r3 release executable")
        .expect("write the fake exact release executable");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mut permissions = fs::metadata(&executable)
            .expect("inspect fake exact release executable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&executable, permissions)
            .expect("mark fake exact release executable executable");
    }
    fs::create_dir_all(root.join(".git")).expect("create the fake normal .git directory");
}

#[cfg(unix)]
struct TestR3GitHistoryFixture {
    common_git: PathBuf,
    worktree_git: PathBuf,
    release_executable: PathBuf,
    worktree_marker: PathBuf,
    index: PathBuf,
    unrelated_ref: PathBuf,
    anchor: super::R3RepositoryAnchor,
}

#[cfg(unix)]
#[derive(Debug, PartialEq, Eq)]
struct TestR3GitHistoryFixtureState {
    release_executable: Vec<u8>,
    worktree_marker: Vec<u8>,
    index: Vec<u8>,
    unrelated_ref: Vec<u8>,
}

#[cfg(unix)]
#[derive(Debug, PartialEq, Eq)]
enum TestR3GitHistoryObjectState {
    Regular {
        bytes: Vec<u8>,
        device: u64,
        inode: u64,
        mode: u32,
    },
    Directory {
        entries: Vec<Vec<u8>>,
        device: u64,
        inode: u64,
        mode: u32,
    },
    Symlink {
        target: Vec<u8>,
        device: u64,
        inode: u64,
        mode: u32,
    },
    Fifo {
        device: u64,
        inode: u64,
        mode: u32,
    },
}

#[cfg(unix)]
fn test_r3_git_history_object_state(path: &Path) -> TestR3GitHistoryObjectState {
    use std::os::unix::{
        ffi::OsStrExt,
        fs::{FileTypeExt, MetadataExt},
    };

    let metadata = fs::symlink_metadata(path)
        .unwrap_or_else(|error| panic!("inspect fake hostile Git metadata {path:?}: {error}"));
    let device = metadata.dev();
    let inode = metadata.ino();
    let mode = metadata.mode();
    if metadata.file_type().is_file() {
        return TestR3GitHistoryObjectState::Regular {
            bytes: fs::read(path)
                .unwrap_or_else(|error| panic!("read fake hostile Git file {path:?}: {error}")),
            device,
            inode,
            mode,
        };
    }
    if metadata.file_type().is_dir() {
        let mut entries = fs::read_dir(path)
            .unwrap_or_else(|error| {
                panic!("enumerate fake hostile Git directory {path:?}: {error}")
            })
            .map(|entry| {
                entry
                    .unwrap_or_else(|error| {
                        panic!("read fake hostile Git directory entry {path:?}: {error}")
                    })
                    .file_name()
                    .as_bytes()
                    .to_vec()
            })
            .collect::<Vec<_>>();
        entries.sort();
        return TestR3GitHistoryObjectState::Directory {
            entries,
            device,
            inode,
            mode,
        };
    }
    if metadata.file_type().is_symlink() {
        return TestR3GitHistoryObjectState::Symlink {
            target: fs::read_link(path)
                .unwrap_or_else(|error| panic!("read fake hostile Git symlink {path:?}: {error}"))
                .as_os_str()
                .as_bytes()
                .to_vec(),
            device,
            inode,
            mode,
        };
    }
    if metadata.file_type().is_fifo() {
        return TestR3GitHistoryObjectState::Fifo {
            device,
            inode,
            mode,
        };
    }
    panic!("unexpected fake hostile Git metadata type at {path:?}");
}

#[cfg(unix)]
impl TestR3GitHistoryFixture {
    fn preserved_state(&self) -> TestR3GitHistoryFixtureState {
        TestR3GitHistoryFixtureState {
            release_executable: fs::read(&self.release_executable)
                .expect("read the untouched fake release executable"),
            worktree_marker: fs::read(&self.worktree_marker)
                .expect("read the untouched fake worktree marker"),
            index: fs::read(&self.index).expect("read the untouched fake Git index"),
            unrelated_ref: fs::read(&self.unrelated_ref)
                .expect("read the untouched unrelated Git ref"),
        }
    }
}

#[cfg(unix)]
fn write_r3_git_history_fixture(root: &Path, linked: bool) -> TestR3GitHistoryFixture {
    write_r3_release_anchor_fixture(root);
    let (worktree_git, common_git) = if linked {
        let worktree_git = root.join("git-layout/worktrees/linked");
        let common_git = root.join("git-layout/common");
        fs::remove_dir_all(root.join(".git"))
            .expect("replace the normal fake .git directory with a linked-worktree pointer");
        fs::create_dir_all(&worktree_git).expect("create the fake linked worktree Git directory");
        fs::create_dir_all(&common_git).expect("create the fake linked common Git directory");
        fs::write(
            root.join(".git"),
            format!("gitdir: {}\n", worktree_git.display()),
        )
        .expect("write the fake absolute linked-worktree pointer");
        fs::write(
            worktree_git.join("commondir"),
            format!("{}\n", common_git.display()),
        )
        .expect("write the fake absolute linked-worktree common-directory pointer");
        (worktree_git, common_git)
    } else {
        let git = root.join(".git");
        (git.clone(), git)
    };
    let release_executable = r3_release_executable(root);
    let worktree_marker = root.join("synthetic-worktree-marker");
    let index = worktree_git.join("index");
    let unrelated_ref = common_git.join("refs/heads/main");
    fs::write(&worktree_marker, b"synthetic worktree\n")
        .expect("write the fake unchanged worktree marker");
    fs::write(&index, b"synthetic index\n").expect("write the fake unchanged Git index");
    fs::create_dir_all(
        unrelated_ref
            .parent()
            .expect("the fake unrelated ref has a parent"),
    )
    .expect("create the fake unrelated ref parent");
    fs::write(&unrelated_ref, b"synthetic unrelated ref\n").expect("write the fake unrelated ref");
    let anchor = super::resolve_r3_repository_anchor_for_test(&release_executable)
        .expect("the fake release and Git layout resolve before history validation");
    TestR3GitHistoryFixture {
        common_git,
        worktree_git,
        release_executable,
        worktree_marker,
        index,
        unrelated_ref,
        anchor,
    }
}

#[cfg(unix)]
fn assert_r3_git_history_metadata_refusal_preserves_fixture(fixture: &TestR3GitHistoryFixture) {
    let before = fixture.preserved_state();
    let refusal = super::validate_r3_git_history_metadata(&fixture.anchor)
        .expect_err("hostile Git history metadata must refuse before any later admission work");
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHistoryRewriteMetadata,
        "every private Git-history validator failure carries the exact reviewed refusal code"
    );
    assert_eq!(
            fixture.preserved_state(),
            before,
            "the process-free history-metadata validator never changes release, ref, index, or worktree bytes"
        );
}

#[cfg(unix)]
fn r3_git_invocation_contract_for_test(root: &Path) -> super::R3GitAdmissionInvocationContract {
    let history = write_r3_git_history_fixture(root, false);
    let environment_root = root.join("scratch/cell-current/readiness-2-git-environment");
    let hooks_root = root.join("scratch/cell-current/readiness-2-git-hooks");
    let home = environment_root.join("home");
    let xdg_config_home = environment_root.join("xdg-config-home");
    fs::create_dir_all(&hooks_root).expect("create the fake descriptor-owned hooks root");
    fs::create_dir_all(&home).expect("create the fake descriptor-owned HOME root");
    fs::create_dir_all(&xdg_config_home).expect("create the fake descriptor-owned XDG config root");
    fs::write(environment_root.join("gitconfig"), b"")
        .expect("create the fake zero-byte Git config file");

    let hooks = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &hooks_root,
        "test-only R3 Git hooks root",
    )
    .expect("open the fake hooks root through a retained descriptor");
    let home = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &home,
        "test-only R3 Git HOME root",
    )
    .expect("open the fake HOME root through a retained descriptor");
    let xdg_config_home = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &xdg_config_home,
        "test-only R3 Git XDG config root",
    )
    .expect("open the fake XDG root through a retained descriptor");
    let environment = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &environment_root,
        "test-only R3 Git environment root",
    )
    .expect("open the fake Git environment root through a retained descriptor");
    let bindings = super::R3GitInvocationPathBindings::retain(
        &history.anchor,
        &hooks,
        &home,
        &xdg_config_home,
        &environment,
    )
    .expect("retain every fake descriptor-derived Git path");
    super::R3GitAdmissionInvocationContract::from_validated(
        bindings,
        r3_git_admission_derived_values_for_test(),
    )
    .expect("build the closed fake-only R3 Git invocation contract")
}

#[cfg(unix)]
fn r3_git_admission_derived_values_for_test() -> super::R3GitAdmissionDerivedValues {
    let scope = super::R3GitScopeSha256::from_validated(
        FixedSha256::try_new("a".repeat(64), "test-only R3 scope SHA-256")
            .expect("the synthetic scope digest is valid"),
    );
    let h = super::R3GitCommitOid::try_new(
        "0123456789012345678901234567890123456789".to_owned(),
        "test-only H",
    )
    .expect("the synthetic H commit OID is valid");
    let g = super::R3GitCommitOid::try_new(
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd".to_owned(),
        "test-only G",
    )
    .expect("the synthetic G commit OID is valid");
    let oid = |value: &str, label: &str| {
        super::R3GitVerifiedDirectBlobOid::from_validated_direct_ref(
            GitBlobOidSha1::try_new(value.to_owned(), label)
                .expect("the synthetic direct-ref blob OID is valid"),
        )
    };
    let direct_blobs = super::R3GitValidatedDirectBlobOids {
        review_material: oid("1111111111111111111111111111111111111111", "review blob"),
        precommit_review: oid("2222222222222222222222222222222222222222", "precommit blob"),
        clean_confirmation: oid(
            "3333333333333333333333333333333333333333",
            "confirmation blob",
        ),
        issue_observation: oid("4444444444444444444444444444444444444444", "issue blob"),
    };
    super::R3GitAdmissionDerivedValues::new(scope, h, g, direct_blobs)
}

#[cfg(unix)]
fn r3_git_synthetic_success() -> super::R3GitSyntheticOutcome {
    super::R3GitSyntheticOutcome::Success(super::R3GitSyntheticResult {
        stdout: Vec::new(),
        stderr: Vec::new(),
        framing: Vec::new(),
    })
}

#[cfg(unix)]
// Builds a process-free captured Git result for the strict output parser tests.
fn r3_git_captured_result(status: i32, stdout: &[u8]) -> super::R3GitCapturedResult {
    super::R3GitCapturedResult {
        process_state: super::R3GitProcessState::Exited(status),
        stdout: stdout.to_vec(),
        stderr: Vec::new(),
        framing: Vec::new(),
    }
}

#[cfg(unix)]
// Builds one exact synthetic ls-tree record without launching a process.
fn r3_git_tree_record_for_test(
    mode: &str,
    object_type: &str,
    object: &str,
    path: &[u8],
) -> Vec<u8> {
    let mut record = format!("{mode} {object_type} {object}\t").into_bytes();
    record.extend_from_slice(path);
    record.push(0);
    record
}

#[cfg(unix)]
// Builds one exact cat-file batch object while preserving arbitrary body bytes.
fn r3_git_batch_record_for_test(object: &str, body: &[u8]) -> Vec<u8> {
    let mut record = format!("{object} blob {}\n", body.len()).into_bytes();
    record.extend_from_slice(body);
    record.push(b'\n');
    record
}

#[cfg(unix)]
// Builds the exact successful result stream for all thirteen fake admission ordinals.
fn r3_git_successful_admission_results_for_test(
    contract: &super::R3GitAdmissionInvocationContract,
) -> Vec<super::R3GitCapturedResult> {
    let head = "0123456789012345678901234567890123456789";
    let parent = "abcdefabcdefabcdefabcdefabcdefabcdefabcd";
    let tree = concat!(
        "100644 blob 1111111111111111111111111111111111111111\tCargo.toml\0",
        "100755 blob 2222222222222222222222222222222222222222\tsrc/tool.rs\0",
    );
    let direct_ref = |invocation: &super::R3GitInvocationPlan, object: &str| {
        let reference = invocation
            .derived_ref()
            .expect("the synthetic R invocation has its exact derived ref");
        r3_git_captured_result(
            0,
            &format!("{}\0blob\0{object}\0\0\n", reference.as_str()).into_bytes(),
        )
    };
    let precommit =
        r3_git_batch_record_for_test("2222222222222222222222222222222222222222", b"precommit");
    let mut external = Vec::new();
    for (object, body) in [
        (
            "4444444444444444444444444444444444444444",
            b"issue".as_slice(),
        ),
        (
            "3333333333333333333333333333333333333333",
            b"clean".as_slice(),
        ),
        (
            "1111111111111111111111111111111111111111",
            b"review".as_slice(),
        ),
    ] {
        external.extend_from_slice(&r3_git_batch_record_for_test(object, body));
    }
    vec![
        r3_git_captured_result(0, b"git version 2.50.1 (Apple Git-155)\n"),
        r3_git_captured_result(0, b"sha1\n"),
        r3_git_captured_result(0, format!("{head}\n").as_bytes()),
        r3_git_captured_result(0, format!("{head} {parent}\n").as_bytes()),
        r3_git_captured_result(0, tree.as_bytes()),
        direct_ref(
            &contract.invocations[5],
            "1111111111111111111111111111111111111111",
        ),
        direct_ref(
            &contract.invocations[6],
            "2222222222222222222222222222222222222222",
        ),
        direct_ref(
            &contract.invocations[7],
            "3333333333333333333333333333333333333333",
        ),
        direct_ref(
            &contract.invocations[8],
            "4444444444444444444444444444444444444444",
        ),
        r3_git_captured_result(0, &precommit),
        r3_git_captured_result(0, &external),
        r3_git_captured_result(0, tree.as_bytes()),
        r3_git_captured_result(0, b""),
    ]
}

#[cfg(unix)]
// Extracts the stable refusal code so the precedence tests stay focused on classification.
fn r3_git_output_refusal_code(
    invocation: &super::R3GitInvocationPlan,
    result: super::R3GitCapturedResult,
    expected_head: Option<&super::R3GitCommitOid>,
) -> R3ReadinessFailureCode {
    super::parse_r3_git_exact_output(invocation, &result, expected_head)
        .expect_err("the synthetic Git output must be refused")
        .code
}

#[cfg(unix)]
fn r3_git_advance_fake_executor(
    executor: &mut super::R3GitFakeExecutor,
    contract: &super::R3GitAdmissionInvocationContract,
    count: usize,
) {
    for invocation in contract.invocations.iter().take(count) {
        executor
            .run(invocation, r3_git_synthetic_success())
            .expect("advance the fake executor through a canonical Git ordinal");
    }
}

#[cfg(unix)]
// Writes one disposable executable and returns its exact reviewed-style identity.
fn r3_git_write_fake_tool(path: &Path, bytes: &[u8]) -> (u32, u64, FixedSha256) {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    fs::write(path, bytes).expect("write the disposable fake Git executable");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .expect("set the disposable fake Git executable mode");
    let metadata = fs::symlink_metadata(path).expect("inspect the disposable fake Git tool");
    (
        metadata.mode(),
        metadata.len(),
        FixedSha256::try_new(format!("{:x}", Sha256::digest(bytes)), "fake Git SHA-256")
            .expect("the disposable fake Git digest is valid"),
    )
}

#[cfg(unix)]
// Builds a test-only expectation from two disposable absolute tool paths.
fn r3_git_fake_tool_expectation(
    dispatcher_path: &Path,
    executor_path: &Path,
) -> super::R3GitToolExpectation {
    r3_git_fake_tool_expectation_with_executor(
        dispatcher_path,
        executor_path,
        b"#!/bin/sh\nprintf 'git version 2.50.1 (Apple Git-155)\\n'\n",
    )
}

#[cfg(unix)]
// Builds a test-only tool expectation with caller-selected disposable script bytes.
fn r3_git_fake_tool_expectation_with_executor(
    dispatcher_path: &Path,
    executor_path: &Path,
    executor_bytes: &[u8],
) -> super::R3GitToolExpectation {
    let (dispatcher_mode, dispatcher_byte_len, dispatcher_sha256) = r3_git_write_fake_tool(
        dispatcher_path,
        b"#!/bin/sh\nprintf 'dispatcher must not run\\n'\n",
    );
    let (executor_mode, executor_byte_len, executor_sha256) =
        r3_git_write_fake_tool(executor_path, executor_bytes);
    super::R3GitToolExpectation {
        dispatcher_path: dispatcher_path.to_path_buf(),
        dispatcher_mode,
        dispatcher_byte_len,
        dispatcher_sha256,
        executor_path: executor_path.to_path_buf(),
        executor_mode,
        executor_byte_len,
        executor_sha256,
    }
}

#[cfg(unix)]
// Returns the stable closed code from a fake Git-tool identity refusal.
fn r3_git_tool_refusal_code(expectation: &super::R3GitToolExpectation) -> R3ReadinessFailureCode {
    super::R3GitToolBinding::retain(expectation)
        .expect_err("the hostile fake Git-tool identity must be refused")
        .code
}

#[cfg(unix)]
#[test]
// Retains and rechecks both exact fake Git identities without launching either file.
fn r3_git_tool_identity_binding_accepts_exact_disposable_files() {
    let root = TestRoot::new("r3-git-tool-identity-success");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let expectation = r3_git_fake_tool_expectation(&dispatcher, &executor);
    let mut binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain both exact disposable Git-tool identities");

    binding
        .recheck()
        .expect("held and freshly reopened fake Git tools keep exact identities");
    assert_eq!(binding.process_launch_count(), 0);
}

#[cfg(unix)]
#[test]
// Maps relative paths, symlinks, and nonregular leaves to the one closed identity code.
fn r3_git_tool_identity_binding_rejects_path_type_and_symlink_mismatches() {
    use std::os::unix::fs::symlink;

    let root = TestRoot::new("r3-git-tool-identity-path-type");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let expectation = r3_git_fake_tool_expectation(&dispatcher, &executor);

    let mut relative = expectation.clone();
    relative.dispatcher_path = PathBuf::from("relative-dispatcher");
    assert_eq!(
        r3_git_tool_refusal_code(&relative),
        R3ReadinessFailureCode::GitExecutableIdentityMismatch
    );

    let symlink_root = TestRoot::new("r3-git-tool-identity-symlink");
    let symlink_dispatcher = symlink_root.path().join("dispatcher");
    let symlink_executor = symlink_root.path().join("executor");
    let symlink_expectation = r3_git_fake_tool_expectation(&symlink_dispatcher, &symlink_executor);
    fs::remove_file(&symlink_dispatcher).expect("remove the fake dispatcher leaf");
    symlink(&symlink_executor, &symlink_dispatcher)
        .expect("replace the fake dispatcher with a symlink");
    assert_eq!(
        r3_git_tool_refusal_code(&symlink_expectation),
        R3ReadinessFailureCode::GitExecutableIdentityMismatch
    );

    let directory_root = TestRoot::new("r3-git-tool-identity-directory");
    let directory_dispatcher = directory_root.path().join("dispatcher");
    let directory_executor = directory_root.path().join("executor");
    let directory_expectation =
        r3_git_fake_tool_expectation(&directory_dispatcher, &directory_executor);
    fs::remove_file(&directory_executor).expect("remove the fake executor leaf");
    fs::create_dir(&directory_executor).expect("replace the fake executor with a directory");
    assert_eq!(
        r3_git_tool_refusal_code(&directory_expectation),
        R3ReadinessFailureCode::GitExecutableIdentityMismatch
    );
}

#[cfg(unix)]
#[test]
// Rejects wrong mode, truncation, extension, and same-length digest changes.
fn r3_git_tool_identity_binding_rejects_mode_length_and_hash_mismatches() {
    use std::os::unix::fs::PermissionsExt;

    for hostile in ["mode", "truncation", "extension", "hash"] {
        let root = TestRoot::new("r3-git-tool-identity-content");
        let dispatcher = root.path().join("dispatcher");
        let executor = root.path().join("executor");
        let expectation = r3_git_fake_tool_expectation(&dispatcher, &executor);
        match hostile {
            "mode" => fs::set_permissions(&executor, fs::Permissions::from_mode(0o700))
                .expect("change the fake executor mode"),
            "truncation" => {
                let mut bytes = fs::read(&executor).expect("read the fake executor");
                bytes.pop();
                fs::write(&executor, bytes).expect("truncate the fake executor");
            }
            "extension" => {
                let mut bytes = fs::read(&executor).expect("read the fake executor");
                bytes.push(b'x');
                fs::write(&executor, bytes).expect("extend the fake executor");
            }
            "hash" => {
                let mut bytes = fs::read(&executor).expect("read the fake executor");
                let index = bytes.len() - 2;
                bytes[index] ^= 1;
                fs::write(&executor, bytes).expect("change the fake executor digest");
            }
            _ => unreachable!("the fixed hostile identity case is known"),
        }
        assert_eq!(
            r3_git_tool_refusal_code(&expectation),
            R3ReadinessFailureCode::GitExecutableIdentityMismatch,
            "{hostile} must use the exact closed Git identity refusal",
        );
    }
}

#[cfg(unix)]
#[test]
// Detects equal-byte path replacement and cleared close-on-exec retained state.
fn r3_git_tool_identity_binding_recheck_rejects_replacement_and_cloexec_loss() {
    use std::os::unix::io::AsRawFd;

    let replacement_root = TestRoot::new("r3-git-tool-identity-replacement");
    let dispatcher = replacement_root.path().join("dispatcher");
    let executor = replacement_root.path().join("executor");
    let expectation = r3_git_fake_tool_expectation(&dispatcher, &executor);
    let mut binding =
        super::R3GitToolBinding::retain(&expectation).expect("retain the original fake Git tools");
    let replacement = replacement_root.path().join("replacement");
    let executor_bytes = fs::read(&executor).expect("read the original fake executor");
    r3_git_write_fake_tool(&replacement, &executor_bytes);
    fs::rename(&replacement, &executor).expect("replace the fake executor at equal bytes");
    assert_eq!(
        binding.recheck().expect_err("replacement must fail").code,
        R3ReadinessFailureCode::GitExecutableIdentityMismatch
    );

    let cloexec_root = TestRoot::new("r3-git-tool-identity-cloexec");
    let dispatcher = cloexec_root.path().join("dispatcher");
    let executor = cloexec_root.path().join("executor");
    let expectation = r3_git_fake_tool_expectation(&dispatcher, &executor);
    let mut binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain fake Git tools before clearing FD_CLOEXEC");
    let fd = binding.executor.file.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    assert!(flags >= 0);
    assert_eq!(
        unsafe { libc::fcntl(fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC) },
        0
    );
    assert_eq!(
        binding
            .recheck()
            .expect_err("cleared FD_CLOEXEC must fail")
            .code,
        R3ReadinessFailureCode::GitExecutableIdentityMismatch
    );
}

#[cfg(unix)]
#[test]
// Launches only the disposable direct executor and returns bounded captured bytes.
fn r3_git_bounded_adapter_runs_only_the_fake_direct_executor() {
    let _process_test_guard = r3_git_process_test_guard();
    let root = TestRoot::new("r3-git-bounded-adapter");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let expectation = r3_git_fake_tool_expectation(&dispatcher, &executor);
    let mut contract = r3_git_invocation_contract_for_test(root.path());
    contract.tool = expectation.clone();
    let binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain both disposable fake Git tools");
    let mut adapter = super::R3GitBoundedProcessAdapter::new(binding);

    let captured = adapter
        .run(&contract, &contract.invocations[0])
        .expect("the bounded adapter runs the disposable executor");
    assert_eq!(captured.process_state, super::R3GitProcessState::Exited(0));
    assert_eq!(captured.stdout, b"git version 2.50.1 (Apple Git-155)\n");
    assert!(captured.stderr.is_empty());
    assert!(captured.framing.is_empty());
    assert_eq!(adapter.process_launch_count(), 1);
    assert!(matches!(
        super::parse_r3_git_exact_output(&contract.invocations[0], &captured, None),
        Ok(super::R3GitParsedOutput::Version)
    ));
}

#[cfg(unix)]
#[test]
// Sends the exact B1 request, closes stdin, and parses the complete raw response.
fn r3_git_bounded_adapter_writes_exact_b1_stdin_and_closes_it() {
    let _process_test_guard = r3_git_process_test_guard();
    let root = TestRoot::new("r3-git-bounded-adapter-b1");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let script = b"#!/bin/sh\nIFS= read -r first || exit 91\n[ \"$first\" = \"2222222222222222222222222222222222222222\" ] || exit 92\nif IFS= read -r extra; then exit 93; fi\nprintf '%s blob 1\\nx\\n' \"$first\"\n";
    let expectation = r3_git_fake_tool_expectation_with_executor(&dispatcher, &executor, script);
    let mut contract = r3_git_invocation_contract_for_test(root.path());
    contract.tool = expectation.clone();
    let binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain the disposable B1 fake executable");
    let mut adapter = super::R3GitBoundedProcessAdapter::new(binding);
    let captured = adapter
        .run(&contract, &contract.invocations[9])
        .expect("the bounded adapter completes the exact B1 exchange");
    match super::parse_r3_git_exact_output(&contract.invocations[9], &captured, None)
        .expect("the exact fake B1 response parses")
    {
        super::R3GitParsedOutput::Batch { objects } => {
            assert_eq!(objects[0].body, b"x")
        }
        other => panic!("the B1 adapter returned the wrong output: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
// Sends B2's three exact request lines in order and closes stdin after the third.
fn r3_git_bounded_adapter_writes_exact_b2_stdin_order_and_closes_it() {
    let _process_test_guard = r3_git_process_test_guard();
    let root = TestRoot::new("r3-git-bounded-adapter-b2");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let script = b"#!/bin/sh\nIFS= read -r first || exit 91\nIFS= read -r second || exit 92\nIFS= read -r third || exit 93\n[ \"$first\" = \"4444444444444444444444444444444444444444\" ] || exit 94\n[ \"$second\" = \"3333333333333333333333333333333333333333\" ] || exit 95\n[ \"$third\" = \"1111111111111111111111111111111111111111\" ] || exit 96\nif IFS= read -r extra; then exit 97; fi\nprintf '%s blob 1\\ni\\n%s blob 1\\nc\\n%s blob 1\\nr\\n' \"$first\" \"$second\" \"$third\"\n";
    let expectation = r3_git_fake_tool_expectation_with_executor(&dispatcher, &executor, script);
    let mut contract = r3_git_invocation_contract_for_test(root.path());
    contract.tool = expectation.clone();
    let binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain the disposable B2 fake executable");
    let mut adapter = super::R3GitBoundedProcessAdapter::new(binding);
    let captured = adapter
        .run(&contract, &contract.invocations[10])
        .expect("the bounded adapter completes the exact B2 exchange");
    match super::parse_r3_git_exact_output(&contract.invocations[10], &captured, None)
        .expect("the exact fake B2 response parses")
    {
        super::R3GitParsedOutput::Batch { objects } => assert_eq!(
            objects
                .iter()
                .map(|object| object.body.as_slice())
                .collect::<Vec<_>>(),
            vec![b"i".as_slice(), b"c".as_slice(), b"r".as_slice()],
        ),
        other => panic!("the B2 adapter returned the wrong output: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
// Connects every non-batch invocation to read-only empty stdin.
fn r3_git_bounded_adapter_uses_dev_null_for_nonbatch_stdin() {
    let _process_test_guard = r3_git_process_test_guard();
    let root = TestRoot::new("r3-git-bounded-adapter-dev-null");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let script = b"#!/bin/sh\nif IFS= read -r unexpected; then exit 91; fi\nprintf 'git version 2.50.1 (Apple Git-155)\\n'\n";
    let expectation = r3_git_fake_tool_expectation_with_executor(&dispatcher, &executor, script);
    let mut contract = r3_git_invocation_contract_for_test(root.path());
    contract.tool = expectation.clone();
    let binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain the disposable non-batch fake executable");
    let mut adapter = super::R3GitBoundedProcessAdapter::new(binding);
    let captured = adapter
        .run(&contract, &contract.invocations[0])
        .expect("the non-batch fake receives immediate stdin EOF");
    assert!(matches!(
        super::parse_r3_git_exact_output(&contract.invocations[0], &captured, None),
        Ok(super::R3GitParsedOutput::Version)
    ));
}

#[cfg(unix)]
#[test]
// Gives a TERM-resistant descendant the fixed grace, then proves the whole group absent.
fn r3_git_bounded_adapter_terminates_and_reaps_the_whole_fake_process_group() {
    let _process_test_guard = r3_git_process_test_guard();
    let root = TestRoot::new("r3-git-bounded-adapter-process-group");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let pgid_path = root.path().join("pgid");
    let ready_path = root.path().join("descendant-ready");
    // Keep one stable descendant instead of racing repeated sleep forks with group kill.
    // exec preserves ignored TERM; builtin wait introduces no additional process to reap.
    let script = format!(
        r#"#!/bin/sh
printf '%s\n' "$$" > '{}'
trap 'exit 0' TERM
/bin/sh -c 'trap "" TERM; : > "{}"; exec /bin/sleep 60' &
wait
"#,
        pgid_path.display(),
        ready_path.display(),
    );
    let expectation =
        r3_git_fake_tool_expectation_with_executor(&dispatcher, &executor, script.as_bytes());
    let mut contract = r3_git_invocation_contract_for_test(root.path());
    contract.tool = expectation.clone();
    // This test exercises cleanup after the descendant installs ignored TERM.
    // Allow process startup under full-suite load; production caps are unchanged.
    contract.invocations[0].caps.wall_seconds = 10;
    let binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain the disposable process-group fake executable");
    let mut adapter = super::R3GitBoundedProcessAdapter::new(binding);
    let started = std::time::Instant::now();
    let captured = adapter
        .run(&contract, &contract.invocations[0])
        .expect("the timed-out fake group is terminated and fully reaped");
    assert_eq!(captured.process_state, super::R3GitProcessState::TimedOut);
    assert!(
        ready_path.is_file(),
        "the descendant installed ignored TERM before termination"
    );
    assert!(
        started.elapsed() >= std::time::Duration::from_millis(11_800),
        "a TERM-resistant descendant keeps the group alive through the two-second grace"
    );
    let pgid: i32 = fs::read_to_string(&pgid_path)
        .expect("read the fake process-group leader ID")
        .trim()
        .parse()
        .expect("parse the fake process-group leader ID");
    assert_eq!(unsafe { libc::kill(-pgid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH),
        "the complete disposable process group is absent"
    );
}

#[cfg(unix)]
#[test]
// Refuses stdout overflow and proves the overflowing fake group cannot survive.
fn r3_git_bounded_adapter_drains_then_terminates_stdout_overflow() {
    let _process_test_guard = r3_git_process_test_guard();
    let root = TestRoot::new("r3-git-bounded-adapter-overflow");
    let dispatcher = root.path().join("dispatcher");
    let executor = root.path().join("executor");
    let pgid_path = root.path().join("pgid");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$$\" > '{}'\nexec /usr/bin/yes x\n",
        pgid_path.display()
    );
    let expectation =
        r3_git_fake_tool_expectation_with_executor(&dispatcher, &executor, script.as_bytes());
    let mut contract = r3_git_invocation_contract_for_test(root.path());
    contract.tool = expectation.clone();
    let binding = super::R3GitToolBinding::retain(&expectation)
        .expect("retain the disposable overflowing fake executable");
    let mut adapter = super::R3GitBoundedProcessAdapter::new(binding);
    let refusal = adapter
        .run(&contract, &contract.invocations[0])
        .expect_err("stdout beyond the 128-byte outer cap must refuse");
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitAdmissionProcessFailure
    );
    let pgid: i32 = fs::read_to_string(&pgid_path)
        .expect("read the overflowing fake process-group leader ID")
        .trim()
        .parse()
        .expect("parse the overflowing fake process-group leader ID");
    assert_eq!(unsafe { libc::kill(-pgid, 0) }, -1);
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH),
        "the overflowing disposable process group is absent"
    );
}

#[cfg(unix)]
#[test]
// Freezes both tool identities and every ordinal, argument, cap, and environment entry.
fn r3_git_invocation_contract_has_the_fixed_13_call_surface() {
    use std::os::unix::ffi::OsStrExt;

    let root = TestRoot::new("r3-git-invocation-contract");
    let contract = r3_git_invocation_contract_for_test(root.path());
    assert_eq!(
        contract.tool.dispatcher_path,
        PathBuf::from("/usr/bin/git"),
        "the inspection-only dispatcher path remains fixed"
    );
    assert_eq!(
        contract.tool.dispatcher_sha256.as_str(),
        "179301dcb41ea78accc3fa0048a7e6f6710d891945a751a34addd622020c1818"
    );
    assert_eq!(contract.tool.dispatcher_mode, 33_261);
    assert_eq!(contract.tool.dispatcher_byte_len, 118_928);
    assert_eq!(
        contract.tool.executor_path,
        PathBuf::from("/Applications/Xcode.app/Contents/Developer/usr/bin/git"),
        "the direct executor path remains fixed"
    );
    assert_eq!(
        contract.tool.executor_sha256.as_str(),
        "10f9c1df894525ae4c7454258febab6d3d25071062b42cb48dbb1842cdffd2a9"
    );
    assert_eq!(contract.tool.executor_mode, 33_261);
    assert_eq!(contract.tool.executor_byte_len, 3_704_880);
    assert_eq!(contract.invocations.len(), 13);
    assert_eq!(
        contract
            .invocations
            .iter()
            .map(|invocation| (invocation.ordinal, invocation.table_id()))
            .collect::<Vec<_>>(),
        vec![
            (1, "V"),
            (2, "F"),
            (3, "H"),
            (4, "P"),
            (5, "TH"),
            (6, "R"),
            (7, "R"),
            (8, "R"),
            (9, "R"),
            (10, "B1"),
            (11, "B2"),
            (12, "TG"),
            (13, "D"),
        ],
        "section 7.1, not the table's count notation, fixes the canonical ordinal order"
    );
    let hooks = root
        .path()
        .join("scratch/cell-current/readiness-2-git-hooks");
    let fixed_prefix = vec![
        "--no-pager".to_owned(),
        "--no-replace-objects".to_owned(),
        "-c".to_owned(),
        format!("core.hooksPath={}", hooks.display()),
        "-c".to_owned(),
        "core.fsmonitor=false".to_owned(),
    ];
    let actual_prefix = contract.invocations[0]
        .argv
        .iter()
        .take(fixed_prefix.len())
        .map(|value| String::from_utf8(value.as_os_str().as_bytes().to_vec()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(actual_prefix, fixed_prefix);
    let prefixed = |suffix: &[&str]| {
        fixed_prefix
            .iter()
            .cloned()
            .chain(suffix.iter().map(|value| (*value).to_owned()))
            .collect::<Vec<_>>()
    };
    let h = "0123456789012345678901234567890123456789";
    let g = "abcdefabcdefabcdefabcdefabcdefabcdefabcd";
    let review_material = format!(
        "refs/powerscope/cell-current/r3/review-material/{}",
        "a".repeat(64)
    );
    let precommit_review = format!(
        "refs/powerscope/cell-current/r3/precommit-review/{}",
        "a".repeat(64)
    );
    let clean_confirmation = format!("refs/powerscope/cell-current/r3/clean-confirmation/{h}");
    let issue_observation = format!("refs/powerscope/cell-current/r3/issue-observation/{h}");
    let direct_ref_prefix = [
        "for-each-ref",
        "--count=2",
        "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(symref)%00",
    ];
    assert_eq!(
        contract
            .invocations
            .iter()
            .map(|invocation| {
                invocation
                    .argv
                    .iter()
                    .map(|value| {
                        String::from_utf8(value.as_os_str().as_bytes().to_vec())
                            .expect("the closed fake argv is UTF-8")
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>(),
        vec![
            prefixed(&["--version"]),
            prefixed(&["rev-parse", "--show-object-format"]),
            prefixed(&["rev-parse", "--verify", "--end-of-options", "HEAD^{commit}"]),
            prefixed(&["rev-list", "--parents", "-n", "1", "--end-of-options", h]),
            prefixed(&["ls-tree", "-r", "-z", "--full-tree", h, "--"]),
            prefixed(&[
                direct_ref_prefix[0],
                direct_ref_prefix[1],
                direct_ref_prefix[2],
                &review_material,
            ]),
            prefixed(&[
                direct_ref_prefix[0],
                direct_ref_prefix[1],
                direct_ref_prefix[2],
                &precommit_review,
            ]),
            prefixed(&[
                direct_ref_prefix[0],
                direct_ref_prefix[1],
                direct_ref_prefix[2],
                &clean_confirmation,
            ]),
            prefixed(&[
                direct_ref_prefix[0],
                direct_ref_prefix[1],
                direct_ref_prefix[2],
                &issue_observation,
            ]),
            prefixed(&["cat-file", "--batch"]),
            prefixed(&["cat-file", "--batch"]),
            prefixed(&["ls-tree", "-r", "-z", "--full-tree", g, "--"]),
            prefixed(&["diff", "--quiet", "--no-ext-diff", "--no-textconv", h, "--",]),
        ],
        "every canonical ordinal has the exact immutable prefix and table argv"
    );
    assert_eq!(
        contract
            .invocations
            .iter()
            .map(|invocation| {
                (
                    invocation.caps.wall_seconds,
                    invocation.caps.stdout_bytes,
                    invocation.caps.stdout_body_bytes,
                    invocation.caps.stdout_syntax_bytes,
                    invocation.caps.stderr_bytes,
                    invocation.caps.framing_bytes,
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (1, 128, 128, 0, 4 * 1024, 0),
            (1, 128, 128, 0, 4 * 1024, 0),
            (1, 128, 128, 0, 4 * 1024, 0),
            (1, 256, 256, 0, 4 * 1024, 0),
            (2, 1024 * 1024, 1024 * 1024, 0, 4 * 1024, 0),
            (1, 512, 512, 0, 4 * 1024, 0),
            (1, 512, 512, 0, 4 * 1024, 0),
            (1, 512, 512, 0, 4 * 1024, 0),
            (1, 512, 512, 0, 4 * 1024, 0),
            (
                1,
                1024 * 1024 + 4 * 1024,
                1024 * 1024,
                4 * 1024,
                4 * 1024,
                0,
            ),
            (2, 1_245_184 + 16_384, 1_245_184, 16_384, 4 * 1024, 0),
            (2, 1024 * 1024, 1024 * 1024, 0, 4 * 1024, 0),
            (2, 4 * 1024, 4 * 1024, 0, 4 * 1024, 0),
        ]
    );
    assert_eq!(
            contract.invocations[5].derived_ref().unwrap().as_str(),
            "refs/powerscope/cell-current/r3/review-material/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
    assert_eq!(
            contract.invocations[6].derived_ref().unwrap().as_str(),
            "refs/powerscope/cell-current/r3/precommit-review/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
    assert_eq!(
            contract.invocations[7].derived_ref().unwrap().as_str(),
            "refs/powerscope/cell-current/r3/clean-confirmation/0123456789012345678901234567890123456789"
        );
    assert_eq!(
            contract.invocations[8].derived_ref().unwrap().as_str(),
            "refs/powerscope/cell-current/r3/issue-observation/0123456789012345678901234567890123456789"
        );
    assert_eq!(
        contract.invocations[10]
            .batch_input()
            .unwrap()
            .ordered_oids(),
        vec![
            "4444444444444444444444444444444444444444",
            "3333333333333333333333333333333333333333",
            "1111111111111111111111111111111111111111",
        ],
        "B2 uses the documented private order: issue, confirmation, review material"
    );
}

#[cfg(unix)]
#[test]
fn r3_git_invocation_contract_clears_ambient_environment_and_keeps_d_flags_private() {
    use std::os::unix::ffi::OsStrExt;

    let root = TestRoot::new("r3-git-invocation-environment");
    let contract = r3_git_invocation_contract_for_test(root.path());
    assert!(contract.environment.clear_inherited_environment);
    assert_eq!(
        contract
            .environment
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.key,
                    String::from_utf8(entry.value.as_os_str().as_bytes().to_vec()).unwrap(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (
                "GIT_CONFIG_GLOBAL",
                root.path()
                    .join("scratch/cell-current/readiness-2-git-environment/gitconfig")
                    .display()
                    .to_string(),
            ),
            ("GIT_CONFIG_NOSYSTEM", "1".to_owned()),
            ("GIT_DIR", root.path().join(".git").display().to_string(),),
            (
                "GIT_INDEX_FILE",
                root.path().join(".git/index").display().to_string(),
            ),
            ("GIT_NO_REPLACE_OBJECTS", "1".to_owned()),
            ("GIT_OPTIONAL_LOCKS", "0".to_owned()),
            ("GIT_PAGER", "cat".to_owned()),
            ("GIT_TERMINAL_PROMPT", "0".to_owned()),
            ("GIT_WORK_TREE", root.path().display().to_string()),
            (
                "HOME",
                root.path()
                    .join("scratch/cell-current/readiness-2-git-environment/home")
                    .display()
                    .to_string(),
            ),
            ("LANG", "C".to_owned()),
            ("LC_ALL", "C".to_owned()),
            (
                "XDG_CONFIG_HOME",
                root.path()
                    .join("scratch/cell-current/readiness-2-git-environment/xdg-config-home")
                    .display()
                    .to_string(),
            ),
        ]
    );
    for hostile_key in [
        "PATH",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_CONFIG_COUNT",
        "HOME_2",
        "SSH_AUTH_SOCK",
        "CREDENTIAL_HELPER",
    ] {
        assert!(
            !contract
                .environment
                .entries
                .iter()
                .any(|entry| entry.key == hostile_key),
            "the closed environment excludes inherited {hostile_key}"
        );
    }
    for invocation in &contract.invocations[..12] {
        let argv = invocation
            .argv
            .iter()
            .map(|value| value.as_os_str().as_bytes())
            .collect::<Vec<_>>();
        assert!(!argv.contains(&b"--no-ext-diff".as_slice()));
        assert!(!argv.contains(&b"--no-textconv".as_slice()));
    }
    let d_argv = contract.invocations[12]
        .argv
        .iter()
        .map(|value| value.as_os_str().as_bytes())
        .collect::<Vec<_>>();
    assert_eq!(
        d_argv
            .iter()
            .filter(|value| **value == b"--no-ext-diff")
            .count(),
        1
    );
    assert_eq!(
        d_argv
            .iter()
            .filter(|value| **value == b"--no-textconv")
            .count(),
        1
    );
}

#[cfg(unix)]
#[test]
fn r3_git_invocation_contract_retains_and_rechecks_every_environment_descriptor() {
    use std::os::unix::io::AsRawFd;

    for label in ["environment root", "HOME", "XDG_CONFIG_HOME", "gitconfig"] {
        let root = TestRoot::new("r3-git-invocation-environment-descriptors");
        let contract = r3_git_invocation_contract_for_test(root.path());
        let bindings = &contract.bindings;
        assert_eq!(
            bindings.git_environment_root.path(),
            root.path()
                .join("scratch/cell-current/readiness-2-git-environment"),
            "the environment root itself is retained as a descriptor-derived path"
        );
        assert_eq!(
            bindings.home.path(),
            root.path()
                .join("scratch/cell-current/readiness-2-git-environment/home")
        );
        assert_eq!(
            bindings.xdg_config_home.path(),
            root.path()
                .join("scratch/cell-current/readiness-2-git-environment/xdg-config-home")
        );
        assert_eq!(
            bindings.git_config_global.path(),
            root.path()
                .join("scratch/cell-current/readiness-2-git-environment/gitconfig")
        );
        bindings.require_environment_bindings_held().expect(
            "each retained environment descriptor starts with its original identity and FD_CLOEXEC",
        );

        let descriptor = match label {
            "environment root" => &bindings.git_environment_root.descriptor.directory,
            "HOME" => &bindings.home.descriptor.directory,
            "XDG_CONFIG_HOME" => &bindings.xdg_config_home.descriptor.directory,
            "gitconfig" => &bindings.git_config_global.file,
            _ => unreachable!("the fixed environment descriptor label is known"),
        };
        let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0, "read the retained {label} descriptor flags");
        assert_eq!(
            unsafe {
                libc::fcntl(
                    descriptor.as_raw_fd(),
                    libc::F_SETFD,
                    flags & !libc::FD_CLOEXEC,
                )
            },
            0,
            "clear FD_CLOEXEC only in the fake descriptor test"
        );
        assert!(
            bindings.require_environment_bindings_held().is_err(),
            "the recheck rejects a retained {label} descriptor that no longer has FD_CLOEXEC"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_invocation_contract_accepts_only_typed_derived_values() {
    assert!(super::R3GitCommitOid::try_new("A".repeat(40), "uppercase H").is_err());
    assert!(super::R3GitCommitOid::try_new("a".repeat(39), "short H").is_err());
    assert!(super::R3GitCommitOid::try_new("z".repeat(40), "nonhex H").is_err());
    let scope = FixedSha256::try_new("b".repeat(64), "synthetic scope digest")
        .expect("a lower-case SHA-256 is valid");
    let scope = super::R3GitScopeSha256::from_validated(scope);
    let h = super::R3GitCommitOid::try_new("c".repeat(40), "synthetic H")
        .expect("a lower-case H OID is valid");
    let refs = super::R3GitDerivedRefs::from_scope_and_head(&scope, &h);
    assert_eq!(
        refs.review_material.as_str(),
        format!(
            "refs/powerscope/cell-current/r3/review-material/{}",
            scope.as_str()
        )
    );
    assert_eq!(
        refs.precommit_review.as_str(),
        format!(
            "refs/powerscope/cell-current/r3/precommit-review/{}",
            scope.as_str()
        )
    );
    assert_eq!(
        refs.clean_confirmation.as_str(),
        format!(
            "refs/powerscope/cell-current/r3/clean-confirmation/{}",
            h.as_str()
        )
    );
    assert_eq!(
        refs.issue_observation.as_str(),
        format!(
            "refs/powerscope/cell-current/r3/issue-observation/{}",
            h.as_str()
        )
    );
    let direct = super::R3GitVerifiedDirectBlobOid::from_validated_direct_ref(
        GitBlobOidSha1::try_new("d".repeat(40), "synthetic direct ref blob")
            .expect("a lower-case direct blob OID is valid"),
    );
    assert_eq!(direct.as_str(), "dddddddddddddddddddddddddddddddddddddddd");
}

#[cfg(unix)]
#[test]
fn r3_git_fake_executor_refuses_noncanonical_calls_and_bad_outcomes_without_launching() {
    let root = TestRoot::new("r3-git-fake-executor");
    let contract = r3_git_invocation_contract_for_test(root.path());

    let mut reordered = super::R3GitFakeExecutor::new(&contract);
    assert!(reordered
        .run(&contract.invocations[1], r3_git_synthetic_success())
        .is_err());
    assert_eq!(reordered.process_launch_count(), 0);

    let mut duplicated = super::R3GitFakeExecutor::new(&contract);
    duplicated
        .run(&contract.invocations[0], r3_git_synthetic_success())
        .expect("the first canonical fake call succeeds");
    assert!(duplicated
        .run(&contract.invocations[0], r3_git_synthetic_success())
        .is_err());
    assert_eq!(duplicated.process_launch_count(), 0);

    let mut missing = super::R3GitFakeExecutor::new(&contract);
    r3_git_advance_fake_executor(&mut missing, &contract, 12);
    assert!(missing.finish().is_err());
    assert_eq!(missing.process_launch_count(), 0);

    let mut excess = super::R3GitFakeExecutor::new(&contract);
    r3_git_advance_fake_executor(&mut excess, &contract, 13);
    excess.finish().expect("all 13 canonical fake calls finish");
    assert!(excess
        .run(&contract.invocations[12], r3_git_synthetic_success())
        .is_err());
    assert_eq!(excess.process_launch_count(), 0);

    for outcome in [
        super::R3GitSyntheticOutcome::ExitedNonzero(1),
        super::R3GitSyntheticOutcome::Signaled(9),
        super::R3GitSyntheticOutcome::TimedOut,
        super::R3GitSyntheticOutcome::Malformed,
    ] {
        let mut executor = super::R3GitFakeExecutor::new(&contract);
        assert!(executor.run(&contract.invocations[0], outcome).is_err());
        assert_eq!(executor.process_launch_count(), 0);
    }

    let mut stdout_cap = super::R3GitFakeExecutor::new(&contract);
    assert!(stdout_cap
        .run(
            &contract.invocations[0],
            super::R3GitSyntheticOutcome::Success(super::R3GitSyntheticResult {
                stdout: vec![0; 129],
                stderr: Vec::new(),
                framing: Vec::new(),
            }),
        )
        .is_err());
    let mut stderr_cap = super::R3GitFakeExecutor::new(&contract);
    assert!(stderr_cap
        .run(
            &contract.invocations[0],
            super::R3GitSyntheticOutcome::Success(super::R3GitSyntheticResult {
                stdout: Vec::new(),
                stderr: vec![0; 4 * 1024 + 1],
                framing: Vec::new(),
            }),
        )
        .is_err());
    let mut framing_cap = super::R3GitFakeExecutor::new(&contract);
    r3_git_advance_fake_executor(&mut framing_cap, &contract, 10);
    assert!(framing_cap
        .run(
            &contract.invocations[10],
            super::R3GitSyntheticOutcome::Success(super::R3GitSyntheticResult {
                stdout: Vec::new(),
                stderr: Vec::new(),
                framing: vec![0; 16_385],
            }),
        )
        .is_err());
    assert_eq!(stdout_cap.process_launch_count(), 0);
    assert_eq!(stderr_cap.process_launch_count(), 0);
    assert_eq!(framing_cap.process_launch_count(), 0);
}

#[cfg(unix)]
#[test]
fn r3_git_fake_executor_poisoned_failures_cannot_retry_or_finish() {
    let root = TestRoot::new("r3-git-fake-executor-terminal-failure");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let overflowing = super::R3GitSyntheticOutcome::Success(super::R3GitSyntheticResult {
        stdout: vec![0; 129],
        stderr: Vec::new(),
        framing: Vec::new(),
    });
    let failures = [
        (
            "reordered",
            &contract.invocations[1],
            r3_git_synthetic_success(),
        ),
        (
            "nonzero",
            &contract.invocations[0],
            super::R3GitSyntheticOutcome::ExitedNonzero(1),
        ),
        (
            "timed out",
            &contract.invocations[0],
            super::R3GitSyntheticOutcome::TimedOut,
        ),
        ("overflowing", &contract.invocations[0], overflowing),
    ];
    for (label, failed_invocation, failed_outcome) in failures {
        let mut executor = super::R3GitFakeExecutor::new(&contract);
        assert!(
            executor.run(failed_invocation, failed_outcome).is_err(),
            "the {label} fake call must refuse"
        );
        assert!(
            executor
                .run(&contract.invocations[0], r3_git_synthetic_success())
                .is_err(),
            "the {label} refusal must poison the fake executor before any retry"
        );
        assert!(
            executor.finish().is_err(),
            "the {label} refusal must leave the fake executor terminal"
        );
        assert_eq!(executor.process_launch_count(), 0);
    }
}

#[cfg(unix)]
#[test]
// Accepts only the exact V/F/H/P/R/D byte records and returns their typed values.
fn r3_git_exact_output_parser_accepts_the_closed_success_grammar() {
    let root = TestRoot::new("r3-git-exact-output-success");
    let contract = r3_git_invocation_contract_for_test(root.path());

    assert_eq!(
        super::parse_r3_git_exact_output(
            &contract.invocations[0],
            &r3_git_captured_result(0, b"git version 2.50.1 (Apple Git-155)\n"),
            None,
        )
        .expect("the exact V record parses"),
        super::R3GitParsedOutput::Version,
    );
    assert_eq!(
        super::parse_r3_git_exact_output(
            &contract.invocations[1],
            &r3_git_captured_result(0, b"sha1\n"),
            None,
        )
        .expect("the exact F record parses"),
        super::R3GitParsedOutput::ObjectFormat,
    );

    let head = match super::parse_r3_git_exact_output(
        &contract.invocations[2],
        &r3_git_captured_result(0, b"0123456789012345678901234567890123456789\n"),
        None,
    )
    .expect("the exact H record parses")
    {
        super::R3GitParsedOutput::Head(value) => value,
        other => panic!("the H parser returned the wrong typed output: {other:?}"),
    };
    assert_eq!(head.as_str(), "0123456789012345678901234567890123456789");

    match super::parse_r3_git_exact_output(
        &contract.invocations[3],
        &r3_git_captured_result(
            0,
            b"0123456789012345678901234567890123456789 abcdefabcdefabcdefabcdefabcdefabcdefabcd\n",
        ),
        Some(&head),
    )
    .expect("the exact P record parses")
    {
        super::R3GitParsedOutput::Parent { head, parent } => {
            assert_eq!(head.as_str(), "0123456789012345678901234567890123456789");
            assert_eq!(parent.as_str(), "abcdefabcdefabcdefabcdefabcdefabcdefabcd");
        }
        other => panic!("the P parser returned the wrong typed output: {other:?}"),
    }

    for (offset, invocation) in contract.invocations[5..9].iter().enumerate() {
        let reference = invocation
            .derived_ref()
            .expect("each R invocation carries its exact derived ref");
        let oid = format!(
            "{}",
            char::from(b'1' + u8::try_from(offset).unwrap())
                .to_string()
                .repeat(40)
        );
        let mut stdout = reference.as_str().as_bytes().to_vec();
        stdout.extend_from_slice(b"\0blob\0");
        stdout.extend_from_slice(oid.as_bytes());
        stdout.extend_from_slice(b"\0\0\n");
        match super::parse_r3_git_exact_output(
            invocation,
            &r3_git_captured_result(0, &stdout),
            Some(&head),
        )
        .expect("the exact role-tagged R record parses")
        {
            super::R3GitParsedOutput::DirectRef {
                reference: parsed_ref,
                object,
            } => {
                assert_eq!(parsed_ref, reference.clone());
                assert_eq!(object.as_str(), oid);
            }
            other => panic!("the R parser returned the wrong typed output: {other:?}"),
        }
    }

    let tree = concat!(
        "100644 blob 1111111111111111111111111111111111111111\tCargo.toml\0",
        "100755 blob 2222222222222222222222222222222222222222\tsrc/tool.rs\0",
    );
    for (invocation_index, expected_role) in
        [(4, super::R3GitTreeRole::H), (11, super::R3GitTreeRole::G)]
    {
        match super::parse_r3_git_exact_output(
            &contract.invocations[invocation_index],
            &r3_git_captured_result(0, tree.as_bytes()),
            Some(&head),
        )
        .expect("the exact role-tagged tree inventory parses")
        {
            super::R3GitParsedOutput::Tree { role, entries } => {
                assert_eq!(role, expected_role);
                assert_eq!(entries.len(), 2);
                assert_eq!(
                    entries[0].mode,
                    super::R3GitTreeFileMode::RegularNonExecutable
                );
                assert_eq!(entries[0].mode.as_u32(), 33_188);
                assert_eq!(entries[0].path.as_str(), "Cargo.toml");
                assert_eq!(
                    entries[0].object.as_str(),
                    "1111111111111111111111111111111111111111"
                );
                assert_eq!(entries[1].mode, super::R3GitTreeFileMode::RegularExecutable);
                assert_eq!(entries[1].mode.as_u32(), 33_261);
                assert_eq!(entries[1].path.as_str(), "src/tool.rs");
                assert_eq!(
                    entries[1].object.as_str(),
                    "2222222222222222222222222222222222222222"
                );
            }
            other => panic!("the tree parser returned the wrong typed output: {other:?}"),
        }
    }

    assert_eq!(
        super::parse_r3_git_exact_output(
            &contract.invocations[12],
            &r3_git_captured_result(0, b""),
            Some(&head),
        )
        .expect("the exact clean D record parses"),
        super::R3GitParsedOutput::DiffClean,
    );
}

#[cfg(unix)]
#[test]
// Parses B1 and B2 into exact role-tagged objects without interpreting body bytes.
fn r3_git_batch_output_parser_accepts_the_closed_success_grammar() {
    let root = TestRoot::new("r3-git-batch-output-success");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let precommit_body = vec![b'{', b'\n', 0, 0xff, b'}'];
    let precommit =
        r3_git_batch_record_for_test("2222222222222222222222222222222222222222", &precommit_body);
    match super::parse_r3_git_exact_output(
        &contract.invocations[9],
        &r3_git_captured_result(0, &precommit),
        None,
    )
    .expect("the exact B1 object parses")
    {
        super::R3GitParsedOutput::Batch { objects } => {
            assert_eq!(objects.len(), 1);
            assert_eq!(
                objects[0].role,
                super::R3GitBatchObjectRole::PrecommitReview
            );
            assert_eq!(
                objects[0].object.as_str(),
                "2222222222222222222222222222222222222222"
            );
            assert_eq!(objects[0].body, precommit_body);
        }
        other => panic!("the B1 parser returned the wrong typed output: {other:?}"),
    }

    let bodies = [
        vec![b'i', b'\n', 0, 0xfe],
        vec![b'c', b'o', b'n', b'f'],
        vec![0xff, b'r', b'e', b'v', b'\n'],
    ];
    let mut external = Vec::new();
    for (object, body) in [
        ("4444444444444444444444444444444444444444", &bodies[0]),
        ("3333333333333333333333333333333333333333", &bodies[1]),
        ("1111111111111111111111111111111111111111", &bodies[2]),
    ] {
        external.extend_from_slice(&r3_git_batch_record_for_test(object, body));
    }
    match super::parse_r3_git_exact_output(
        &contract.invocations[10],
        &r3_git_captured_result(0, &external),
        None,
    )
    .expect("the exact ordered B2 objects parse")
    {
        super::R3GitParsedOutput::Batch { objects } => {
            assert_eq!(objects.len(), 3);
            assert_eq!(
                objects.iter().map(|object| object.role).collect::<Vec<_>>(),
                vec![
                    super::R3GitBatchObjectRole::IssueObservation,
                    super::R3GitBatchObjectRole::CleanConfirmation,
                    super::R3GitBatchObjectRole::ReviewMaterial,
                ]
            );
            assert_eq!(
                objects
                    .iter()
                    .map(|object| object.object.as_str())
                    .collect::<Vec<_>>(),
                vec![
                    "4444444444444444444444444444444444444444",
                    "3333333333333333333333333333333333333333",
                    "1111111111111111111111111111111111111111",
                ]
            );
            assert_eq!(
                objects
                    .iter()
                    .map(|object| object.body.as_slice())
                    .collect::<Vec<_>>(),
                bodies.iter().map(Vec::as_slice).collect::<Vec<_>>()
            );
        }
        other => panic!("the B2 parser returned the wrong typed output: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
// Accepts every inclusive per-role batch body limit without borrowing another role's budget.
fn r3_git_batch_output_parser_accepts_inclusive_body_caps() {
    let root = TestRoot::new("r3-git-batch-output-body-caps");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let precommit_body = vec![b'p'; 1024 * 1024];
    let precommit =
        r3_git_batch_record_for_test("2222222222222222222222222222222222222222", &precommit_body);
    match super::parse_r3_git_exact_output(
        &contract.invocations[9],
        &r3_git_captured_result(0, &precommit),
        None,
    )
    .expect("the inclusive B1 body cap parses")
    {
        super::R3GitParsedOutput::Batch { objects } => {
            assert_eq!(objects[0].body.len(), 1024 * 1024)
        }
        other => panic!("the B1 boundary returned the wrong typed output: {other:?}"),
    }

    let bodies = [
        vec![b'i'; 65_536],
        vec![b'c'; 131_072],
        vec![b'r'; 1024 * 1024],
    ];
    let mut external = Vec::new();
    for (object, body) in [
        ("4444444444444444444444444444444444444444", &bodies[0]),
        ("3333333333333333333333333333333333333333", &bodies[1]),
        ("1111111111111111111111111111111111111111", &bodies[2]),
    ] {
        external.extend_from_slice(&r3_git_batch_record_for_test(object, body));
    }
    match super::parse_r3_git_exact_output(
        &contract.invocations[10],
        &r3_git_captured_result(0, &external),
        None,
    )
    .expect("the inclusive B2 body caps parse")
    {
        super::R3GitParsedOutput::Batch { objects } => assert_eq!(
            objects
                .iter()
                .map(|object| object.body.len())
                .collect::<Vec<_>>(),
            vec![65_536, 131_072, 1024 * 1024],
        ),
        other => panic!("the B2 boundaries returned the wrong typed output: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
// Rejects malformed batch headers, lengths, separators, roles, counts, and trailing bytes.
fn r3_git_batch_output_parser_rejects_noncanonical_bytes() {
    let root = TestRoot::new("r3-git-batch-output-mismatch");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let b1 = &contract.invocations[9];
    let oid = "2222222222222222222222222222222222222222";
    let valid = r3_git_batch_record_for_test(oid, b"x");
    let mut missing_separator = valid.clone();
    missing_separator.pop();
    let mut extra_separator = valid.clone();
    extra_separator.push(b'\n');
    let mut trailing_byte = valid.clone();
    trailing_byte.push(b'x');
    let mut truncated = format!("{oid} blob 2\n").into_bytes();
    truncated.extend_from_slice(b"x\n");
    let too_large_body = vec![b'x'; 1024 * 1024 + 1];
    let syntax_over_cap = format!("{oid} blob {}\n", "9".repeat(4 * 1024)).into_bytes();
    let cases = vec![
        ("empty", Vec::new()),
        ("missing", format!("{oid} missing\n").into_bytes()),
        ("ambiguous", format!("{oid} ambiguous\n").into_bytes()),
        (
            "uppercase OID",
            r3_git_batch_record_for_test("A222222222222222222222222222222222222222", b"x"),
        ),
        (
            "wrong OID",
            r3_git_batch_record_for_test("1111111111111111111111111111111111111111", b"x"),
        ),
        ("wrong type", format!("{oid} tree 1\nx\n").into_bytes()),
        ("zero length", format!("{oid} blob 0\n\n").into_bytes()),
        (
            "leading-zero length",
            format!("{oid} blob 01\nx\n").into_bytes(),
        ),
        ("signed length", format!("{oid} blob +1\nx\n").into_bytes()),
        ("nondigit length", format!("{oid} blob x\nx\n").into_bytes()),
        (
            "overflowing length",
            format!("{oid} blob 184467440737095516160\nx\n").into_bytes(),
        ),
        ("truncated body", truncated),
        ("missing separator", missing_separator),
        ("extra separator", extra_separator),
        ("trailing byte", trailing_byte),
        (
            "second object",
            [valid.as_slice(), valid.as_slice()].concat(),
        ),
        (
            "body over role cap",
            r3_git_batch_record_for_test(oid, &too_large_body),
        ),
        ("syntax over cap", syntax_over_cap),
    ];
    for (label, bytes) in cases {
        let refusal =
            super::parse_r3_git_exact_output(b1, &r3_git_captured_result(0, &bytes), None);
        assert!(refusal.is_err(), "{label} must be refused");
        assert_eq!(
            refusal
                .expect_err("the checked B1 result is a refusal")
                .code,
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
            "{label} must be a strict B1 grammar refusal",
        );
    }

    let mut reordered = Vec::new();
    reordered.extend_from_slice(&r3_git_batch_record_for_test(
        "3333333333333333333333333333333333333333",
        b"c",
    ));
    reordered.extend_from_slice(&r3_git_batch_record_for_test(
        "4444444444444444444444444444444444444444",
        b"i",
    ));
    reordered.extend_from_slice(&r3_git_batch_record_for_test(
        "1111111111111111111111111111111111111111",
        b"r",
    ));
    assert_eq!(
        r3_git_output_refusal_code(
            &contract.invocations[10],
            r3_git_captured_result(0, &reordered),
            None,
        ),
        R3ReadinessFailureCode::GitAdmissionOutputMismatch,
    );

    let b2 = &contract.invocations[10];
    let b2_objects = [
        ("4444444444444444444444444444444444444444", b"i".as_slice()),
        ("3333333333333333333333333333333333333333", b"c".as_slice()),
        ("1111111111111111111111111111111111111111", b"r".as_slice()),
    ];
    let mut missing = Vec::new();
    for (object, body) in &b2_objects[..2] {
        missing.extend_from_slice(&r3_git_batch_record_for_test(object, body));
    }
    let mut repeated = Vec::new();
    for (object, body) in [b2_objects[0], b2_objects[0], b2_objects[2]] {
        repeated.extend_from_slice(&r3_git_batch_record_for_test(object, body));
    }
    let mut extra = Vec::new();
    for (object, body) in b2_objects {
        extra.extend_from_slice(&r3_git_batch_record_for_test(object, body));
    }
    extra.extend_from_slice(&r3_git_batch_record_for_test(
        "2222222222222222222222222222222222222222",
        b"x",
    ));
    let oversized_roles = [(0, 65_537), (1, 131_073), (2, 1024 * 1024 + 1)];
    for (label, bytes) in [
        ("missing object", missing),
        ("repeated role OID", repeated),
        ("extra object", extra),
    ] {
        assert_eq!(
            r3_git_output_refusal_code(b2, r3_git_captured_result(0, &bytes), None),
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
            "{label} must be a strict B2 grammar refusal",
        );
    }
    for (oversized_index, oversized_len) in oversized_roles {
        let mut bytes = Vec::new();
        for (index, (object, body)) in b2_objects.iter().enumerate() {
            let oversized = vec![b'x'; oversized_len];
            bytes.extend_from_slice(&r3_git_batch_record_for_test(
                object,
                if index == oversized_index {
                    &oversized
                } else {
                    body
                },
            ));
        }
        assert_eq!(
            r3_git_output_refusal_code(b2, r3_git_captured_result(0, &bytes), None),
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
            "B2 role {oversized_index} must not exceed its own body cap",
        );
    }
}

#[cfg(unix)]
#[test]
// Applies process-envelope precedence before B1 or B2 byte-grammar classification.
fn r3_git_batch_output_parser_uses_process_failure_precedence() {
    let root = TestRoot::new("r3-git-batch-output-precedence");
    let contract = r3_git_invocation_contract_for_test(root.path());
    for invocation in [&contract.invocations[9], &contract.invocations[10]] {
        let mut framing = r3_git_captured_result(0, b"bad");
        framing.framing.push(0);
        assert_eq!(
            r3_git_output_refusal_code(invocation, framing, None),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
        assert_eq!(
            r3_git_output_refusal_code(
                invocation,
                r3_git_captured_result(0, &vec![0; invocation.caps.stdout_bytes + 1]),
                None,
            ),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
        assert_eq!(
            r3_git_output_refusal_code(invocation, r3_git_captured_result(1, b"bad"), None,),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
    }
}

#[cfg(unix)]
#[test]
// Executes exactly the normative thirteen fake calls and returns one role-preserving proof.
fn r3_git_admission_orchestrator_uses_normative_order_and_typed_outputs() {
    let root = TestRoot::new("r3-git-admission-orchestrator-success");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let mut results = r3_git_successful_admission_results_for_test(&contract).into_iter();
    let mut observed = Vec::new();
    let proof = super::r3_git_execute_admission_contract_with(&contract, |invocation| {
        observed.push((invocation.ordinal, invocation.table_id()));
        results.next().ok_or_else(|| {
            super::r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure)
        })
    })
    .expect("the exact fake admission stream creates one typed proof");

    assert_eq!(
        observed,
        vec![
            (1, "V"),
            (2, "F"),
            (3, "H"),
            (4, "P"),
            (5, "TH"),
            (6, "R"),
            (7, "R"),
            (8, "R"),
            (9, "R"),
            (10, "B1"),
            (11, "B2"),
            (12, "TG"),
            (13, "D"),
        ]
    );
    assert!(results.next().is_none());
    assert_eq!(
        proof.head.as_str(),
        "0123456789012345678901234567890123456789"
    );
    assert_eq!(
        proof.parent.as_str(),
        "abcdefabcdefabcdefabcdefabcdefabcdefabcd"
    );
    assert_eq!(proof.h_tree.len(), 2);
    assert_eq!(proof.g_tree.len(), 2);
    assert_eq!(
        proof.direct_blobs.precommit_review.as_str(),
        "2222222222222222222222222222222222222222"
    );
    assert_eq!(proof.precommit_review.body, b"precommit");
    assert_eq!(
        proof
            .external_objects
            .iter()
            .map(|object| object.role)
            .collect::<Vec<_>>(),
        vec![
            super::R3GitBatchObjectRole::IssueObservation,
            super::R3GitBatchObjectRole::CleanConfirmation,
            super::R3GitBatchObjectRole::ReviewMaterial,
        ]
    );
}

#[cfg(unix)]
#[test]
// Makes every refused ordinal terminal so no later fake call can be observed.
fn r3_git_admission_orchestrator_stops_after_each_refused_ordinal() {
    for failed_index in 0..super::R3_GIT_INVOCATION_COUNT {
        let root = TestRoot::new("r3-git-admission-orchestrator-terminal");
        let contract = r3_git_invocation_contract_for_test(root.path());
        let mut results = r3_git_successful_admission_results_for_test(&contract);
        results[failed_index].process_state = super::R3GitProcessState::TimedOut;
        let mut results = results.into_iter();
        let mut observed = Vec::new();
        let refusal = super::r3_git_execute_admission_contract_with(&contract, |invocation| {
            observed.push(invocation.ordinal);
            results.next().ok_or_else(|| {
                super::r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure)
            })
        })
        .expect_err("the selected fake ordinal must terminate admission");
        assert_eq!(
            refusal.code,
            R3ReadinessFailureCode::GitAdmissionProcessFailure
        );
        assert_eq!(observed.len(), failed_index + 1);
        assert_eq!(observed.last().copied(), Some((failed_index + 1) as u8));
    }
}

#[cfg(unix)]
#[test]
// Attributes the first repeated direct object to that R ordinal and stops before B1.
fn r3_git_admission_orchestrator_rejects_the_first_duplicate_direct_oid() {
    let root = TestRoot::new("r3-git-admission-orchestrator-duplicate-oid");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let mut results = r3_git_successful_admission_results_for_test(&contract);
    let second_reference = contract.invocations[6]
        .derived_ref()
        .expect("the second R invocation has its exact ref");
    results[6] = r3_git_captured_result(
        0,
        &format!(
            "{}\0blob\0{}\0\0\n",
            second_reference.as_str(),
            "1111111111111111111111111111111111111111"
        )
        .into_bytes(),
    );
    let mut results = results.into_iter();
    let mut observed = Vec::new();
    let refusal = super::r3_git_execute_admission_contract_with(&contract, |invocation| {
        observed.push(invocation.ordinal);
        results.next().ok_or_else(|| {
            super::r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure)
        })
    })
    .expect_err("the first duplicate role OID must refuse at the second R ordinal");
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitAdmissionOutputMismatch
    );
    assert_eq!(observed, vec![1, 2, 3, 4, 5, 6, 7]);
}

#[cfg(unix)]
#[test]
// Rejects newline drift and every malformed H, P, and direct-ref record as output mismatch.
fn r3_git_exact_output_parser_rejects_noncanonical_bytes() {
    let root = TestRoot::new("r3-git-exact-output-mismatch");
    let contract = r3_git_invocation_contract_for_test(root.path());
    for stdout in [
        b"git version 2.50.1 (Apple Git-155)".as_slice(),
        b"git version 2.50.1 (Apple Git-155)\r\n".as_slice(),
        b"git version 2.50.1 (Apple Git-155)\n\n".as_slice(),
        b"git version 2.50.1 (Apple Git-155) \n".as_slice(),
        b"git version 2.50.1 (Apple Git-155)\nextra\n".as_slice(),
    ] {
        assert_eq!(
            r3_git_output_refusal_code(
                &contract.invocations[0],
                r3_git_captured_result(0, stdout),
                None,
            ),
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
        );
    }

    let head = super::R3GitCommitOid::try_new(
        "0123456789012345678901234567890123456789".to_owned(),
        "test expected H",
    )
    .expect("the expected H is valid");
    for stdout in [
        b"012345678901234567890123456789012345678A\n".as_slice(),
        b"012345678901234567890123456789012345678\n".as_slice(),
        b"0123456789012345678901234567890123456789\r\n".as_slice(),
    ] {
        assert_eq!(
            r3_git_output_refusal_code(
                &contract.invocations[2],
                r3_git_captured_result(0, stdout),
                None,
            ),
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
        );
    }
    for stdout in [
            b"1111111111111111111111111111111111111111 abcdefabcdefabcdefabcdefabcdefabcdefabcd\n".as_slice(),
            b"0123456789012345678901234567890123456789 0123456789012345678901234567890123456789\n".as_slice(),
            b"0123456789012345678901234567890123456789 abcdefabcdefabcdefabcdefabcdefabcdefabcd 1111111111111111111111111111111111111111\n".as_slice(),
        ] {
            assert_eq!(
                r3_git_output_refusal_code(
                    &contract.invocations[3],
                    r3_git_captured_result(0, stdout),
                    Some(&head),
                ),
                R3ReadinessFailureCode::GitAdmissionOutputMismatch,
            );
        }

    let reference = contract.invocations[5].derived_ref().unwrap();
    let valid_oid = "1111111111111111111111111111111111111111";
    for stdout in [
        format!("wrong\0blob\0{valid_oid}\0\0\n").into_bytes(),
        format!("{}\0tag\0{valid_oid}\0\0\n", reference.as_str()).into_bytes(),
        format!("{}\0blob\0{}\0\0\n", reference.as_str(), "A".repeat(40)).into_bytes(),
        format!("{}\0blob\0{valid_oid}\0target\0\n", reference.as_str()).into_bytes(),
        format!(
            "{}\0blob\0{valid_oid}\0\0\nsecond\0blob\0{valid_oid}\0\0\n",
            reference.as_str()
        )
        .into_bytes(),
    ] {
        assert_eq!(
            r3_git_output_refusal_code(
                &contract.invocations[5],
                r3_git_captured_result(0, &stdout),
                Some(&head),
            ),
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
        );
    }
}

#[cfg(unix)]
#[test]
// Rejects every malformed tree stream before any role-specific semantic check.
fn r3_git_tree_output_parser_rejects_noncanonical_bytes() {
    let root = TestRoot::new("r3-git-tree-output-mismatch");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let oid = "1111111111111111111111111111111111111111";
    let valid = r3_git_tree_record_for_test("100644", "blob", oid, b"a");
    let mut missing_final_nul = valid.clone();
    missing_final_nul.pop();
    let mut doubled_nul = valid.clone();
    doubled_nul.push(0);
    let mut leading_nul = vec![0];
    leading_nul.extend_from_slice(&valid);
    let mut trailing_lf = valid.clone();
    trailing_lf.push(b'\n');
    let mut trailing_crlf = valid.clone();
    trailing_crlf.extend_from_slice(b"\r\n");
    let mut trailing_space = valid.clone();
    trailing_space.push(b' ');
    let mut non_utf8_path = r3_git_tree_record_for_test("100644", "blob", oid, b"a");
    non_utf8_path[53] = 0xff;
    let path_241 = vec![b'a'; 241];
    let duplicate = [valid.as_slice(), valid.as_slice()].concat();
    let descending = [
        r3_git_tree_record_for_test("100644", "blob", oid, b"b"),
        r3_git_tree_record_for_test("100644", "blob", oid, b"a"),
    ]
    .concat();
    let mut too_many = Vec::new();
    for index in 0..257 {
        too_many.extend_from_slice(&r3_git_tree_record_for_test(
            "100644",
            "blob",
            oid,
            format!("p{index:03}").as_bytes(),
        ));
    }
    let cases = vec![
        ("empty stdout", Vec::new()),
        ("missing final NUL", missing_final_nul),
        ("doubled NUL", doubled_nul),
        ("leading NUL", leading_nul),
        ("trailing LF", trailing_lf),
        ("trailing CRLF", trailing_crlf),
        ("trailing space", trailing_space),
        (
            "missing separators",
            format!("100644blob {oid}\ta\0").into_bytes(),
        ),
        (
            "extra separator",
            format!("100644  blob {oid}\ta\0").into_bytes(),
        ),
        (
            "five-digit mode",
            r3_git_tree_record_for_test("00644", "blob", oid, b"a"),
        ),
        (
            "seven-digit mode",
            r3_git_tree_record_for_test("0100644", "blob", oid, b"a"),
        ),
        (
            "non-octal mode",
            r3_git_tree_record_for_test("100648", "blob", oid, b"a"),
        ),
        (
            "unknown type",
            r3_git_tree_record_for_test("100644", "tag", oid, b"a"),
        ),
        (
            "uppercase OID",
            r3_git_tree_record_for_test(
                "100644",
                "blob",
                "111111111111111111111111111111111111111A",
                b"a",
            ),
        ),
        (
            "short OID",
            r3_git_tree_record_for_test("100644", "blob", &"1".repeat(39), b"a"),
        ),
        (
            "long OID",
            r3_git_tree_record_for_test("100644", "blob", &"1".repeat(41), b"a"),
        ),
        (
            "empty path",
            r3_git_tree_record_for_test("100644", "blob", oid, b""),
        ),
        ("non-UTF-8 path", non_utf8_path),
        (
            "control path",
            r3_git_tree_record_for_test("100644", "blob", oid, b"a\nb"),
        ),
        (
            "backslash path",
            r3_git_tree_record_for_test("100644", "blob", oid, b"a\\b"),
        ),
        (
            "absolute path",
            r3_git_tree_record_for_test("100644", "blob", oid, b"/a"),
        ),
        (
            "dot path",
            r3_git_tree_record_for_test("100644", "blob", oid, b"./a"),
        ),
        (
            "parent path",
            r3_git_tree_record_for_test("100644", "blob", oid, b"a/../b"),
        ),
        (
            "unsafe path",
            r3_git_tree_record_for_test("100644", "blob", oid, b"a@b"),
        ),
        (
            "241-byte path",
            r3_git_tree_record_for_test("100644", "blob", oid, &path_241),
        ),
        ("duplicate path", duplicate),
        ("descending path", descending),
        ("257 records", too_many),
    ];
    for (label, bytes) in cases {
        for invocation_index in [4, 11] {
            assert_eq!(
                r3_git_output_refusal_code(
                    &contract.invocations[invocation_index],
                    r3_git_captured_result(0, &bytes),
                    None,
                ),
                R3ReadinessFailureCode::GitAdmissionOutputMismatch,
                "{label} must be a structural refusal for both tree roles",
            );
        }
    }
}

#[cfg(unix)]
#[test]
// Accepts both inclusive tree-record count boundaries for each fixed role.
fn r3_git_tree_output_parser_accepts_record_count_boundaries() {
    let root = TestRoot::new("r3-git-tree-output-count-boundaries");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let oid = "1111111111111111111111111111111111111111";
    let one = r3_git_tree_record_for_test("100644", "blob", oid, b"p000");
    let mut maximum = Vec::new();
    for index in 0..256 {
        maximum.extend_from_slice(&r3_git_tree_record_for_test(
            "100644",
            "blob",
            oid,
            format!("p{index:03}").as_bytes(),
        ));
    }
    for (bytes, expected_count) in [(one, 1), (maximum, 256)] {
        for invocation_index in [4, 11] {
            match super::parse_r3_git_exact_output(
                &contract.invocations[invocation_index],
                &r3_git_captured_result(0, &bytes),
                None,
            )
            .expect("the inclusive tree-record count boundary parses")
            {
                super::R3GitParsedOutput::Tree { entries, .. } => {
                    assert_eq!(entries.len(), expected_count)
                }
                other => panic!("the tree parser returned the wrong typed output: {other:?}"),
            }
        }
    }
}

#[cfg(unix)]
#[test]
// Uses separate closed semantic codes for structurally valid H and G tree entries.
fn r3_git_tree_output_parser_uses_role_specific_semantic_codes() {
    let root = TestRoot::new("r3-git-tree-output-semantic-refusal");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let oid = "1111111111111111111111111111111111111111";
    for (mode, object_type) in [
        ("120000", "blob"),
        ("160000", "commit"),
        ("040000", "tree"),
        ("100664", "blob"),
        ("100644", "tree"),
    ] {
        let bytes = r3_git_tree_record_for_test(mode, object_type, oid, b"a");
        assert_eq!(
            r3_git_output_refusal_code(
                &contract.invocations[4],
                r3_git_captured_result(0, &bytes),
                None,
            ),
            R3ReadinessFailureCode::UnsupportedHTreeEntryMode,
        );
        assert_eq!(
            r3_git_output_refusal_code(
                &contract.invocations[11],
                r3_git_captured_result(0, &bytes),
                None,
            ),
            R3ReadinessFailureCode::UnsupportedGTreeEntryMode,
        );
    }
}

#[cfg(unix)]
#[test]
// Applies the approved first-match failure-code order across envelope, status, and bytes.
fn r3_git_exact_output_parser_uses_the_closed_failure_precedence() {
    let root = TestRoot::new("r3-git-exact-output-precedence");
    let contract = r3_git_invocation_contract_for_test(root.path());
    let version = &contract.invocations[0];
    let h_tree = &contract.invocations[4];
    let g_tree = &contract.invocations[11];
    let diff = &contract.invocations[12];

    for state in [
        super::R3GitProcessState::Missing,
        super::R3GitProcessState::Unexpected,
        super::R3GitProcessState::Signaled(9),
        super::R3GitProcessState::TimedOut,
    ] {
        let result = super::R3GitCapturedResult {
            process_state: state,
            stdout: b"git version 2.50.1 (Apple Git-155)\n".to_vec(),
            stderr: Vec::new(),
            framing: Vec::new(),
        };
        assert_eq!(
            r3_git_output_refusal_code(version, result, None),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
    }

    let mut stderr = r3_git_captured_result(1, b"");
    stderr.stderr = b"warning".to_vec();
    assert_eq!(
        r3_git_output_refusal_code(diff, stderr, None),
        R3ReadinessFailureCode::GitAdmissionProcessFailure,
    );
    let mut framing = r3_git_captured_result(0, b"");
    framing.framing = vec![0];
    assert_eq!(
        r3_git_output_refusal_code(diff, framing, None),
        R3ReadinessFailureCode::GitAdmissionProcessFailure,
    );
    assert_eq!(
        r3_git_output_refusal_code(version, r3_git_captured_result(0, &vec![b'x'; 129]), None,),
        R3ReadinessFailureCode::GitAdmissionProcessFailure,
    );
    assert_eq!(
        r3_git_output_refusal_code(diff, r3_git_captured_result(1, b""), None),
        R3ReadinessFailureCode::CleanTreeIdentityMismatch,
    );
    assert_eq!(
        r3_git_output_refusal_code(diff, r3_git_captured_result(1, b"dirty\n"), None),
        R3ReadinessFailureCode::GitAdmissionOutputMismatch,
    );
    assert_eq!(
        r3_git_output_refusal_code(version, r3_git_captured_result(1, b""), None),
        R3ReadinessFailureCode::GitAdmissionProcessFailure,
    );
    assert_eq!(
        r3_git_output_refusal_code(version, r3_git_captured_result(0, b"wrong\n"), None),
        R3ReadinessFailureCode::GitAdmissionOutputMismatch,
    );
    assert_eq!(
        r3_git_output_refusal_code(diff, r3_git_captured_result(2, b"dirty\n"), None),
        R3ReadinessFailureCode::GitAdmissionProcessFailure,
    );

    let valid_tree = r3_git_tree_record_for_test(
        "100644",
        "blob",
        "1111111111111111111111111111111111111111",
        b"a",
    );
    for tree in [h_tree, g_tree] {
        for state in [
            super::R3GitProcessState::Missing,
            super::R3GitProcessState::Unexpected,
            super::R3GitProcessState::Signaled(9),
            super::R3GitProcessState::TimedOut,
        ] {
            let result = super::R3GitCapturedResult {
                process_state: state,
                stdout: valid_tree.clone(),
                stderr: Vec::new(),
                framing: Vec::new(),
            };
            assert_eq!(
                r3_git_output_refusal_code(tree, result, None),
                R3ReadinessFailureCode::GitAdmissionProcessFailure,
            );
        }
        let mut stderr = r3_git_captured_result(0, &valid_tree);
        stderr.stderr = b"warning".to_vec();
        assert_eq!(
            r3_git_output_refusal_code(tree, stderr, None),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
        let mut framing = r3_git_captured_result(0, &valid_tree);
        framing.framing = vec![0];
        assert_eq!(
            r3_git_output_refusal_code(tree, framing, None),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
        assert_eq!(
            r3_git_output_refusal_code(tree, r3_git_captured_result(1, &valid_tree), None),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
        assert_eq!(
            r3_git_output_refusal_code(
                tree,
                r3_git_captured_result(0, &vec![b'x'; 1024 * 1024 + 1]),
                None,
            ),
            R3ReadinessFailureCode::GitAdmissionProcessFailure,
        );
    }

    let unsupported_then_malformed = [
        r3_git_tree_record_for_test(
            "120000",
            "blob",
            "1111111111111111111111111111111111111111",
            b"a",
        ),
        b"malformed\0".to_vec(),
    ]
    .concat();
    for tree in [h_tree, g_tree] {
        assert_eq!(
            r3_git_output_refusal_code(
                tree,
                r3_git_captured_result(0, &unsupported_then_malformed),
                None,
            ),
            R3ReadinessFailureCode::GitAdmissionOutputMismatch,
            "the complete structural pass must precede semantic mode refusal",
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_create_recheck_bind_and_cleanup_without_touching_unrelated_bytes() {
    let root = TestRoot::new("r3-git-temporary-roots-success");
    let history = write_r3_git_history_fixture(root.path(), false);
    let scratch_parent = root.path().join("scratch/cell-current");
    fs::create_dir_all(&scratch_parent)
        .expect("create the fake descriptor-held Git lifecycle parent");
    let unrelated = root.path().join("unrelated-git-lifecycle-marker");
    fs::write(&unrelated, b"must remain unchanged\n")
        .expect("write the unrelated fake lifecycle marker");
    let unrelated_before = fs::read(&unrelated).expect("read the unrelated fake lifecycle marker");

    let mut roots = super::R3GitTemporaryRootsV1::create(&history.anchor.repository)
        .expect("both initially absent fake Git roots create exclusively");
    roots
        .recheck()
        .expect("the retained fake Git roots satisfy their empty and zero-byte invariants");
    let bindings = roots
        .retain_invocation_path_bindings(&history.anchor)
        .expect("only the private Git invocation contract receives descriptor-derived paths");
    assert_eq!(
        bindings.hooks_root.path(),
        scratch_parent.join("readiness-2-git-hooks")
    );
    assert_eq!(
        bindings.git_environment_root.path(),
        scratch_parent.join("readiness-2-git-environment")
    );
    assert_eq!(
        bindings.home.path(),
        scratch_parent.join("readiness-2-git-environment/home")
    );
    assert_eq!(
        bindings.xdg_config_home.path(),
        scratch_parent.join("readiness-2-git-environment/xdg-config-home")
    );
    assert_eq!(
        bindings.git_config_global.path(),
        scratch_parent.join("readiness-2-git-environment/gitconfig")
    );
    assert_eq!(
        roots.hooks_root.root.identity.device, roots.hooks_root.parent.identity.device,
        "the exclusively created hooks root remains on its descriptor-held scratch-parent device"
    );
    assert_eq!(
            roots.environment_root.root.identity.device,
            roots.environment_root.parent.identity.device,
            "the exclusively created Git-environment root remains on its descriptor-held scratch-parent device"
        );
    assert_eq!(
            roots.environment_root.git_config_global.identity.device,
            roots.environment_root.root.identity.device,
            "the retained zero-byte gitconfig remains on its descriptor-held Git-environment-root device"
        );
    let contract = super::R3GitAdmissionInvocationContract::from_validated(
        bindings,
        r3_git_admission_derived_values_for_test(),
    )
    .expect("build the closed fake-only contract from the owned temporary roots");
    let mut executor = super::R3GitFakeExecutor::new(&contract);
    r3_git_advance_fake_executor(&mut executor, &contract, 13);
    executor
        .finish()
        .expect("the simulated 13-call interval remains canonical and process-free");
    assert_eq!(executor.process_launch_count(), 0);
    roots
        .recheck()
        .expect("the retained fake Git roots remain valid after the simulated 13-call interval");
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    roots
        .cleanup()
        .expect("owned fake Git roots remove, sync, and prove absence");
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "successful composite cleanup removes the hooks root before the Git environment root"
    );

    assert!(!scratch_parent.join("readiness-2-git-hooks").exists());
    assert!(!scratch_parent.join("readiness-2-git-environment").exists());
    assert_eq!(
        fs::read(&unrelated).expect("read the unrelated fake lifecycle marker after cleanup"),
        unrelated_before,
        "the descriptor-owned lifecycle never changes unrelated bytes"
    );
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_refuse_every_preexisting_root_before_ownership() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};

    for root_leaf in ["readiness-2-git-hooks", "readiness-2-git-environment"] {
        for kind in [
            "directory",
            "regular file",
            "symlink",
            "dangling symlink",
            "FIFO",
        ] {
            let root = TestRoot::new("r3-git-temporary-roots-preexisting");
            let history = write_r3_git_history_fixture(root.path(), false);
            let scratch_parent = root.path().join("scratch/cell-current");
            fs::create_dir_all(&scratch_parent)
                .expect("create the fake descriptor-held Git lifecycle parent");
            let stale = scratch_parent.join(root_leaf);
            match kind {
                "directory" => fs::create_dir(&stale)
                    .expect("create the stale fake Git temporary-root directory"),
                "regular file" => fs::write(&stale, b"stale\n")
                    .expect("create the stale fake Git temporary-root file"),
                "symlink" => {
                    fs::write(scratch_parent.join("safe-target"), b"safe\n")
                        .expect("create the non-dangling fake symlink target");
                    symlink("safe-target", &stale)
                        .expect("create the stale fake Git temporary-root symlink");
                }
                "dangling symlink" => symlink("missing-target", &stale)
                    .expect("create the stale fake dangling Git temporary-root symlink"),
                "FIFO" => {
                    let stale = std::ffi::CString::new(stale.as_os_str().as_bytes())
                        .expect("the fake FIFO path has no NUL");
                    assert_eq!(unsafe { libc::mkfifo(stale.as_ptr(), 0o600) }, 0);
                }
                _ => unreachable!("the fixed stale object kind is known"),
            }
            let stale_before = test_r3_git_history_object_state(&stale);
            let unrelated = root.path().join("unrelated-preexisting-marker");
            fs::write(&unrelated, b"unchanged\n").expect("write the unrelated marker");
            let unrelated_before = fs::read(&unrelated).expect("read the unrelated marker");

            let refusal = match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
                Ok(_) => {
                    panic!("a pre-marker temporary-root object must refuse before ownership")
                }
                Err(refusal) => refusal,
            };
            assert_eq!(
                refusal.code,
                R3ReadinessFailureCode::StaleAttemptRootPrecondition,
                "all pre-marker temporary-root kinds use the exact stale-attempt code"
            );
            assert_eq!(
                test_r3_git_history_object_state(&stale),
                stale_before,
                "pre-marker refusal leaves the foreign {kind} untouched"
            );
            assert_eq!(
                fs::read(&unrelated).expect("read unrelated marker after refusal"),
                unrelated_before,
                "pre-marker refusal never changes unrelated bytes"
            );
            let other_root = scratch_parent.join(if root_leaf == "readiness-2-git-hooks" {
                "readiness-2-git-environment"
            } else {
                "readiness-2-git-hooks"
            });
            assert!(
                !other_root.exists(),
                "pre-marker refusal never creates the other temporary root"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn r3_git_descriptor_directory_visitor_preserves_retained_cursor_across_two_scans() {
    let root = TestRoot::new("r3-descriptor-directory-visitor-cursor");
    let nonempty = root.path().join("nonempty");
    let empty = root.path().join("empty");
    fs::create_dir(&nonempty).expect("create the nonempty visitor fixture directory");
    fs::create_dir(&empty).expect("create the empty visitor fixture directory");
    fs::write(nonempty.join("alpha"), b"alpha\n")
        .expect("write the first nonempty visitor fixture entry");
    fs::write(nonempty.join("beta"), b"beta\n")
        .expect("write the second nonempty visitor fixture entry");

    let nonempty = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &nonempty,
        "test-only nonempty R3 descriptor visitor directory",
    )
    .expect("retain the nonempty visitor directory descriptor");
    let empty = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &empty,
        "test-only empty R3 descriptor visitor directory",
    )
    .expect("retain the empty visitor directory descriptor");
    let scan = |directory: &super::FixedRepositoryDescriptor, label: &str| {
        let mut names = Vec::new();
        super::r3_visit_descriptor_directory_entries(directory, label, |name| {
            if name != b"." && name != b".." {
                names.push(name.to_vec());
            }
            Ok(())
        })
        .expect("the retained descriptor enumerates through an independent cursor");
        names.sort();
        names
    };

    assert_eq!(
        scan(&nonempty, "test-only first nonempty visitor scan"),
        vec![b"alpha".to_vec(), b"beta".to_vec()],
        "the first scan observes each non-dot nonempty entry"
    );
    assert_eq!(
        scan(&nonempty, "test-only second nonempty visitor scan"),
        vec![b"alpha".to_vec(), b"beta".to_vec()],
        "the first scan cannot advance the retained nonempty descriptor cursor to EOF"
    );
    assert_eq!(
        scan(&empty, "test-only first empty visitor scan"),
        Vec::<Vec<u8>>::new(),
        "the first empty scan observes no non-dot entries"
    );
    assert_eq!(
        scan(&empty, "test-only second empty visitor scan"),
        Vec::<Vec<u8>>::new(),
        "the first empty scan cannot change the retained empty descriptor cursor"
    );
}

#[cfg(unix)]
fn create_r3_git_temporary_roots_fixture(
    root: &Path,
) -> (
    TestR3GitHistoryFixture,
    super::R3GitTemporaryRootsV1,
    PathBuf,
) {
    let history = write_r3_git_history_fixture(root, false);
    let scratch_parent = root.join("scratch/cell-current");
    fs::create_dir_all(&scratch_parent)
        .expect("create the fake descriptor-held Git lifecycle parent");
    let temporary_roots = super::R3GitTemporaryRootsV1::create(&history.anchor.repository)
        .expect("the initially absent fake Git temporary roots create");
    (history, temporary_roots, scratch_parent)
}

#[cfg(unix)]
fn create_r3_git_temporary_roots_parent_fixture(root: &Path) -> (TestR3GitHistoryFixture, PathBuf) {
    let history = write_r3_git_history_fixture(root, false);
    let scratch_parent = root.join("scratch/cell-current");
    fs::create_dir_all(&scratch_parent)
        .expect("create the fake descriptor-held Git lifecycle parent");
    (history, scratch_parent)
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_creation_guard_cleans_each_created_directory_before_retention() {
    for (leaf, expected_code) in [
        (
            super::R3_GIT_HOOKS_ROOT_LEAF,
            R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        ),
        (
            super::R3_GIT_ENVIRONMENT_ROOT_LEAF,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            super::R3_GIT_HOME_LEAF,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            super::R3_GIT_XDG_CONFIG_HOME_LEAF,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
    ] {
        let root = TestRoot::new("r3-git-temporary-roots-creation-guard");
        let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
        let before = history.preserved_state();
        let refusal = {
            let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
                leaf,
                super::R3GitDirectoryCreationTestFailureMode::FailAfterMkdir,
            );
            match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
                Ok(_) => panic!("the injected {leaf} post-mkdir setup failure must refuse"),
                Err(refusal) => refusal,
            }
        };
        assert_eq!(
            refusal.code, expected_code,
            "the injected {leaf} failure keeps the exact private owner code"
        );
        assert!(
            !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists(),
            "the injected {leaf} failure leaves no hooks root behind"
        );
        assert!(
            !scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
            "the injected {leaf} failure leaves no environment root behind"
        );
        assert_eq!(
            history.preserved_state(),
            before,
            "the injected {leaf} failure never changes Git, release, index, or worktree bytes"
        );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_hooks_setup_cleanup_failure_prefers_cleanup_and_keeps_setup_detail() {
    let root = TestRoot::new("r3-git-temporary-roots-hooks-setup-cleanup-precedence");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_HOOKS_ROOT_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::ReplaceCreatedThenFailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected hooks setup and cleanup failures must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the first hooks cleanup failure is the top-level private code"
    );
    let prior = refusal
        .prior_setup_failure
        .expect("the original hooks setup failure remains private evidence");
    assert_eq!(
        prior.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the retained prior setup code identifies the hooks setup boundary"
    );
    assert!(prior.detail.contains("test-only injected"));
    assert!(
        refusal.secondary_cleanup_failures.is_empty(),
        "there is no later independent cleanup failure after the hooks replacement"
    );
    let foreign_hooks = scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF);
    assert!(
        foreign_hooks.exists(),
        "the foreign hooks replacement remains present"
    );
    assert!(
        !scratch_parent
            .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
            .exists(),
        "hooks setup refusal never creates the environment root"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_environment_setup_partial_cleanup_keeps_ordered_evidence() {
    let root = TestRoot::new("r3-git-temporary-roots-environment-setup-cleanup-precedence");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_XDG_CONFIG_HOME_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::ReplaceCreatedThenFailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected XDG setup and cleanup failures must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "the first XDG cleanup failure is the top-level private code"
    );
    let prior = refusal
        .prior_setup_failure
        .expect("the original XDG setup failure remains private evidence");
    assert_eq!(
        prior.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(prior.detail.contains("test-only injected"));
    assert_eq!(
        refusal
            .secondary_cleanup_failures
            .iter()
            .map(|failure| failure.code)
            .collect::<Vec<_>>(),
        vec![R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch],
        "the later environment-root cleanup failure follows the first XDG cleanup failure"
    );
    assert!(refusal.secondary_cleanup_failures[0]
        .detail
        .contains("R3 Git environment root"));
    let environment = scratch_parent.join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF);
    assert!(
        !environment.join(super::R3_GIT_HOME_LEAF).exists(),
        "partial cleanup still removes the independently owned HOME root"
    );
    assert!(
        environment
            .join(super::R3_GIT_XDG_CONFIG_HOME_LEAF)
            .exists(),
        "the foreign XDG replacement remains untouched"
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists(),
        "the later hooks cleanup still runs after the environment refusal"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_environment_setup_then_hooks_cleanup_keeps_both_failures() {
    let root = TestRoot::new("r3-git-temporary-roots-environment-hooks-cleanup-precedence");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_ENVIRONMENT_ROOT_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::ReplaceHooksThenFailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected environment and hooks cleanup failures must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the later hooks cleanup failure becomes the top-level private code"
    );
    let prior = refusal
        .prior_setup_failure
        .expect("the original environment setup failure remains private evidence");
    assert_eq!(
        prior.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(prior.detail.contains("test-only injected"));
    assert!(refusal.secondary_cleanup_failures.is_empty());
    let foreign_hooks = scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF);
    assert!(
        foreign_hooks.exists(),
        "the foreign hooks replacement remains present"
    );
    assert!(
        !scratch_parent
            .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
            .exists(),
        "the failed environment setup guard removes only its owned root"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_gitconfig_creation_guard_cleans_before_retention() {
    let root = TestRoot::new("r3-git-temporary-roots-gitconfig-creation-guard");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let refusal = {
        let _injection = super::r3_git_test_inject_regular_file_creation_failure_after_open(
            super::R3_GIT_GLOBAL_CONFIG_LEAF,
            super::R3GitRegularFileCreationTestFailureMode::FailAfterOpen,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected gitconfig post-open setup failure must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "the gitconfig setup failure keeps the private environment identity code"
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists(),
        "the failed gitconfig setup cleans the independently owned hooks root"
    );
    assert!(
        !scratch_parent
            .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
            .exists(),
        "the guard cleans the created gitconfig before partial environment cleanup"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_gitconfig_creation_guard_preserves_replacement_and_records_cleanup() {
    let root = TestRoot::new("r3-git-temporary-roots-gitconfig-replacement-guard");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let refusal = {
        let _injection = super::r3_git_test_inject_regular_file_creation_failure_after_open(
            super::R3_GIT_GLOBAL_CONFIG_LEAF,
            super::R3GitRegularFileCreationTestFailureMode::ReplaceCreatedThenFailAfterOpen,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => {
                panic!("the injected gitconfig replacement and setup failure must refuse")
            }
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "the first gitconfig cleanup identity failure is the top-level private code"
    );
    let prior = refusal
        .prior_setup_failure
        .expect("the original gitconfig setup failure remains private evidence");
    assert_eq!(
        prior.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(prior.detail.contains("test-only injected"));
    assert_eq!(
        refusal
            .secondary_cleanup_failures
            .iter()
            .map(|failure| failure.code)
            .collect::<Vec<_>>(),
        vec![R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch],
        "the later nonempty environment-root cleanup failure follows the guard failure"
    );
    let environment = scratch_parent.join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF);
    let foreign_gitconfig = environment.join(super::R3_GIT_GLOBAL_CONFIG_LEAF);
    assert!(
        foreign_gitconfig.exists(),
        "the foreign gitconfig replacement remains untouched"
    );
    assert_eq!(
        fs::metadata(&foreign_gitconfig)
            .expect("inspect the foreign gitconfig replacement")
            .len(),
        0,
        "the guard does not change the foreign zero-byte replacement"
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists(),
        "the later independent hooks cleanup still runs"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_environment_setup_cleans_hooks_before_environment() {
    let root = TestRoot::new("r3-git-temporary-roots-hooks-before-environment");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_environment_setup_failure_after_children(
            super::R3GitEnvironmentSetupTestFailureMode::FailAfterChildrenRetained,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected environment setup failure must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "the composite cleans hooks before the owned partial Git environment"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "successful cleanup retains the original environment setup failure"
    );
    assert!(
        refusal.prior_setup_failure.is_none(),
        "successful cleanup does not replace the setup failure with a cleanup detail"
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists()
            && !scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
        "both private roots are absent after the ordered successful cleanup"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_environment_root_guard_defers_cleanup_until_after_hooks() {
    let root = TestRoot::new("r3-git-temporary-roots-environment-root-guard-order");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_ENVIRONMENT_ROOT_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::FailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => {
                panic!("the injected environment-root post-mkdir setup failure must refuse")
            }
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "the environment-root creation guard rolls back only after hooks cleanup"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists()
            && !scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
        "the ordered successful rollback removes both owned roots"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_home_guard_defers_cleanup_until_after_hooks() {
    let root = TestRoot::new("r3-git-temporary-roots-home-guard-order");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_HOME_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::FailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected HOME post-mkdir setup failure must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "the HOME creation guard rolls back only after hooks cleanup"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists()
            && !scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
        "the ordered successful rollback removes both owned roots"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_xdg_guard_defers_cleanup_until_after_hooks() {
    let root = TestRoot::new("r3-git-temporary-roots-xdg-guard-order");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_XDG_CONFIG_HOME_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::FailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => {
                panic!("the injected XDG_CONFIG_HOME post-mkdir setup failure must refuse")
            }
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "the XDG_CONFIG_HOME creation guard rolls back only after hooks cleanup"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists()
            && !scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
        "the ordered successful rollback removes both owned roots"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_gitconfig_guard_defers_cleanup_until_after_hooks() {
    let root = TestRoot::new("r3-git-temporary-roots-gitconfig-guard-order");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_regular_file_creation_failure_after_open(
            super::R3_GIT_GLOBAL_CONFIG_LEAF,
            super::R3GitRegularFileCreationTestFailureMode::FailAfterOpen,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected gitconfig post-open setup failure must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "the gitconfig creation guard rolls back only after hooks cleanup"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(
        !scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists()
            && !scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
        "the ordered successful rollback removes both owned roots"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_deferred_environment_guard_failure_keeps_hooks_cleanup_first() {
    let root = TestRoot::new("r3-git-temporary-roots-deferred-guard-dual-cleanup");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_directory_creation_failure_after_mkdir(
            super::R3_GIT_ENVIRONMENT_ROOT_LEAF,
            super::R3GitDirectoryCreationTestFailureMode::ReplaceHooksAndCreatedThenFailAfterMkdir,
        );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected dual cleanup failure must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "the hooks cleanup starts before the deferred foreign-environment rollback"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the first cleanup failure is the hooks-root identity failure"
    );
    let prior = refusal
        .prior_setup_failure
        .expect("the original environment setup failure remains private evidence");
    assert_eq!(
        prior.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert_eq!(
        refusal.secondary_cleanup_failures[0].code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "the later deferred environment cleanup failure remains ordered secondary evidence"
    );
    assert!(
        scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF).exists()
            && scratch_parent
                .join(super::R3_GIT_ENVIRONMENT_ROOT_LEAF)
                .exists(),
        "the foreign hook and environment-root replacements remain untouched"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_environment_setup_cleanup_failure_keeps_hooks_first() {
    let root = TestRoot::new("r3-git-temporary-roots-hooks-before-environment-failure");
    let (history, scratch_parent) = create_r3_git_temporary_roots_parent_fixture(root.path());
    let before = history.preserved_state();
    let cleanup_order = super::r3_git_test_capture_temporary_roots_cleanup_order();
    let refusal = {
        let _injection = super::r3_git_test_inject_environment_setup_failure_after_children(
                super::R3GitEnvironmentSetupTestFailureMode::
                    ReplaceHooksAndGitconfigThenFailAfterChildrenRetained,
            );
        match super::R3GitTemporaryRootsV1::create(&history.anchor.repository) {
            Ok(_) => panic!("the injected dual-root cleanup failure must refuse"),
            Err(refusal) => refusal,
        }
    };
    assert_eq!(
        cleanup_order.steps(),
        vec![
            super::R3GitTemporaryRootsCleanupStep::Hooks,
            super::R3GitTemporaryRootsCleanupStep::Environment,
        ],
        "a hooks cleanup failure does not skip or move partial environment cleanup"
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the first cleanup failure is the hooks-root identity failure"
    );
    let prior = refusal
        .prior_setup_failure
        .expect("the original environment setup failure remains private evidence");
    assert_eq!(
        prior.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
    );
    assert!(prior.detail.contains("test-only injected"));
    assert_eq!(
        refusal.secondary_cleanup_failures[0].code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "the later environment cleanup failure is kept after the hooks failure"
    );
    let hooks = scratch_parent.join(super::R3_GIT_HOOKS_ROOT_LEAF);
    let gitconfig = scratch_parent.join(format!(
        "{}/{}",
        super::R3_GIT_ENVIRONMENT_ROOT_LEAF,
        super::R3_GIT_GLOBAL_CONFIG_LEAF
    ));
    assert!(
        hooks.exists(),
        "the foreign hooks replacement remains untouched"
    );
    assert!(
        gitconfig.exists(),
        "the foreign gitconfig replacement remains untouched"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_recheck_refuses_postownership_shape_and_identity_changes() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};

    for (label, expected_code) in [
        (
            "hooks extra",
            R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        ),
        (
            "environment extra",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "HOME extra",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "gitconfig mutation",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "HOME replacement",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "gitconfig FIFO replacement",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
    ] {
        let root = TestRoot::new("r3-git-temporary-roots-postownership");
        let (history, roots, scratch_parent) = create_r3_git_temporary_roots_fixture(root.path());
        let before = history.preserved_state();
        let hooks = scratch_parent.join("readiness-2-git-hooks");
        let environment = scratch_parent.join("readiness-2-git-environment");
        match label {
            "hooks extra" => fs::write(hooks.join("foreign"), b"foreign\n")
                .expect("add the hostile hooks-root entry"),
            "environment extra" => fs::write(environment.join("foreign"), b"foreign\n")
                .expect("add the hostile environment-root entry"),
            "HOME extra" => fs::write(environment.join("home/foreign"), b"foreign\n")
                .expect("add the hostile HOME entry"),
            "gitconfig mutation" => fs::write(environment.join("gitconfig"), b"nonempty\n")
                .expect("mutate the zero-byte private Git config"),
            "HOME replacement" => {
                let home = environment.join("home");
                fs::rename(&home, environment.join("home-held"))
                    .expect("move the retained fake HOME directory aside");
                symlink("foreign-target", &home)
                    .expect("replace the retained fake HOME directory with a symlink");
            }
            "gitconfig FIFO replacement" => {
                let gitconfig = environment.join("gitconfig");
                fs::remove_file(&gitconfig)
                    .expect("remove the retained fake Git config before replacement");
                let gitconfig = std::ffi::CString::new(gitconfig.as_os_str().as_bytes())
                    .expect("the fake Git config FIFO path has no NUL");
                assert_eq!(unsafe { libc::mkfifo(gitconfig.as_ptr(), 0o600) }, 0);
            }
            _ => unreachable!("the fixed post-ownership mutation label is known"),
        }
        let refusal = match roots.recheck() {
            Ok(()) => panic!("the hostile {label} mutation must refuse"),
            Err(refusal) => refusal,
        };
        assert_eq!(
            refusal.code, expected_code,
            "post-ownership {label} uses the exact owned-root identity code"
        );
        assert_eq!(
                history.preserved_state(),
                before,
                "the private temporary-root recheck never changes Git, worktree, release, or index bytes"
            );
    }
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_recheck_requires_cloexec_for_every_retained_descriptor() {
    use std::os::unix::io::AsRawFd;

    for (label, expected_code) in [
        (
            "hooks scratch parent",
            R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        ),
        (
            "hooks root",
            R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        ),
        (
            "environment scratch parent",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "environment root",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "HOME",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "XDG_CONFIG_HOME",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
        (
            "gitconfig",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
    ] {
        let root = TestRoot::new("r3-git-temporary-roots-cloexec");
        let (history, roots, _scratch_parent) = create_r3_git_temporary_roots_fixture(root.path());
        let before = history.preserved_state();
        let descriptor = match label {
            "hooks scratch parent" => &roots.hooks_root.parent.descriptor.directory,
            "hooks root" => &roots.hooks_root.root.descriptor.directory,
            "environment scratch parent" => &roots.environment_root.parent.descriptor.directory,
            "environment root" => &roots.environment_root.root.descriptor.directory,
            "HOME" => &roots.environment_root.home.descriptor.directory,
            "XDG_CONFIG_HOME" => &roots.environment_root.xdg_config_home.descriptor.directory,
            "gitconfig" => &roots.environment_root.git_config_global.file,
            _ => unreachable!("the fixed retained descriptor label is known"),
        };
        let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0, "read the retained {label} descriptor flags");
        assert_eq!(
            unsafe {
                libc::fcntl(
                    descriptor.as_raw_fd(),
                    libc::F_SETFD,
                    flags & !libc::FD_CLOEXEC,
                )
            },
            0,
            "clear FD_CLOEXEC only in the fake descriptor test"
        );
        let refusal = match roots.recheck() {
            Ok(()) => panic!("a retained {label} descriptor without FD_CLOEXEC must refuse"),
            Err(refusal) => refusal,
        };
        assert_eq!(refusal.code, expected_code);
        assert_eq!(history.preserved_state(), before);
    }
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_cleanup_preserves_foreign_environment_and_finishes_hooks_cleanup() {
    let root = TestRoot::new("r3-git-temporary-roots-partial-cleanup");
    let (history, mut roots, scratch_parent) = create_r3_git_temporary_roots_fixture(root.path());
    let before = history.preserved_state();
    let hooks = scratch_parent.join("readiness-2-git-hooks");
    let environment = scratch_parent.join("readiness-2-git-environment");
    let foreign = environment.join("foreign");
    fs::write(&foreign, b"foreign environment entry\n")
        .expect("insert the foreign environment entry after ownership");
    let foreign_before = fs::read(&foreign).expect("read foreign environment entry");

    let refusal = match roots.cleanup() {
        Ok(()) => panic!("nonempty owned environment root must refuse cleanup"),
        Err(refusal) => refusal,
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        "post-ownership nonempty environment state is an identity refusal"
    );
    assert!(
        !hooks.exists(),
        "the first owned hooks cleanup still completes before the later environment refusal"
    );
    assert_eq!(
        fs::read(&foreign).expect("read foreign environment entry after refused cleanup"),
        foreign_before,
        "cleanup never deletes a foreign environment entry"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_cleanup_refuses_foreign_root_replacements() {
    for (label, expected_code) in [
        (
            "hooks",
            R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        ),
        (
            "environment",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ),
    ] {
        let root = TestRoot::new("r3-git-temporary-roots-foreign-replacement");
        let (history, mut roots, scratch_parent) =
            create_r3_git_temporary_roots_fixture(root.path());
        let before = history.preserved_state();
        let leaf = if label == "hooks" {
            "readiness-2-git-hooks"
        } else {
            "readiness-2-git-environment"
        };
        let owned = scratch_parent.join(leaf);
        let moved = scratch_parent.join(format!("{leaf}-owned-held"));
        fs::rename(&owned, &moved).expect("move the descriptor-owned fake root aside");
        fs::create_dir(&owned).expect("create the foreign replacement root");
        let foreign = owned.join("foreign-replacement");
        fs::write(&foreign, b"foreign replacement\n")
            .expect("write the foreign replacement payload");
        let foreign_before = fs::read(&foreign).expect("read foreign replacement payload");

        let refusal = match roots.cleanup() {
            Ok(()) => panic!("the foreign {label} root replacement must refuse cleanup"),
            Err(refusal) => refusal,
        };
        assert_eq!(refusal.code, expected_code);
        assert_eq!(
            fs::read(&foreign).expect("read foreign replacement payload after refusal"),
            foreign_before,
            "cleanup leaves the foreign {label} replacement untouched"
        );
        assert_eq!(history.preserved_state(), before);
    }
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_final_removal_refuses_same_type_foreign_replacements() {
    let root = TestRoot::new("r3-git-temporary-roots-final-directory-replacement");
    let (history, roots, scratch_parent) = create_r3_git_temporary_roots_fixture(root.path());
    let before = history.preserved_state();
    let hooks = scratch_parent.join("readiness-2-git-hooks");
    fs::rename(&hooks, scratch_parent.join("owned-hooks-held"))
        .expect("move the owned hooks root away before a same-type replacement");
    fs::create_dir(&hooks).expect("create the foreign same-type hooks replacement");
    let foreign_before = test_r3_git_history_object_state(&hooks);

    let removal = match super::r3_git_unlinkat_owned_directory(
        &roots.hooks_root.parent,
        "readiness-2-git-hooks",
        &roots.hooks_root.root,
        "test-only final hooks removal",
    ) {
        Ok(()) => {
            panic!("the final name-based hooks removal must refuse a same-type replacement")
        }
        Err(removal) => removal,
    };
    let refusal = removal.into_refusal(
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
    );
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the final directory-removal boundary classifies a same-type replacement as identity loss"
    );
    assert_eq!(
        test_r3_git_history_object_state(&hooks),
        foreign_before,
        "the final directory-removal boundary leaves the foreign same-type root untouched"
    );
    assert_eq!(history.preserved_state(), before);

    let root = TestRoot::new("r3-git-temporary-roots-final-file-replacement");
    let (history, roots, scratch_parent) = create_r3_git_temporary_roots_fixture(root.path());
    let before = history.preserved_state();
    let gitconfig = scratch_parent.join("readiness-2-git-environment/gitconfig");
    fs::rename(
        &gitconfig,
        scratch_parent.join("readiness-2-git-environment/gitconfig-owned-held"),
    )
    .expect("move the owned gitconfig away before a same-type replacement");
    fs::write(&gitconfig, b"").expect("create the foreign zero-byte same-type gitconfig");
    let foreign_before = test_r3_git_history_object_state(&gitconfig);

    let removal = match super::r3_git_unlinkat_owned_regular_file(
        &roots.environment_root.root,
        "gitconfig",
        &roots.environment_root.git_config_global,
        "test-only final gitconfig removal",
    ) {
        Ok(()) => {
            panic!("the final name-based gitconfig removal must refuse a same-type replacement")
        }
        Err(removal) => removal,
    };
    let refusal = removal.into_refusal(
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
    );
    assert_eq!(
            refusal.code,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
            "the final regular-file removal boundary classifies a same-type replacement as identity loss"
        );
    assert_eq!(
        test_r3_git_history_object_state(&gitconfig),
        foreign_before,
        "the final regular-file removal boundary leaves the foreign same-type file untouched"
    );
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
#[test]
fn r3_git_temporary_roots_cleanup_keeps_ordered_primary_and_secondary_failures() {
    let root = TestRoot::new("r3-git-temporary-roots-ordered-cleanup-failures");
    let (history, mut roots, scratch_parent) = create_r3_git_temporary_roots_fixture(root.path());
    let before = history.preserved_state();
    let hooks = scratch_parent.join("readiness-2-git-hooks");
    let environment = scratch_parent.join("readiness-2-git-environment");
    let gitconfig = environment.join("gitconfig");
    let home = environment.join("home");
    let xdg_config_home = environment.join("xdg-config-home");

    fs::rename(&hooks, scratch_parent.join("owned-hooks-held"))
        .expect("move the owned hooks root away before a foreign replacement");
    fs::create_dir(&hooks).expect("create the foreign hooks replacement");
    let hooks_before = test_r3_git_history_object_state(&hooks);

    fs::rename(&gitconfig, environment.join("gitconfig-owned-held"))
        .expect("move the owned gitconfig away before a foreign replacement");
    fs::write(&gitconfig, b"").expect("create the foreign same-type gitconfig replacement");
    let gitconfig_before = test_r3_git_history_object_state(&gitconfig);

    fs::rename(&home, environment.join("home-owned-held"))
        .expect("move the owned HOME root away before a foreign replacement");
    fs::create_dir(&home).expect("create the foreign same-type HOME replacement");
    let home_before = test_r3_git_history_object_state(&home);

    let refusal = match roots.cleanup() {
        Ok(()) => panic!("independent hooks/config/HOME ownership loss must refuse cleanup"),
        Err(refusal) => refusal,
    };
    assert_eq!(
        refusal.code,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        "the hooks lifecycle remains the first cleanup failure"
    );
    let secondary = refusal
        .secondary_cleanup_failures
        .iter()
        .map(|failure| (failure.code, failure.detail.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        secondary.iter().map(|(code, _)| *code).collect::<Vec<_>>(),
        vec![
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ],
        "config, HOME, then nonempty environment-root cleanup failures remain ordered behind hooks"
    );
    assert!(secondary[0].1.contains("Git global configuration file"));
    assert!(secondary[1].1.contains("Git HOME root"));
    assert!(secondary[2].1.contains("Git environment root"));
    assert!(
        !xdg_config_home.exists(),
        "environment cleanup still removes the later independently owned XDG root"
    );
    assert!(
        environment.exists(),
        "foreign config and HOME keep the environment root present"
    );
    assert_eq!(test_r3_git_history_object_state(&hooks), hooks_before);
    assert_eq!(
        test_r3_git_history_object_state(&gitconfig),
        gitconfig_before
    );
    assert_eq!(test_r3_git_history_object_state(&home), home_before);
    assert_eq!(history.preserved_state(), before);
}

#[cfg(unix)]
struct TestReleaseExecutableFixture {
    executable: PathBuf,
    bytes: Vec<u8>,
    sha256: FixedSha256,
}

#[cfg(unix)]
fn write_r3_release_executable_fixture(root: &Path) -> TestReleaseExecutableFixture {
    let executable = r3_release_executable(root);
    write_r3_release_anchor_fixture(root);
    let bytes = (0..super::R3_RELEASE_EXECUTABLE_STREAM_BUFFER_BYTES + 17)
        .map(|index| (index % 239) as u8)
        .collect::<Vec<_>>();
    fs::write(&executable, &bytes).expect("write the fake streamed release executable");
    set_test_release_executable_mode(&executable, 0o755);
    let sha256 = FixedSha256::try_new(sha256(&bytes), "test-only R3 release executable SHA-256")
        .expect("the fake release executable SHA-256 is lowercase hexadecimal");
    TestReleaseExecutableFixture {
        executable,
        bytes,
        sha256,
    }
}

#[cfg(unix)]
fn retain_r3_release_executable_fixture(
    fixture: &TestReleaseExecutableFixture,
) -> super::R3ReleaseExecutableBinding {
    retain_r3_release_executable_fixture_result(fixture)
        .expect("the unchanged fake R3 release executable identity retains")
}

#[cfg(unix)]
fn retain_r3_release_executable_fixture_result(
    fixture: &TestReleaseExecutableFixture,
) -> Result<super::R3ReleaseExecutableBinding> {
    let anchor = super::resolve_r3_repository_anchor_for_test(&fixture.executable)?;
    let expectation = super::R3ReleaseExecutableExpectation::for_test(
        fixture.executable.clone(),
        fixture.bytes.len() as u64,
        fixture.sha256.clone(),
    )?;
    super::R3ReleaseExecutableBinding::retain_for_test(&anchor, expectation)
}

#[cfg(unix)]
fn set_test_release_executable_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .expect("inspect fake release executable permissions")
        .permissions();
    permissions.set_mode(mode);
    fs::set_permissions(path, permissions).expect("set fake release executable permissions");
}

#[cfg(unix)]
fn assert_r3_release_executable_descriptors_are_cloexec(
    retained: &super::R3ReleaseExecutableBinding,
) {
    use std::os::unix::io::AsRawFd;

    for descriptor in [
        &retained.repository.directory,
        &retained.target.directory,
        &retained.release.directory,
        &retained.file,
    ] {
        let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFD) };
        assert!(
            flags >= 0,
            "read retained release-executable descriptor flags"
        );
        assert_ne!(
            flags & libc::FD_CLOEXEC,
            0,
            "every retained release-executable descriptor has FD_CLOEXEC"
        );
    }
}

#[cfg(unix)]
struct TestProvisionedSourceFixture {
    repository_root: PathBuf,
    provisioned_root: PathBuf,
    policy: super::R3ProvisionedSourcePolicy,
    entries: Vec<(String, Vec<u8>)>,
}

#[cfg(unix)]
impl TestProvisionedSourceFixture {
    fn entry_path(&self, index: usize) -> PathBuf {
        self.provisioned_root.join(&self.entries[index].0)
    }
}

#[cfg(unix)]
fn write_r3_provisioned_source_fixture(root: &Path) -> TestProvisionedSourceFixture {
    let entries = vec![
        (
            "hd/cells/inv/synthetic_inv.spice".to_owned(),
            (0..super::R3_PROVISIONED_SOURCE_STREAM_BUFFER_BYTES + 17)
                .map(|index| (index % 251) as u8)
                .collect::<Vec<_>>(),
        ),
        (
            "pr/cells/nfet_01v8/synthetic_tt.spice".to_owned(),
            b"* synthetic TT source\n.model n bsim4\n".to_vec(),
        ),
        (
            "orfs/flow/platforms/sky130hd/lib/synthetic_tt.lib".to_owned(),
            b"library (synthetic_tt) { }\n".to_vec(),
        ),
    ];
    let policy =
        super::R3ProvisionedSourcePolicy::for_test("test-native-source-candidate-r3/", &entries)
            .expect("the fake provisioned-source policy is internally valid");
    let provisioned_root = root.join(policy.provisioned_root_relative_path.as_path());
    write_source_files(&provisioned_root, &entries);
    TestProvisionedSourceFixture {
        repository_root: root.to_path_buf(),
        provisioned_root,
        policy,
        entries,
    }
}

#[cfg(unix)]
fn retain_r3_provisioned_source_fixture(
    fixture: &TestProvisionedSourceFixture,
) -> super::R3ProvisionedSourceRoot {
    retain_r3_provisioned_source_fixture_result(fixture)
        .expect("the unchanged fake provisioned source root retains")
}

#[cfg(unix)]
fn retain_r3_provisioned_source_fixture_result(
    fixture: &TestProvisionedSourceFixture,
) -> Result<super::R3ProvisionedSourceRoot> {
    let repository = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &fixture.repository_root,
        "test-only R3 provisioned-source repository",
    )?;
    super::R3ProvisionedSourceRoot::retain_for_test(&repository, fixture.policy.clone())
}

#[cfg(unix)]
fn assert_r3_provisioned_source_descriptors_are_cloexec(retained: &super::R3ProvisionedSourceRoot) {
    use std::os::unix::io::AsRawFd;

    for descriptor in std::iter::once(&retained.repository.directory)
        .chain(std::iter::once(&retained.root.directory))
        .chain(
            retained
                .directories
                .iter()
                .map(|directory| &directory.directory.directory),
        )
        .chain(retained.files.iter().map(|file| &file.file))
    {
        let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFD) };
        assert!(
            flags >= 0,
            "read retained provisioned-source descriptor flags"
        );
        assert_ne!(
            flags & libc::FD_CLOEXEC,
            0,
            "every retained provisioned-source descriptor has FD_CLOEXEC"
        );
    }
}

#[cfg(unix)]
struct TestNativeSourceProvisioningFixture {
    repository_root: PathBuf,
    audited_origin_literal: String,
    origin_root: PathBuf,
    provisioned_root: PathBuf,
    policy: super::R3ProvisionedSourcePolicy,
    entries: Vec<(String, Vec<u8>)>,
}

#[cfg(unix)]
impl TestNativeSourceProvisioningFixture {
    fn origin_entry_path(&self, index: usize) -> PathBuf {
        self.origin_root.join(&self.entries[index].0)
    }
}

#[cfg(unix)]
fn write_r3_native_source_provisioning_fixture(root: &Path) -> TestNativeSourceProvisioningFixture {
    let entries = vec![
        (
            "hd/cells/inv/synthetic_inv.spice".to_owned(),
            (0..super::R3_PROVISIONED_SOURCE_STREAM_BUFFER_BYTES + 17)
                .map(|index| (index % 251) as u8)
                .collect::<Vec<_>>(),
        ),
        (
            "pr/cells/nfet_01v8/synthetic_tt.spice".to_owned(),
            b"* synthetic TT source\n.model n bsim4\n".to_vec(),
        ),
        (
            "orfs/flow/platforms/sky130hd/lib/synthetic_tt.lib".to_owned(),
            b"library (synthetic_tt) { }\n".to_vec(),
        ),
    ];
    let audited_origin_literal = "test-native-source-audited-origin/".to_owned();
    let policy =
        super::R3ProvisionedSourcePolicy::for_test("test-native-source-candidate-r3/", &entries)
            .expect("the fake native-source provisioning policy is internally valid");
    let origin_root = root.join(audited_origin_literal.trim_end_matches('/'));
    let provisioned_root = root.join(policy.provisioned_root_relative_path.as_path());
    write_source_files(&origin_root, &entries);
    TestNativeSourceProvisioningFixture {
        repository_root: root.to_path_buf(),
        audited_origin_literal,
        origin_root,
        provisioned_root,
        policy,
        entries,
    }
}

#[cfg(unix)]
struct TestNativeSourceSnapshotFixture {
    repository_root: PathBuf,
    provisioned_root_path: PathBuf,
    snapshot_root_path: PathBuf,
    provisioned_policy: super::R3ProvisionedSourcePolicy,
    snapshot_policy: super::NativeSourceSnapshotPolicyV1,
    entries: Vec<(String, Vec<u8>)>,
}

#[cfg(unix)]
impl TestNativeSourceSnapshotFixture {
    fn provisioned_entry_path(&self, index: usize) -> PathBuf {
        self.provisioned_root_path.join(&self.entries[index].0)
    }
}

#[cfg(unix)]
fn write_r3_native_source_snapshot_fixture(root: &Path) -> TestNativeSourceSnapshotFixture {
    let source = write_r3_provisioned_source_fixture(root);
    let snapshot_policy = super::NativeSourceSnapshotPolicyV1::for_test(
        &source.policy,
        "scratch/cell-current/test-readiness-2-source-snapshot/",
    )
    .expect("the fake R3 source snapshot policy is internally valid");
    let snapshot_root_path = root.join(
        snapshot_policy
            .source_snapshot_root_relative_path
            .trim_end_matches('/'),
    );
    fs::create_dir_all(
        snapshot_root_path
            .parent()
            .expect("the fake R3 snapshot root has a scratch/cell-current parent"),
    )
    .expect("create the fake descriptor-held scratch/cell-current parent");
    TestNativeSourceSnapshotFixture {
        repository_root: source.repository_root,
        provisioned_root_path: source.provisioned_root,
        snapshot_root_path,
        provisioned_policy: source.policy,
        snapshot_policy,
        entries: source.entries,
    }
}

#[cfg(unix)]
fn retain_r3_native_source_snapshot_fixture_source(
    fixture: &TestNativeSourceSnapshotFixture,
) -> Result<super::R3ProvisionedSourceRoot> {
    let repository = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &fixture.repository_root,
        "test-only R3 native-source snapshot repository",
    )?;
    super::R3ProvisionedSourceRoot::retain_for_test(&repository, fixture.provisioned_policy.clone())
}

#[cfg(unix)]
fn create_r3_native_source_snapshot_fixture(
    fixture: &TestNativeSourceSnapshotFixture,
) -> Result<super::NativeSourceSnapshotV1> {
    super::NativeSourceSnapshotV1::create_for_test(
        retain_r3_native_source_snapshot_fixture_source(fixture)?,
        fixture.snapshot_policy.clone(),
    )
}

#[cfg(unix)]
fn create_r3_native_source_snapshot_fixture_with_fault(
    fixture: &TestNativeSourceSnapshotFixture,
    fault: super::R3NativeSourceSnapshotTestFault,
) -> Result<super::NativeSourceSnapshotV1> {
    super::NativeSourceSnapshotV1::create_for_test_with_fault(
        retain_r3_native_source_snapshot_fixture_source(fixture)?,
        fixture.snapshot_policy.clone(),
        fault,
    )
}

#[cfg(unix)]
fn assert_r3_native_source_snapshot_descriptors_are_cloexec(
    snapshot: &super::NativeSourceSnapshotV1,
) {
    assert_r3_provisioned_source_descriptors_are_cloexec(&snapshot.provisioned_root);
    assert_r3_provisioned_source_descriptors_are_cloexec(&snapshot.snapshot_root);
    use std::os::unix::io::AsRawFd;
    for descriptor in std::iter::once(&snapshot.owned_snapshot.parent.directory)
        .chain(std::iter::once(&snapshot.owned_snapshot.root.directory))
        .chain(
            snapshot
                .owned_snapshot
                .directories
                .iter()
                .map(|directory| &directory.directory.directory),
        )
        .chain(snapshot.owned_snapshot.files.iter().map(|file| &file.file))
    {
        let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0, "read retained R3 snapshot descriptor flags");
        assert_ne!(
            flags & libc::FD_CLOEXEC,
            0,
            "every retained R3 snapshot descriptor has FD_CLOEXEC"
        );
    }
}

#[cfg(unix)]
fn test_r3_native_source_provisioning_binding_record_path() -> RelativePath {
    RelativePath::try_new(
        "test-native-source-provisioning-binding-r3.json".to_owned(),
        "test-only R3 native-source provisioning binding record",
    )
    .expect("the fake private binding record path is a safe relative leaf")
}

#[cfg(unix)]
fn test_r3_native_source_provisioning_binding() -> super::NativeSourceProvisioningBindingV1 {
    super::NativeSourceProvisioningBindingV1 {
        audited_source_origin_root_relative_path: "audit/".to_owned(),
        provisioned_source_root_relative_path: "candidate/".to_owned(),
        source_entry_count: 12,
        source_total_byte_len: 15_390_653,
        post_provision_content_sha256: FixedSha256::try_new(
            "190754a95f54c3089de2e4ee48fff5d90f1c10f32498b2f7c5e20ac7892c9c6a".to_owned(),
            "test-only R3 native-source provisioning binding SHA-256",
        )
        .expect("the fixed fake binding digest is lowercase hexadecimal"),
        post_provision_root_directory_identity: super::R3DirectoryIdentity {
            device: 17,
            inode: 23,
        },
        state: super::R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE.to_owned(),
    }
}

#[cfg(unix)]
fn provision_r3_native_source_fixture(
    fixture: &TestNativeSourceProvisioningFixture,
) -> Result<super::NativeSourceProvisioningV1> {
    let repository = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &fixture.repository_root,
        "test-only R3 native-source provisioning repository",
    )?;
    super::NativeSourceProvisioningV1::provision_for_test(
        &repository,
        &fixture.audited_origin_literal,
        fixture.policy.clone(),
    )
}

#[cfg(unix)]
fn provision_r3_native_source_fixture_with_fault(
    fixture: &TestNativeSourceProvisioningFixture,
    fault: super::R3ProvisioningTestFault,
) -> Result<super::NativeSourceProvisioningV1> {
    let repository = super::FixedRepositoryDescriptor::open_absolute_no_follow(
        &fixture.repository_root,
        "test-only R3 native-source provisioning repository",
    )?;
    super::NativeSourceProvisioningV1::provision_for_test_with_fault(
        &repository,
        &fixture.audited_origin_literal,
        fixture.policy.clone(),
        fault,
    )
}

fn r3_approval_bytes(root: &Path) -> Vec<u8> {
    fs::read(root.join("fixtures/cell-current/native-readiness-r3-approval.json"))
        .expect("read the temporary R3 approval fixture")
}

fn write_r3_approval_bytes(root: &Path, bytes: &[u8]) {
    fs::write(
        root.join("fixtures/cell-current/native-readiness-r3-approval.json"),
        bytes,
    )
    .expect("rewrite the temporary R3 approval fixture");
}

static TEST_ROOT_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new(label: &str) -> Self {
        let sequence = TEST_ROOT_COUNTER.fetch_add(1, Ordering::Relaxed);
        // R3 intentionally rejects a symlink at any release-path
        // ancestor.  macOS commonly exposes its temporary directory
        // through `/var`, which is such a symlink, so make the fake root
        // itself descriptor-safe without changing production resolution.
        let temporary_root = std::env::temp_dir()
            .canonicalize()
            .expect("canonicalize the test-only temporary root");
        let path = temporary_root.join(format!(
            "powerscope-cell-current-inputs-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).unwrap();
    }
}
