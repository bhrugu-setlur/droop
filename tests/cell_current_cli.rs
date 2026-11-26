// Purpose: Checks CLI failure channels and safe diagnostics without native processes.

use std::{fs, path::PathBuf, process::Command};

// Invoke only paths that fail before readiness can launch any native tools.
fn invoke(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_cell_current"))
        .args(arguments)
        .output()
        .expect("run the readiness CLI")
}

// All failures retain exit 2, empty stdout, and exactly one safe diagnostic line.
fn assert_failure(output: std::process::Output, expected: &str) {
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let diagnostic = String::from_utf8(output.stderr).expect("UTF-8 diagnostic");
    assert!(diagnostic.contains(expected), "{diagnostic}");
    assert_eq!(diagnostic.lines().count(), 1);
    assert!(!diagnostic.contains("private-secret"));
}

// Argument errors explain the supported operation without echoing invalid user text.
#[test]
fn argument_failures_keep_exit_and_output_contracts() {
    assert_failure(
        invoke(&["private-secret"]),
        "stage=arguments code=invalid_command",
    );
    assert_failure(
        invoke(&["readiness", "--private-secret", "private-secret"]),
        "stage=arguments code=unknown_flag",
    );
    assert_failure(
        invoke(&["readiness", "--inputs"]),
        "stage=arguments code=missing_value",
    );
    assert_failure(
        invoke(&["readiness", "--attempt", "valid"]),
        "missing required --inputs",
    );
    assert_failure(
        invoke(&["readiness", "--attempt", "private-secret/invalid"]),
        "stage=arguments code=invalid_attempt",
    );
    assert_failure(
        invoke(&["readiness", "--attempt", "valid", "--attempt", "other"]),
        "stage=arguments code=duplicate_flag",
    );
    assert_failure(
        invoke(&[
            "readiness",
            "--attempt",
            "valid",
            "--attempt-issue-status",
            "private-secret",
        ]),
        "stage=arguments code=incomplete_records",
    );
}

#[test]
fn calibration_cli_rejects_missing_records_before_loading_sources_or_launching() {
    assert_failure(
        invoke(&[
            "calibrate",
            "--inputs",
            "unused",
            "--profile",
            "unused",
            "--input-root",
            "unused",
            "--attempt",
            "unused",
        ]),
        "cell_current calibrate failed: stage=arguments code=calibration_records_required",
    );
    assert_failure(
        invoke(&[
            "calibrate",
            "--inputs",
            "unused",
            "--profile",
            "unused",
            "--input-root",
            "unused",
            "--attempt",
            "unused",
            "--readiness-summary",
            "/powerscope-nonexistent/private-secret-ready",
            "--attempt-issue-status",
            "unused",
            "--implementation-review",
            "unused",
        ]),
        "stage=readiness_evidence code=file_not_found",
    );
}

#[test]
fn acceptance_remains_guarded_without_reading_an_approval_or_launching() {
    let output = invoke(&[
        "accept",
        "--approval",
        "/nonexistent/private-secret",
        "--input-root",
        "/nonexistent/private-secret",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"acceptance INVALID\n");
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostic.contains("code=acceptance_not_ready"));
    assert!(!diagnostic.contains("private-secret"));
}

// Missing and malformed manifests identify the failing stage before source loading.
#[test]
fn manifest_failures_omit_paths_and_json_content() {
    let root = TestRoot::new();
    let manifest = root.0.join("private-secret.json");
    let arguments = [
        "readiness",
        "--inputs",
        manifest.to_str().unwrap(),
        "--profile",
        "unused",
        "--input-root",
        root.0.to_str().unwrap(),
        "--attempt",
        "diagnostic-only",
    ];
    assert_failure(invoke(&arguments), "stage=manifest code=file_not_found");
    fs::write(&manifest, br#"{"private-secret":"private-secret"}"#)
        .expect("write malformed manifest");
    assert_failure(invoke(&arguments), "stage=manifest code=inputs_invalid");
}

struct TestRoot(PathBuf);

impl TestRoot {
    // Use a process-specific directory and refuse to reuse an existing fixture root.
    fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("powerscope-cli-diagnostics-{}", std::process::id()));
        fs::create_dir(&root).expect("create isolated fixture directory");
        Self(root)
    }
}

impl Drop for TestRoot {
    // Remove only the fixture directory created by this test process.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
