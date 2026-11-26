use droop::week_one_gate::{
    classify_docker_receipts, clean_owned_containers as clean_owned_containers_with_capability,
    coalesce_container_ids, collect_docker_receipts, compare_synthetic_fixture, decide,
    evaluate_synthetic_fixture, parse_fixture_c_evidence, parse_frozen_ab_references,
    parse_ngspice_measurements, publish_report_set, publish_report_set_with_hook,
    render_decision_report, render_decision_report_with_failure_class, render_fixture_c_report,
    render_fixture_c_report_with_failure_class, render_synthetic_report,
    reproduce_frozen_reference, run_docker_control as run_docker_control_with_capability,
    run_process_group, run_process_group_with_post_spawn_hook, validate_portable_reports,
    verify_day5_shim_inventory, CleanupProof, Completeness, ContainerId, DockerCallKind,
    DockerControl, DockerEvidenceSummary, FixtureCExecutionOutcome, FixtureCFailureClass,
    FixtureCLaunchRequest, FixtureCPreSpawnCause, FixtureCResult, FixtureState, FixtureVerdict,
    FreshFrozenReproduction, FrozenAbMetric, FrozenAbReferences, FrozenHashSummary, GateDecision,
    NgspiceIdentity, NgspiceMetric, PortabilityContext, ProcessOutput, ReceiptExpectation,
    ReferenceMismatch, ReportSet, ReportTargets, ResolvedDocker, SyntheticFixture, SyntheticResult,
    A_EXPECTED_GATED, A_EXPECTED_ROWS, B_EXPECTED_GATED, B_EXPECTED_ROWS, DOCKER_CONTROL_TIMEOUT,
    FIXTURE_C_TIMEOUT, NGSPICE_TIMEOUT, PROCESS_GROUP_SIGKILL_CONFIRMATION_GRACE,
    PROCESS_GROUP_TERMINATION_GRACE, PROCESS_READER_STOP_GRACE,
};
use droop::{
    gate::{FixtureComparison, NodeComparison, NodeMetric, ReferenceMetric},
    parse::parse,
    transient::{TransientSolver, GATE_CONFIG},
};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
static PROCESS_GROUP_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn process_group_test_directory(name: &str) -> PathBuf {
    let sequence = PROCESS_GROUP_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the test clock is after the Unix epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "powerscope-week-one-gate-process-{name}-{}-{nanos}-{sequence}",
        std::process::id(),
    ));
    fs::create_dir(&directory).expect("isolated process-group test directory is created");
    directory
}

fn process_shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\\"'\\\"'"))
}

fn process_group_script(directory: &Path, body: &str) -> String {
    format!(
        "echo $$ > {direct}; {body}",
        direct = process_shell_quote(&directory.join("direct.pid").display().to_string()),
    )
}

fn run_process_group_script(
    directory: &Path,
    script: &str,
    timeout: Duration,
    interrupted: &AtomicBool,
) -> Result<ProcessOutput, droop::week_one_gate::GateRunError> {
    let arguments = [OsString::from("-c"), OsString::from(script)];
    let environment = [(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
    run_process_group(
        Path::new("/bin/sh"),
        &arguments,
        directory,
        &environment,
        timeout,
        interrupted,
    )
}

fn read_recorded_pid(path: &Path) -> i32 {
    fs::read_to_string(path)
        .expect("child recorded its process ID")
        .trim()
        .parse()
        .expect("recorded process ID is numeric")
}

fn process_exists(pid: i32) -> bool {
    Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .output()
        .ok()
        .is_some_and(|output| {
            output.status.success() && output.stdout.iter().any(|byte| !byte.is_ascii_whitespace())
        })
}

fn assert_process_absent(pid: i32, description: &str) {
    let deadline = Instant::now() + Duration::from_secs(1);
    while process_exists(pid) {
        assert!(
            Instant::now() < deadline,
            "{description} process {pid} remains after the runner returned"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn assert_recorded_group_is_absent(directory: &Path) {
    let direct = read_recorded_pid(&directory.join("direct.pid"));
    let grandchild = read_recorded_pid(&directory.join("grandchild.pid"));
    assert_process_absent(direct, "direct child");
    assert_process_absent(grandchild, "grandchild");
}

fn cleanup_process_group_directory(directory: PathBuf) {
    fs::remove_dir_all(directory).expect("process-group test directory is removed");
}

#[test]
fn process_group_captures_normal_output_and_reaps_every_member() {
    let directory = process_group_test_directory("normal");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            "/bin/sleep 0.02 & echo $! > {grandchild}; wait; printf 'normal stdout'; printf 'normal stderr' >&2"
        ),
    );
    let interrupted = AtomicBool::new(false);

    let output =
        run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
            .expect("normal process group returns its captured output");

    assert!(output.success);
    assert_eq!(output.stdout, b"normal stdout");
    assert_eq!(output.stderr, b"normal stderr");
    assert!(!output.timed_out);
    assert!(!output.interrupted);
    assert!(!output.required_sigkill);
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_does_not_spawn_a_target_after_a_pre_recorded_interruption() {
    let directory = process_group_test_directory("pre-spawn-interruption");
    let marker = process_shell_quote(&directory.join("target-started").display().to_string());
    let script = process_group_script(&directory, &format!(": > {marker}; /bin/sleep 1"));
    let interrupted = AtomicBool::new(true);

    let output =
        run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
            .expect("a pre-recorded interruption returns a typed process result");

    assert!(!output.success);
    assert!(output.interrupted);
    assert!(!output.timed_out);
    assert!(!output.required_sigkill);
    assert!(
        !directory.join("target-started").exists(),
        "the target command never creates its immediate marker"
    );
    assert!(
        !directory.join("direct.pid").exists(),
        "the target command never creates its PID record"
    );
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_checks_a_pre_recorded_interruption_before_its_spawn_hook() {
    let directory = process_group_test_directory("pre-spawn-hook-interruption");
    let marker = directory.join("target-started");
    let script = process_group_script(
        &directory,
        &format!(
            ": > {}; /bin/sleep 1",
            process_shell_quote(&marker.display().to_string())
        ),
    );
    let arguments = [OsString::from("-c"), OsString::from(script)];
    let environment = [(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
    let interrupted = AtomicBool::new(true);
    let mut after_spawn = || -> Result<(), droop::week_one_gate::GateRunError> {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !marker.exists() {
            assert!(
                Instant::now() < deadline,
                "the old runner started its target before this hook"
            );
            thread::sleep(Duration::from_millis(1));
        }
        Err(droop::week_one_gate::GateRunError::Process(
            "spawn hook observed a target despite its pre-recorded interruption".into(),
        ))
    };

    let output = run_process_group_with_post_spawn_hook(
        Path::new("/bin/sh"),
        &arguments,
        &directory,
        &environment,
        Duration::from_secs(1),
        &interrupted,
        &mut after_spawn,
    )
    .expect("the pre-spawn interruption returns before the target or hook can run");

    assert!(output.interrupted);
    assert!(!marker.exists(), "the target command never starts");
    assert!(
        !directory.join("direct.pid").exists(),
        "the target command never creates a PID record"
    );
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_spawn_state_pre_spawn_interruption_is_not_started() {
    let directory = process_group_test_directory("spawn-state-pre-interrupt");
    let marker = directory.join("target-started");
    let arguments = [
        OsString::from("-c"),
        OsString::from(format!(
            ": > {}; /bin/sleep 30",
            process_shell_quote(&marker.display().to_string())
        )),
    ];
    let environment = [(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
    let interrupted = AtomicBool::new(true);
    let callback_calls = AtomicU64::new(0);
    let mut after_spawn = || {
        callback_calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };

    let output = run_process_group_with_post_spawn_hook(
        Path::new("/bin/sh"),
        &arguments,
        &directory,
        &environment,
        Duration::from_secs(1),
        &interrupted,
        &mut after_spawn,
    )
    .expect("a pre-spawn interruption returns a typed NotStarted result");

    assert!(output.interrupted);
    assert_eq!(callback_calls.load(Ordering::SeqCst), 0);
    assert!(!marker.exists(), "the target is never started");
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_spawn_state_spawn_failure_is_not_started() {
    let directory = process_group_test_directory("spawn-state-spawn-failure");
    let interrupted = AtomicBool::new(false);
    let callback_calls = AtomicU64::new(0);
    let mut after_spawn = || {
        callback_calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };

    let error = run_process_group_with_post_spawn_hook(
        &directory.join("missing-command"),
        &[],
        &directory,
        &[],
        Duration::from_secs(1),
        &interrupted,
        &mut after_spawn,
    )
    .expect_err("an OS spawn failure remains NotStarted");

    assert!(error.to_string().contains("could not spawn process group"));
    assert_eq!(callback_calls.load(Ordering::SeqCst), 0);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_spawn_state_immediate_post_spawn_interruption_is_started() {
    let directory = process_group_test_directory("spawn-state-post-interrupt");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let ready = directory.join("ready");
    let script = process_group_script(
        &directory,
        &format!(
            "/bin/sleep 30 & echo $! > {grandchild}; printf 'spawned output'; : > {}; wait",
            process_shell_quote(&ready.display().to_string())
        ),
    );
    let arguments = [OsString::from("-c"), OsString::from(script)];
    let environment = [(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
    let interrupted = AtomicBool::new(false);
    let callback_calls = AtomicU64::new(0);
    let mut after_spawn = || {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !ready.is_file() {
            if Instant::now() >= deadline {
                return Err(droop::week_one_gate::GateRunError::Process(
                    "spawned child did not reach its marker".into(),
                ));
            }
            thread::sleep(Duration::from_millis(1));
        }
        callback_calls.fetch_add(1, Ordering::SeqCst);
        interrupted.store(true, Ordering::SeqCst);
        Ok(())
    };

    let output = run_process_group_with_post_spawn_hook(
        Path::new("/bin/sh"),
        &arguments,
        &directory,
        &environment,
        Duration::from_secs(1),
        &interrupted,
        &mut after_spawn,
    )
    .expect("an interruption immediately after the OS spawn is reaped as Started");

    assert!(output.interrupted);
    assert_eq!(callback_calls.load(Ordering::SeqCst), 1);
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "the Started callback runs before the runner takes or reads child pipes"
    );
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn fixed_fixture_c_launch_does_not_spawn_cargo_after_a_pre_recorded_interruption() {
    let directory = process_group_test_directory("fixture-c-pre-spawn-interruption");
    let marker = directory.join("fixture-c-cargo-started");
    let cargo = directory.join("fake-cargo");
    write_executable(
        &cargo,
        &format!(
            "#!/bin/sh\n: > {}\nprintf '%s\\n' \"$$\" > {}\n",
            process_shell_quote(&marker.display().to_string()),
            process_shell_quote(&directory.join("fixture-c-cargo.pid").display().to_string()),
        ),
    );
    let docker_path = directory.join("fake-docker");
    write_executable(&docker_path, "#!/bin/sh\nexit 0\n");
    let receipts = directory.join("receipts");
    fs::create_dir(&receipts).expect("private fixture-C receipts directory is created");
    let mut permissions = fs::metadata(&receipts)
        .expect("fixture-C receipts metadata is readable")
        .permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(&receipts, permissions).expect("fixture-C receipts are private");
    let request = FixtureCLaunchRequest::new(
        cargo,
        |_| Ok(()),
        ResolvedDocker::resolve(&docker_path).expect("fake Docker resolves"),
        directory.clone(),
        directory.join("raw"),
        directory.join("evidence.txt"),
        "safe.0123456789abcdef0123456789abcdef".into(),
        receipts,
        OsString::from("/usr/bin:/bin"),
    )
    .expect("fixed fixture-C request is valid");
    let interrupted = AtomicBool::new(true);

    let output = match request.execute_system(&interrupted, || {}) {
        FixtureCExecutionOutcome::NotStarted {
            cause: FixtureCPreSpawnCause::Preflight,
            error,
        } => error,
        outcome => panic!("pre-recorded interruption must remain preflight: {outcome:?}"),
    };

    assert!(matches!(
        output,
        droop::week_one_gate::GateRunError::Process(_)
    ));
    assert!(
        !marker.exists(),
        "the fixed fixture-C cargo command never starts"
    );
    assert!(
        !directory.join("fixture-c-cargo.pid").exists(),
        "the fixed fixture-C cargo command never records a PID"
    );
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_reports_a_nonzero_direct_child_and_reaps_every_member() {
    let directory = process_group_test_directory("nonzero");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            "/bin/sleep 0.02 & echo $! > {grandchild}; wait; printf 'failure stderr' >&2; exit 17"
        ),
    );
    let interrupted = AtomicBool::new(false);

    let output =
        run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
            .expect("nonzero direct child is a process result, not a runner error");

    assert!(!output.success);
    assert_eq!(output.stderr, b"failure stderr");
    assert!(!output.timed_out);
    assert!(!output.interrupted);
    assert!(!output.required_sigkill);
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_times_out_with_sigterm_and_reaps_every_member() {
    let directory = process_group_test_directory("timeout");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let script = process_group_script(
        &directory,
        &format!("/bin/sleep 30 & echo $! > {grandchild}; wait"),
    );
    let interrupted = AtomicBool::new(false);

    let output =
        run_process_group_script(&directory, &script, Duration::from_millis(40), &interrupted)
            .expect("timed-out child is a process result after cleanup");

    assert!(!output.success);
    assert!(output.timed_out);
    assert!(!output.interrupted);
    assert!(!output.required_sigkill);
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_allows_sigterm_cleanup_before_escalation_and_reaps_every_member() {
    let directory = process_group_test_directory("term-success");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let marker = process_shell_quote(&directory.join("term-handled").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            "marker={marker}; trap 'printf term > \"$marker\"; exit 0' TERM; /bin/sleep 30 & echo $! > {grandchild}; while :; do /bin/sleep 1; done"
        ),
    );
    let interrupted = AtomicBool::new(false);

    let output =
        run_process_group_script(&directory, &script, Duration::from_millis(40), &interrupted)
            .expect("SIGTERM-cleaned child returns a process result");

    assert!(output.timed_out);
    assert!(!output.interrupted);
    assert!(!output.required_sigkill);
    assert_eq!(fs::read(directory.join("term-handled")).unwrap(), b"term");
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_escalates_sigterm_resistant_members_to_sigkill_before_returning() {
    let directory = process_group_test_directory("sigkill");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            "trap '' TERM; /bin/sh -c 'trap \"\" TERM; while :; do /bin/sleep 1; done' & echo $! > {grandchild}; while :; do /bin/sleep 1; done"
        ),
    );
    let interrupted = AtomicBool::new(false);

    let output =
        run_process_group_script(&directory, &script, Duration::from_millis(40), &interrupted)
            .expect("resistant child returns after forced cleanup");

    assert!(!output.success);
    assert!(output.timed_out);
    assert!(!output.interrupted);
    assert!(output.required_sigkill);
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_cleans_a_live_descendant_after_the_wrapper_exits_normally() {
    let directory = process_group_test_directory("wrapper-exit");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let ready = process_shell_quote(&directory.join("term-ignore-ready").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            "ready={ready}; /bin/sh -c 'trap \"\" TERM; : > \"$1\"; while :; do /bin/sleep 1; done' -- \"$ready\" & echo $! > {grandchild}; while [ ! -f \"$ready\" ]; do :; done; exit 0"
        ),
    );
    let interrupted = AtomicBool::new(false);

    let output =
        run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
            .expect("normal wrapper exit preserves its direct result after descendant cleanup");

    assert!(output.success, "the direct wrapper exit is preserved");
    assert!(!output.timed_out, "descendant cleanup is not a timeout");
    assert!(
        !output.interrupted,
        "descendant cleanup is not an interruption"
    );
    assert!(
        output.required_sigkill,
        "the resistant descendant required escalation"
    );
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_honors_an_interruption_flag_and_reaps_every_member() {
    let directory = process_group_test_directory("interruption");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let ready = directory.join("ready");
    let script = process_group_script(
        &directory,
        &format!(
            "/bin/sleep 30 & echo $! > {grandchild}; : > {}; wait",
            process_shell_quote(&ready.display().to_string())
        ),
    );
    let interrupted = Arc::new(AtomicBool::new(false));
    let trigger = {
        let interrupted = Arc::clone(&interrupted);
        let ready = ready.clone();
        thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(1);
            while !ready.is_file() {
                assert!(
                    Instant::now() < deadline,
                    "interruption test child did not become ready"
                );
                thread::sleep(Duration::from_millis(1));
            }
            interrupted.store(true, Ordering::SeqCst);
        })
    };

    let output =
        run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
            .expect("interrupted child returns a process result after cleanup");
    trigger.join().expect("interruption trigger completed");

    assert!(!output.success);
    assert!(!output.timed_out);
    assert!(output.interrupted);
    assert!(!output.required_sigkill);
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_spawn_state_callback_failure_cleans_and_reaps_real_child() {
    let directory = process_group_test_directory("post-spawn-error");
    let grandchild = process_shell_quote(&directory.join("grandchild.pid").display().to_string());
    let ready = directory.join("ready");
    let script = process_group_script(
        &directory,
        &format!(
            "/bin/sleep 30 & echo $! > {grandchild}; : > {}; wait",
            process_shell_quote(&ready.display().to_string())
        ),
    );
    let arguments = [OsString::from("-c"), OsString::from(script)];
    let environment = [(OsString::from("PATH"), OsString::from("/usr/bin:/bin"))];
    let interrupted = AtomicBool::new(false);
    let callback_calls = AtomicU64::new(0);
    let mut after_spawn = || {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !ready.is_file() {
            if Instant::now() >= deadline {
                return Err(droop::week_one_gate::GateRunError::Process(
                    "test child never reached ready state".into(),
                ));
            }
            thread::sleep(Duration::from_millis(1));
        }
        callback_calls.fetch_add(1, Ordering::SeqCst);
        Err(droop::week_one_gate::GateRunError::Process(
            "forced post-spawn failure".into(),
        ))
    };

    let error = run_process_group_with_post_spawn_hook(
        Path::new("/bin/sh"),
        &arguments,
        &directory,
        &environment,
        Duration::from_secs(1),
        &interrupted,
        &mut after_spawn,
    )
    .expect_err("the injected post-spawn failure reaches the caller only after cleanup");

    assert!(error.to_string().contains("forced post-spawn failure"));
    assert_eq!(callback_calls.load(Ordering::SeqCst), 1);
    assert_recorded_group_is_absent(&directory);
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_returns_within_the_reader_bound_when_an_escaped_descendant_holds_a_pipe() {
    let directory = process_group_test_directory("escaped-pipe");
    let escaped_pid = process_shell_quote(&directory.join("escaped.pid").display().to_string());
    let ready = process_shell_quote(&directory.join("escaped.ready").display().to_string());
    let signal_marker =
        process_shell_quote(&directory.join("escaped-signaled").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            r#"/usr/bin/perl -MPOSIX=setsid -e 'POSIX::setsid() or die "setsid: $!"; open(my $pid, ">", $ARGV[0]) or die $!; print $pid "$$\n"; close $pid; open(my $ready, ">", $ARGV[1]) or die $!; print $ready "ready\n"; close $ready; $SIG{{TERM}} = sub {{ open(my $marker, ">", $ARGV[2]) or die $!; print $marker "signaled\n"; close $marker; exit 0; }}; while (1) {{ sleep 1; }}' -- {escaped_pid} {ready} {signal_marker} & while [ ! -f {ready} ]; do /bin/sleep 0.01; done; exit 0"#,
        ),
    );
    let interrupted = AtomicBool::new(false);
    let started = Instant::now();
    let error = run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
        .expect_err("an escaped descendant that retains stdout/stderr makes output incomplete");

    assert!(
        started.elapsed() <= PROCESS_READER_STOP_GRACE + Duration::from_secs(1),
        "reader cleanup is bounded even when an escaped process keeps a pipe open"
    );
    assert!(error.to_string().contains("pipe remained open"));
    let pid = read_recorded_pid(&directory.join("escaped.pid"));
    assert!(
        process_exists(pid),
        "the runner did not target the escaped process"
    );
    assert!(
        !directory.join("escaped-signaled").exists(),
        "the runner never signaled the escaped, unrelated process group"
    );

    let status = Command::new("/bin/kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .expect("test cleanup can terminate the escaped child");
    assert!(status.success());
    assert_process_absent(pid, "escaped descendant after test cleanup");
    cleanup_process_group_directory(directory);
}

#[test]
fn process_group_stops_and_joins_reader_for_a_continuous_escaped_writer() {
    let directory = process_group_test_directory("escaped-writer");
    let escaped_pid = process_shell_quote(&directory.join("escaped.pid").display().to_string());
    let ready = process_shell_quote(&directory.join("escaped.ready").display().to_string());
    let signal_marker =
        process_shell_quote(&directory.join("escaped-signaled").display().to_string());
    let script = process_group_script(
        &directory,
        &format!(
            r#"/usr/bin/perl -MPOSIX=setsid -e 'POSIX::setsid() or die "setsid: $!"; open(my $pid, ">", $ARGV[0]) or die $!; print $pid "$$\n"; close $pid; open(my $ready, ">", $ARGV[1]) or die $!; print $ready "ready\n"; close $ready; $SIG{{PIPE}} = "IGNORE"; $SIG{{TERM}} = sub {{ open(my $marker, ">", $ARGV[2]) or die $!; print $marker "signaled\n"; close $marker; exit 0; }}; while (1) {{ syswrite(STDOUT, "x"); }}' -- {escaped_pid} {ready} {signal_marker} & while [ ! -f {ready} ]; do :; done; exit 0"#,
        ),
    );
    let interrupted = AtomicBool::new(false);
    let started = Instant::now();
    let error = run_process_group_script(&directory, &script, Duration::from_secs(1), &interrupted)
        .expect_err("an escaped continuous writer leaves bounded incomplete output");

    assert!(
        started.elapsed() <= Duration::from_millis(500),
        "the reader observes its stop flag even while every read succeeds"
    );
    assert!(error.to_string().contains("pipe remained open"));
    assert!(
        !error.to_string().contains("reader did not stop"),
        "the runner joins its reader rather than leaving it live at the deadline"
    );
    let pid = read_recorded_pid(&directory.join("escaped.pid"));
    assert!(
        process_exists(pid),
        "the runner did not target the escaped continuous writer"
    );
    assert!(
        !directory.join("escaped-signaled").exists(),
        "the runner never signaled the escaped writer's unrelated process group"
    );

    let status = Command::new("/bin/kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .expect("test cleanup can terminate the escaped writer");
    assert!(status.success());
    assert_process_absent(pid, "escaped writer after test cleanup");
    cleanup_process_group_directory(directory);
}

fn expected_b_nodes() -> Vec<String> {
    (0..10)
        .flat_map(|row| (0..10).map(move |column| format!("n{row}_{column}")))
        .collect()
}

fn full_b_stdout() -> String {
    let mut lines = Vec::new();
    for row in (0..10).rev() {
        for column in (0..10).rev() {
            lines.push(format!(
                "vmin_{row}_{column} = 1.{row}{column} at= {row}.{column}e-10"
            ));
        }
    }
    lines.join("\n")
}

fn frozen_reference_text() -> &'static str {
    include_str!("../fixtures/gate-reference.txt")
}

fn replace_one(text: &str, needle: &str, replacement: &str) -> String {
    assert!(
        text.contains(needle),
        "test fixture must contain `{needle}`"
    );
    text.replacen(needle, replacement, 1)
}

fn reverse_b_rows(text: &str) -> String {
    let rows = text
        .lines()
        .filter(|line| line.starts_with("B "))
        .collect::<Vec<_>>();
    let original = rows.join("\n");
    let reversed = rows.into_iter().rev().collect::<Vec<_>>().join("\n");
    replace_one(text, &original, &reversed)
}

fn frozen_ab_references() -> FrozenAbReferences {
    parse_frozen_ab_references(frozen_reference_text())
        .expect("the checked-in frozen reference is valid test input")
}

fn fixture_a_netlist() -> &'static str {
    include_str!("../fixtures/a_single_node.cir")
}

fn fixture_b_netlist() -> &'static str {
    include_str!("../fixtures/b_mesh10x10.cir")
}

const FIXTURE_C_TEST_COMMIT: &str = "1111111111111111111111111111111111111111";
const APPROVED_FIXTURE_C_COMMIT: &str = "03645e52a7a0fe91194df4e7dda515890ecb378b";
const FROZEN_REFERENCE_SHA256: &str =
    "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c";

fn approved_fixture_c_report() -> String {
    let report =
        include_str!("../docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt");
    assert_eq!(
        report.matches(APPROVED_FIXTURE_C_COMMIT).count(),
        2,
        "the approved fixture-C report has exactly two measured commits"
    );
    report.replace(APPROVED_FIXTURE_C_COMMIT, FIXTURE_C_TEST_COMMIT)
}

fn fixture_c_result(report: &str, child_succeeded: bool) -> FixtureCResult {
    parse_fixture_c_evidence(report, FIXTURE_C_TEST_COMMIT, child_succeeded)
}

fn detailed_binding_gate_line(report: &str) -> String {
    report
        .lines()
        .find(|line| line.starts_with("# binding_gate=") && line.contains(" reference_drop_V="))
        .expect("approved fixture-C report has one detailed binding row")
        .to_owned()
}

fn remove_line(report: &str, line: &str) -> String {
    replace_one(report, &format!("{line}\n"), "")
}

fn swap_report_lines(report: &str, first: &str, second: &str) -> String {
    let mut lines = report.lines().map(str::to_owned).collect::<Vec<_>>();
    let first_index = lines
        .iter()
        .position(|line| line == first)
        .expect("first report line exists");
    let second_index = lines
        .iter()
        .position(|line| line == second)
        .expect("second report line exists");
    lines.swap(first_index, second_index);
    let mut swapped = lines.join("\n");
    if report.ends_with('\n') {
        swapped.push('\n');
    }
    swapped
}

fn move_report_line_before(report: &str, line: &str, anchor: &str) -> String {
    let without_line = remove_line(report, line);
    replace_one(
        &without_line,
        &format!("{anchor}\n"),
        &format!("{line}\n{anchor}\n"),
    )
}

fn move_report_line_after(report: &str, line: &str, anchor: &str) -> String {
    let without_line = remove_line(report, line);
    replace_one(
        &without_line,
        &format!("{anchor}\n"),
        &format!("{anchor}\n{line}\n"),
    )
}

fn valid_fixture_c_failure_report() -> String {
    let report = approved_fixture_c_report();
    let report = replace_one(&report, "# status=PASS", "# status=FAIL");
    let report = replace_one(&report, "# phase_gate=PASS", "# phase_gate=FAIL");
    let report = replace_one(&report, "# binding_gate=PASS\n", "# binding_gate=FAIL\n");
    replace_one(
        &report,
        &detailed_binding_gate_line(&report),
        "# binding_gate=FAIL reference_drop_V=1.200000000e-3 powerscope_drop_V=1.170000000e-3 absolute_error_V=3.000000000e-5 percentage_error=2.500000000e0 tolerance_V=2.400000000e-5",
    )
}

const PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT: &str = "# PowerScope fixture-C static cross-check\n\
# status=FAIL\n\
# failure_phase=container_identity\n\
# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE\n\
# failure_reason=could not inspect container identity\n\
# run_suffix=day5-producer-early\n\
# measured_commit_sha=1111111111111111111111111111111111111111\n\
# exact_command=POWERSCOPE_FIXTURE_C_RAW_DIR=scratch/fixture-c/day5-producer-early-raw POWERSCOPE_FIXTURE_C_EVIDENCE=scratch/fixture-c/day5-producer-early-c.txt cargo test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture\n\
# input_hashes_gate_reference=f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c\n\
# output_hashes=NOT_RECORDED\n\
# tool_identity=NOT_RECORDED\n\
# container_identity=NOT_RECORDED\n\
# manifest=NOT_RECORDED\n\
# phase_output_preflight=PASS\n\
# phase_host_identity=PASS\n\
# phase_container_identity=FAIL\n\
# phase_openroad_identity=NOT_RUN\n\
# phase_export=NOT_RUN\n\
# phase_export_validation=NOT_RUN\n\
# phase_parse=NOT_RUN\n\
# phase_benchmark=NOT_RUN\n\
# phase_manifest=NOT_RUN\n\
# phase_comparison=NOT_RUN\n\
# phase_gate=NOT_RUN\n\
# winner=NOT_RUN\n\
# binding_gate=NOT_RUN\n\
# candidate_results=NOT_RUN\n\
# prior_attempt count=3\n\
# prior_attempt suffix=preliminary-1 result=ZERO_TEST_MATCH compact_report=NOT_WRITTEN raw_artifacts=NOT_CREATED\n\
# prior_attempt suffix=preliminary-2 result=OPENROAD_LAUNCHER_FAILURE compact_report=NOT_WRITTEN raw_artifacts=NOT_CREATED\n\
# prior_attempt suffix=preliminary-3 result=DUPLICATE_TERMINAL_COORDINATE compact_report=NOT_WRITTEN selection_and_gate_row=NOT_WRITTEN raw_export_and_candidate_artifacts=RETAINED\n\
# shared_extraction_caveat=PDNSim and PowerScope share OpenROAD write_pg_spice extraction; this comparison does not independently validate physical extraction.\n\
# faer_continuing_role=faer remains the existing MNA and transient solver dependency regardless of the fixture-C backend decision.\n";

fn assert_fixture_c_invalid(result: FixtureCResult) {
    assert_eq!(result.completeness, Completeness::Invalid);
    assert_eq!(result.verdict, FixtureVerdict::Invalid);
    assert!(result.portable_report.is_empty());
    assert!(
        !result.diagnostics.is_empty(),
        "invalid fixture-C evidence carries a diagnostic"
    );
}

fn fresh_metrics_from_frozen(frozen: &[FrozenAbMetric]) -> Vec<NgspiceMetric> {
    frozen
        .iter()
        .map(|metric| NgspiceMetric {
            node: metric.node.clone(),
            minimum_volts: metric.minimum_volts,
            peak_seconds: metric.peak_seconds,
        })
        .collect()
}

fn literal_ngspice_stdout_from_frozen_source(fixture: SyntheticFixture) -> (String, Vec<String>) {
    let fixture_tag = match fixture {
        SyntheticFixture::A => "A",
        SyntheticFixture::B => "B",
    };
    let mut rows = Vec::new();
    let mut source_tokens = Vec::new();

    for line in frozen_reference_text().lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.first() != Some(&fixture_tag) {
            continue;
        }
        assert_eq!(fields.len(), 5, "frozen A/B source row must stay complete");
        let measurement = match fixture {
            SyntheticFixture::A => {
                assert_eq!(fields[1], "n1");
                "vmin".to_owned()
            }
            SyntheticFixture::B => format!(
                "vmin_{}",
                fields[1]
                    .strip_prefix('n')
                    .expect("frozen fixture-B node names begin with `n`")
            ),
        };
        rows.push(format!("{measurement} = {} at= {}", fields[2], fields[4]));
        source_tokens.push(fields[2].to_owned());
        source_tokens.push(fields[4].to_owned());
    }

    (rows.join("\n"), source_tokens)
}

fn ngspice_measurement_tokens(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .flat_map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            assert_eq!(fields.len(), 5, "generated live row must have five fields");
            assert_eq!(fields[1], "=");
            assert_eq!(fields[3], "at=");
            [fields[2].to_owned(), fields[4].to_owned()]
        })
        .collect()
}

#[test]
fn outcome_types_keep_their_complete_pass_and_gate_states_distinct() {
    assert_ne!(Completeness::Complete, Completeness::Invalid);
    assert_ne!(FixtureVerdict::Pass, FixtureVerdict::Fail);
    assert_ne!(FixtureVerdict::Fail, FixtureVerdict::Invalid);
    assert_ne!(GateDecision::Go, GateDecision::Kill);
    assert_ne!(GateDecision::Kill, GateDecision::Invalid);
}

#[test]
fn frozen_fixture_counts_and_timeouts_are_exposed() {
    assert_eq!(A_EXPECTED_ROWS, 1);
    assert_eq!(A_EXPECTED_GATED, 1);
    assert_eq!(B_EXPECTED_ROWS, 100);
    assert_eq!(B_EXPECTED_GATED, 49);
    assert_eq!(NGSPICE_TIMEOUT, Duration::from_secs(5 * 60));
    assert_eq!(FIXTURE_C_TIMEOUT, Duration::from_secs(45 * 60));
    assert_eq!(
        PROCESS_GROUP_TERMINATION_GRACE,
        Duration::from_secs(5),
        "SIGKILL may follow only after the fixed five-second group grace"
    );
    assert_eq!(
        PROCESS_GROUP_SIGKILL_CONFIRMATION_GRACE,
        Duration::from_secs(5),
        "post-SIGKILL confirmation has a separate fixed five-second bound"
    );
    assert_eq!(
        PROCESS_READER_STOP_GRACE,
        Duration::from_secs(1),
        "pipe-reader shutdown remains bounded after process-group cleanup"
    );
}

#[test]
fn ngspice_parser_accepts_the_exact_a_measurement_row_and_ignores_prose() {
    let stdout = "ngspice startup banner\n\
                  transient analysis completed\n\
                  vmin = 1.76183e+00 at= 6.23670e-10\n\
                  CPU time since last call\n";

    let metrics = parse_ngspice_measurements(SyntheticFixture::A, stdout)
        .expect("the exact fixture-A row is accepted");

    assert_eq!(
        metrics,
        vec![NgspiceMetric {
            node: "n1".into(),
            minimum_volts: 1.76183,
            peak_seconds: 6.23670e-10,
        }]
    );
}

#[test]
fn ngspice_parser_requires_all_b_measurement_names_and_sorts_nodes_lexically() {
    let metrics = parse_ngspice_measurements(SyntheticFixture::B, &full_b_stdout())
        .expect("all 100 exact fixture-B rows are accepted");

    assert_eq!(metrics.len(), 100);
    assert_eq!(
        metrics
            .iter()
            .map(|metric| &metric.node)
            .collect::<Vec<_>>(),
        expected_b_nodes().iter().collect::<Vec<_>>()
    );
    assert_eq!(metrics.first().unwrap().node, "n0_0");
    assert_eq!(metrics.last().unwrap().node, "n9_9");
}

#[test]
fn ngspice_parser_rejects_unknown_measurement_names() {
    for (fixture, stdout) in [
        (SyntheticFixture::A, "vmin_0_0 = 1.7 at= 1e-10"),
        (SyntheticFixture::B, "vmin = 1.7 at= 1e-10"),
        (SyntheticFixture::B, "vmin_10_0 = 1.7 at= 1e-10"),
        (SyntheticFixture::B, "vmin_0_10 = 1.7 at= 1e-10"),
        (SyntheticFixture::B, "vmin_00_0 = 1.7 at= 1e-10"),
    ] {
        assert!(
            parse_ngspice_measurements(fixture, stdout).is_err(),
            "{stdout} must not be accepted for {fixture:?}"
        );
    }
}

#[test]
fn ngspice_parser_rejects_an_extra_unknown_measurement_among_valid_rows() {
    let stdout = "vmin = 1.76183e+00 at= 6.23670e-10\n\
                  vmax = 1.80000e+00 at= 0.00000e+00";

    assert!(parse_ngspice_measurements(SyntheticFixture::A, stdout).is_err());
}

#[test]
fn ngspice_parser_rejects_a_duplicate_recognized_measurement() {
    let stdout = "vmin = 1.76183e+00 at= 6.23670e-10\n\
                  vmin = 1.76183e+00 at= 6.23670e-10";

    assert!(parse_ngspice_measurements(SyntheticFixture::A, stdout).is_err());
}

#[test]
fn ngspice_parser_rejects_incomplete_fixture_coverage() {
    let mut stdout = full_b_stdout();
    stdout = stdout
        .lines()
        .filter(|line| !line.starts_with("vmin_9_9 "))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(parse_ngspice_measurements(SyntheticFixture::A, "prose only").is_err());
    assert!(parse_ngspice_measurements(SyntheticFixture::B, &stdout).is_err());
}

#[test]
fn ngspice_parser_rejects_wrong_row_shape_and_malformed_numbers() {
    for stdout in [
        "vmin = 1.76183e+00 6.23670e-10",
        "vmin = 1.76183e+00 at 6.23670e-10",
        "vmin = 1.76183e+00 at= 6.23670e-10 extra",
        "vmin = broken at= 6.23670e-10",
        "vmin = 1.76183e+00 at= broken",
    ] {
        assert!(
            parse_ngspice_measurements(SyntheticFixture::A, stdout).is_err(),
            "{stdout} must be rejected"
        );
    }
}

#[test]
fn ngspice_parser_rejects_non_finite_measurements() {
    for stdout in [
        "vmin = NaN at= 6.23670e-10",
        "vmin = inf at= 6.23670e-10",
        "vmin = 1.76183e+00 at= NaN",
        "vmin = 1.76183e+00 at= infinity",
    ] {
        assert!(
            parse_ngspice_measurements(SyntheticFixture::A, stdout).is_err(),
            "{stdout} must be rejected"
        );
    }
}

#[test]
fn frozen_parser_accepts_the_exact_frozen_a_b_and_c_sections() {
    let references = parse_frozen_ab_references(frozen_reference_text())
        .expect("the checked-in frozen reference is structurally complete");

    assert_eq!(references.a.len(), 1);
    assert_eq!(references.b.len(), 100);
    assert_eq!(references.a[0].node, "n1");
    assert_eq!(references.a[0].minimum_token, "1.76183e+00");
    assert_eq!(references.a[0].peak_token, "6.23670e-10");
    assert_eq!(
        references
            .b
            .iter()
            .map(|metric| &metric.node)
            .collect::<Vec<_>>(),
        expected_b_nodes().iter().collect::<Vec<_>>()
    );
}

#[test]
fn frozen_parser_requires_the_exact_header_and_columns() {
    let wrong_header = replace_one(
        frozen_reference_text(),
        "# PowerScope gate reference values",
        "# altered reference values",
    );
    let wrong_columns = replace_one(
        frozen_reference_text(),
        "# Columns: fixture  node  v_min_V  droop_V  t_peak_s",
        "# Columns: node fixture v_min_V droop_V t_peak_s",
    );

    assert!(parse_frozen_ab_references(&wrong_header).is_err());
    assert!(parse_frozen_ab_references(&wrong_columns).is_err());
}

#[test]
fn frozen_parser_requires_complete_a_b_and_c_coverage() {
    for missing in [
        "A n1     1.76183e+00    3.817000e-02   6.23670e-10\n",
        "B n9_9    1.79745e+00    2.550000e-03   1.50000e-09\n",
        "C percentage_drop   0.07\n",
    ] {
        let text = replace_one(frozen_reference_text(), missing, "");
        assert!(
            parse_frozen_ab_references(&text).is_err(),
            "missing frozen row `{missing}` must be rejected"
        );
    }
}

#[test]
fn frozen_parser_rejects_duplicate_and_unknown_a_b_and_c_rows() {
    for extra in [
        "A n1     1.76183e+00    3.817000e-02   6.23670e-10",
        "B n10_0  1.7 0.1 1e-10",
        "C total_power_W 5.36e-01",
        "C unexpected 1.0",
    ] {
        let text = format!("{}\n{extra}\n", frozen_reference_text());
        assert!(
            parse_frozen_ab_references(&text).is_err(),
            "extra row `{extra}` must be rejected"
        );
    }
}

#[test]
fn frozen_parser_rejects_non_finite_values_and_rail_disagreement() {
    for (needle, replacement) in [
        ("1.76183e+00", "NaN"),
        ("3.817000e-02", "infinity"),
        ("C total_power_W     5.36e-01", "C total_power_W     NaN"),
        ("3.817000e-02", "3.817100e-02"),
    ] {
        let text = replace_one(frozen_reference_text(), needle, replacement);
        assert!(
            parse_frozen_ab_references(&text).is_err(),
            "invalid frozen value `{replacement}` must be rejected"
        );
    }
}

#[test]
fn frozen_parser_requires_exact_a_and_b_row_field_counts() {
    let malformed = replace_one(
        frozen_reference_text(),
        "A n1     1.76183e+00    3.817000e-02   6.23670e-10",
        "A n1 1.76183e+00 3.817000e-02 6.23670e-10 extra",
    );

    assert!(parse_frozen_ab_references(&malformed).is_err());
}

#[test]
fn frozen_parser_sorts_a_and_b_nodes_regardless_of_source_order() {
    let references = parse_frozen_ab_references(&reverse_b_rows(frozen_reference_text()))
        .expect("node order in the frozen text does not change its declared set");

    assert_eq!(
        references
            .b
            .iter()
            .map(|metric| &metric.node)
            .collect::<Vec<_>>(),
        expected_b_nodes().iter().collect::<Vec<_>>()
    );
}

#[test]
fn frozen_reference_accepts_all_202_raw_tokens_through_the_live_parser() {
    let references = frozen_ab_references();
    let (a_stdout, a_source_tokens) =
        literal_ngspice_stdout_from_frozen_source(SyntheticFixture::A);
    let (b_stdout, b_source_tokens) =
        literal_ngspice_stdout_from_frozen_source(SyntheticFixture::B);
    assert_eq!(a_source_tokens.len(), 2);
    assert_eq!(b_source_tokens.len(), 200);
    let source_tokens = a_source_tokens
        .into_iter()
        .chain(b_source_tokens)
        .collect::<Vec<_>>();

    assert_eq!(source_tokens.len(), 202);
    assert_eq!(
        ngspice_measurement_tokens(&a_stdout)
            .into_iter()
            .chain(ngspice_measurement_tokens(&b_stdout))
            .collect::<Vec<_>>(),
        source_tokens,
        "every frozen A/B minimum and peak source token becomes a live measurement token"
    );

    let fresh_a = parse_ngspice_measurements(SyntheticFixture::A, &a_stdout)
        .expect("literal fixture-A rows parse as live ngspice output");
    let fresh_b = parse_ngspice_measurements(SyntheticFixture::B, &b_stdout)
        .expect("literal fixture-B rows parse as live ngspice output");
    reproduce_frozen_reference(&fresh_a, &references.a)
        .expect("all fixture-A source tokens reproduce through the live parser");
    reproduce_frozen_reference(&fresh_b, &references.b)
        .expect("all fixture-B source tokens reproduce through the live parser");
}

#[test]
fn frozen_reference_reports_minimum_peak_and_combined_mismatches() {
    let frozen = frozen_ab_references().b;
    for (minimum_changed, peak_changed) in [(true, false), (false, true), (true, true)] {
        let mut fresh = fresh_metrics_from_frozen(&frozen);
        let target = &mut fresh[37];
        if minimum_changed {
            target.minimum_volts = f64::from_bits(target.minimum_volts.to_bits() + 1);
        }
        if peak_changed {
            target.peak_seconds = f64::from_bits(target.peak_seconds.to_bits() + 1);
        }

        let failure = reproduce_frozen_reference(&fresh, &frozen)
            .expect_err("a changed reference value must not reproduce");

        assert_eq!(failure.structural_error, None);
        assert_eq!(
            failure.mismatches,
            vec![ReferenceMismatch {
                node: frozen[37].node.clone(),
                fresh_minimum_volts: fresh[37].minimum_volts,
                frozen_minimum_volts: frozen[37].minimum_volts,
                fresh_peak_seconds: fresh[37].peak_seconds,
                frozen_peak_seconds: frozen[37].peak_seconds,
            }]
        );
    }
}

#[test]
fn frozen_reference_rejects_missing_extra_and_reordered_node_sequences() {
    let frozen = frozen_ab_references().b;
    let fresh = fresh_metrics_from_frozen(&frozen);
    let mut missing = fresh.clone();
    missing.pop();
    let mut extra = fresh.clone();
    extra.push(fresh[0].clone());
    let mut reordered = fresh;
    reordered.reverse();

    for candidate in [&missing, &extra, &reordered] {
        let failure = reproduce_frozen_reference(candidate, &frozen)
            .expect_err("a non-identical node sequence is structurally invalid");
        assert!(failure.structural_error.is_some());
        assert!(failure.mismatches.is_empty());
    }
}

#[test]
fn synthetic_comparison_uses_the_fixed_1501_sample_grid_and_rail_initial_state() {
    let net = parse(fixture_a_netlist()).expect("fixture A remains a parseable frozen netlist");
    let trace = TransientSolver::new(&net, GATE_CONFIG)
        .expect("fixture A solver setup succeeds")
        .run()
        .expect("fixture A transient solve succeeds");
    let n1 = net.node_id("n1").unwrap();

    assert_eq!(trace.sample_count(), 1501);
    assert_eq!(trace.sample(0).unwrap()[n1], 1.8);

    let fresh = fresh_metrics_from_frozen(&frozen_ab_references().a);
    let comparison = compare_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh)
        .expect("fixture A has the exact supply shape and valid initial state");
    assert_eq!(comparison.rows.len(), A_EXPECTED_ROWS);
    assert_eq!(comparison.gated_count(), A_EXPECTED_GATED);
    assert_eq!(comparison.rows[0].reference.node, "n1");
    assert!(comparison.passes());
}

#[test]
fn synthetic_comparison_requires_one_1v8_source_from_a_non_ground_node_to_ground() {
    let fresh = fresh_metrics_from_frozen(&frozen_ab_references().a);
    let second_source = format!("{}\nVextra extra 0 DC 1.8\n", fixture_a_netlist());
    let wrong_rail = replace_one(fixture_a_netlist(), "DC 1.8", "DC 1.7");
    let reversed_source = replace_one(fixture_a_netlist(), "Vdd vdd 0", "Vdd 0 vdd");

    for netlist in [&second_source, &wrong_rail, &reversed_source] {
        assert!(
            compare_synthetic_fixture(SyntheticFixture::A, netlist, &fresh).is_err(),
            "the synthetic comparison must reject an invalid rail shape"
        );
    }
}

#[test]
fn synthetic_comparison_requires_each_reference_node_to_start_at_1v8() {
    let fresh = fresh_metrics_from_frozen(&frozen_ab_references().a);
    let loaded_at_zero = replace_one(
        fixture_a_netlist(),
        "PULSE(0 0.1 200p 100p 100p 300p 2n)",
        "PULSE(0.1 0.1 200p 100p 100p 300p 2n)",
    );

    assert!(compare_synthetic_fixture(SyntheticFixture::A, &loaded_at_zero, &fresh).is_err());
}

#[test]
fn synthetic_comparison_keeps_all_b_rows_sorted_with_the_frozen_gated_count() {
    let fresh = fresh_metrics_from_frozen(&frozen_ab_references().b);
    let comparison = compare_synthetic_fixture(SyntheticFixture::B, fixture_b_netlist(), &fresh)
        .expect("fixture B compares with its frozen node set");

    assert_eq!(comparison.rows.len(), B_EXPECTED_ROWS);
    assert_eq!(comparison.gated_count(), B_EXPECTED_GATED);
    assert_eq!(
        comparison
            .rows
            .iter()
            .map(|row| &row.reference.node)
            .collect::<Vec<_>>(),
        expected_b_nodes().iter().collect::<Vec<_>>()
    );
    assert!(comparison.passes());
}

#[test]
fn synthetic_comparison_reports_a_gated_failure_without_dropping_the_row() {
    let mut fresh = fresh_metrics_from_frozen(&frozen_ab_references().a);
    fresh[0].minimum_volts = 1.0;

    let comparison = compare_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh)
        .expect("a numerically valid but wrong reference still yields a comparison");

    assert_eq!(comparison.rows.len(), 1);
    assert!(comparison.rows[0].gated);
    assert!(!comparison.rows[0].droop_pass);
    assert!(!comparison.passes());
}

#[test]
fn synthetic_state_is_complete_and_passes_after_exact_reproduction() {
    let frozen = frozen_ab_references().a;
    let fresh = fresh_metrics_from_frozen(&frozen);

    let result =
        evaluate_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh, &frozen);

    assert_eq!(result.fixture, SyntheticFixture::A);
    assert_eq!(result.completeness, Completeness::Complete);
    assert_eq!(result.verdict, FixtureVerdict::Pass);
    assert!(result
        .comparison
        .as_ref()
        .is_some_and(|comparison| comparison.passes()));
    assert_eq!(
        result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Pass
    );
    assert!(result.reference_mismatches.is_empty());
    assert!(result.diagnostics.is_empty());
}

#[test]
fn synthetic_state_is_complete_but_fails_for_a_gated_comparison_failure() {
    let mut frozen = frozen_ab_references().a;
    let mut fresh = fresh_metrics_from_frozen(&frozen);
    frozen[0].minimum_volts = 1.0;
    fresh[0].minimum_volts = 1.0;

    let result =
        evaluate_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh, &frozen);

    assert_eq!(result.completeness, Completeness::Complete);
    assert_eq!(result.verdict, FixtureVerdict::Fail);
    assert!(result
        .comparison
        .as_ref()
        .is_some_and(|comparison| !comparison.passes()));
    assert_eq!(
        result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Pass
    );
    assert!(result.reference_mismatches.is_empty());
}

#[test]
fn synthetic_state_marks_a_reproduction_mismatch_invalid_before_comparison() {
    let mut frozen = frozen_ab_references().a;
    let fresh = fresh_metrics_from_frozen(&frozen);
    frozen[0].minimum_volts = f64::from_bits(frozen[0].minimum_volts.to_bits() + 1);
    frozen[0].minimum_token = format!("{:.17e}", frozen[0].minimum_volts);

    let otherwise_passing =
        compare_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh).unwrap();
    assert!(otherwise_passing.passes());

    let result =
        evaluate_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh, &frozen);

    assert_eq!(result.completeness, Completeness::Invalid);
    assert_eq!(result.verdict, FixtureVerdict::Invalid);
    assert_eq!(
        result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Fail
    );
    assert!(result.comparison.is_none());
    assert_eq!(result.reference_mismatches.len(), 1);
    assert!(result
        .diagnostics
        .iter()
        .all(|line| !line.contains("synthetic netlist")));
}

#[test]
fn synthetic_state_marks_a_structural_reference_difference_invalid() {
    let frozen = frozen_ab_references().a;
    let fresh = Vec::new();

    let result =
        evaluate_synthetic_fixture(SyntheticFixture::A, fixture_a_netlist(), &fresh, &frozen);

    assert_eq!(result.completeness, Completeness::Invalid);
    assert_eq!(result.verdict, FixtureVerdict::Invalid);
    assert_eq!(
        result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Fail
    );
    assert!(result.comparison.is_none());
    assert!(result.reference_mismatches.is_empty());
    assert!(result
        .diagnostics
        .iter()
        .any(|line| line.contains("row count")));
}

#[test]
fn synthetic_state_marks_a_local_solver_or_netlist_error_invalid() {
    let frozen = frozen_ab_references().a;
    let fresh = fresh_metrics_from_frozen(&frozen);

    let result = evaluate_synthetic_fixture(SyntheticFixture::A, "not a netlist", &fresh, &frozen);

    assert_eq!(result.completeness, Completeness::Invalid);
    assert_eq!(result.verdict, FixtureVerdict::Invalid);
    assert_eq!(
        result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Pass
    );
    assert!(result.comparison.is_none());
    assert!(result.reference_mismatches.is_empty());
    assert!(!result.diagnostics.is_empty());
}

#[test]
fn synthetic_state_marks_process_parse_and_unattempted_oracles_unavailable() {
    for diagnostic in [
        "ngspice process did not start",
        "ngspice output could not be parsed",
        "fixture was not attempted",
        "frozen oracle was unavailable",
    ] {
        let result = SyntheticResult::unavailable(SyntheticFixture::A, diagnostic);

        assert_eq!(result.completeness, Completeness::Invalid);
        assert_eq!(result.verdict, FixtureVerdict::Invalid);
        assert_eq!(
            result.fresh_frozen_reproduction,
            FreshFrozenReproduction::Unavailable
        );
        assert!(result.comparison.is_none());
        assert!(result.reference_mismatches.is_empty());
        assert_eq!(result.diagnostics, vec![diagnostic]);
    }
}

#[test]
fn fixture_c_parser_accepts_the_approved_complete_pass_report_byte_for_byte() {
    let report = approved_fixture_c_report();
    let result = fixture_c_result(&report, true);

    assert_eq!(result.completeness, Completeness::Complete);
    assert_eq!(result.verdict, FixtureVerdict::Pass);
    assert!(result.scalar_phases_complete);
    assert_eq!(result.portable_report, report);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn fixture_c_parser_accepts_a_complete_scalar_failure() {
    let report = valid_fixture_c_failure_report();
    let result = fixture_c_result(&report, false);

    assert_eq!(result.completeness, Completeness::Complete);
    assert_eq!(result.verdict, FixtureVerdict::Fail);
    assert!(result.scalar_phases_complete);
    assert_eq!(result.portable_report, report);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn fixture_c_parser_preserves_the_real_producer_early_failure_bytes() {
    for report in [
        PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT.to_owned(),
        replace_one(
            PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT,
            "# binding_gate=NOT_RUN",
            "# binding_gate=UNAVAILABLE",
        ),
    ] {
        let result = fixture_c_result(&report, false);

        assert_eq!(result.completeness, Completeness::Invalid);
        assert_eq!(result.verdict, FixtureVerdict::Invalid);
        assert!(!result.scalar_phases_complete);
        assert_eq!(result.portable_report, report);
        assert!(result.diagnostics.is_empty());
        assert_eq!(
            render_fixture_c_report_with_failure_class(
                &result,
                FixtureCFailureClass::ChildReportedInvalid,
            ),
            report.as_bytes(),
        );
    }
}

#[test]
fn fixture_c_parser_rejects_producer_failure_header_shape_mutations() {
    let report = PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT;
    let cases = [
        remove_line(
            report,
            "# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE",
        ),
        remove_line(
            report,
            "# failure_reason=could not inspect container identity",
        ),
        replace_one(
            report,
            "# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE\n",
            "# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE\n# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE\n",
        ),
        replace_one(
            report,
            "# failure_reason=could not inspect container identity\n",
            "# failure_reason=could not inspect container identity\n# failure_reason=could not inspect container identity\n",
        ),
        swap_report_lines(
            report,
            "# failure_phase=container_identity",
            "# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE",
        ),
        swap_report_lines(
            report,
            "# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE",
            "# failure_reason=could not inspect container identity",
        ),
        move_report_line_after(
            report,
            "# failure_reason=could not inspect container identity",
            &format!("# measured_commit_sha={FIXTURE_C_TEST_COMMIT}"),
        ),
        replace_one(
            report,
            "# failure_reason=could not inspect container identity",
            "# failure_reason=",
        ),
        replace_one(
            report,
            "# failure_reason=could not inspect container identity",
            "# failure_reason=could not\tinspect container identity",
        ),
        replace_one(
            report,
            "# failure_reason=could not inspect container identity",
            "# failure_reason=could not inspect /private/tmp/container-identity",
        ),
    ];

    for malformed in cases {
        assert_fixture_c_invalid(fixture_c_result(&malformed, false));
    }
}

#[test]
fn fixture_c_parser_rejects_producer_failure_header_code_reason_mismatches() {
    let cases = [
        (
            "candidate monitor failure while sampling",
            "CONTAINER_IDENTITY_CANDIDATE_MONITOR_FAILURE",
        ),
        (
            "resource failure while measuring",
            "CONTAINER_IDENTITY_RESOURCE_FAILURE",
        ),
        (
            "backend selection has no winner",
            "CONTAINER_IDENTITY_NO_BACKEND_WINNER",
        ),
        (
            "malformed benchmark output",
            "CONTAINER_IDENTITY_MALFORMED_OUTPUT",
        ),
        (
            "could not inspect container identity",
            "CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE",
        ),
        (
            "could not inspect scratch/fixture-c/day5-producer-early-raw",
            "CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE",
        ),
        (
            "unexpected fixture state",
            "CONTAINER_IDENTITY_UNCLASSIFIED_FAILURE",
        ),
    ];

    for (reason, expected_code) in cases {
        let matching = replace_one(
            &replace_one(
                PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT,
                "# failure_reason=could not inspect container identity",
                &format!("# failure_reason={reason}"),
            ),
            "# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE",
            &format!("# failure_code={expected_code}"),
        );
        let parsed = fixture_c_result(&matching, false);
        assert_eq!(
            parsed.portable_report, matching,
            "the producer category for `{reason}` remains byte-preserving"
        );

        let mismatched = replace_one(
            &matching,
            &format!("# failure_code={expected_code}"),
            "# failure_code=CONTAINER_IDENTITY_WRONG_CATEGORY",
        );
        assert_fixture_c_invalid(fixture_c_result(&mismatched, false));
    }
}

#[test]
fn fixture_c_parser_rejects_bad_early_failure_commit_and_hash_identity() {
    let report = PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT;
    let cases = [
        replace_one(
            report,
            FIXTURE_C_TEST_COMMIT,
            "2222222222222222222222222222222222222222",
        ),
        remove_line(
            report,
            &format!("# measured_commit_sha={FIXTURE_C_TEST_COMMIT}"),
        ),
        format!("{report}# measured_commit_sha={FIXTURE_C_TEST_COMMIT}\n"),
        replace_one(
            report,
            FROZEN_REFERENCE_SHA256,
            "0000000000000000000000000000000000000000000000000000000000000000",
        ),
        remove_line(
            report,
            &format!("# input_hashes_gate_reference={FROZEN_REFERENCE_SHA256}"),
        ),
        format!("{report}# input_hashes_gate_reference={FROZEN_REFERENCE_SHA256}\n"),
    ];

    for malformed in cases {
        assert_fixture_c_invalid(fixture_c_result(&malformed, false));
    }
}

#[test]
fn fixture_c_parser_rejects_bad_early_failure_transition_status_and_binding() {
    let report = PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT;
    let cases = [
        swap_report_lines(
            report,
            "# phase_host_identity=PASS",
            "# phase_container_identity=FAIL",
        ),
        replace_one(
            report,
            "# phase_host_identity=PASS",
            "# phase_host_identity=FAIL",
        ),
        replace_one(
            report,
            "# phase_openroad_identity=NOT_RUN",
            "# phase_openroad_identity=PASS",
        ),
        replace_one(
            report,
            "# failure_phase=container_identity",
            "# failure_phase=host_identity",
        ),
        replace_one(report, "# status=FAIL", "# status=PASS"),
        replace_one(report, "# binding_gate=NOT_RUN", "# binding_gate=PASS"),
    ];

    for malformed in cases {
        assert_fixture_c_invalid(fixture_c_result(&malformed, false));
    }
    assert_fixture_c_invalid(fixture_c_result(report, true));
}

#[test]
fn fixture_c_parser_rejects_an_inconsistent_early_failure_report_layer() {
    let report = PRODUCER_EARLY_FIXTURE_C_FAILURE_REPORT;
    for malformed in [
        format!("{report}# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}\n"),
        format!(
            "{report}# measured_commit_sha={FIXTURE_C_TEST_COMMIT}\n# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}\n# input_hashes.gate_reference={FROZEN_REFERENCE_SHA256}\n"
        ),
    ] {
        assert_fixture_c_invalid(fixture_c_result(&malformed, false));
    }
}

#[test]
fn fixture_c_parser_rejects_an_invented_two_layer_early_failure_shape() {
    let mut report = approved_fixture_c_report();
    report = replace_one(&report, "# status=PASS", "# status=FAIL");
    report = replace_one(
        &report,
        "# phase_host_identity=PASS",
        "# phase_host_identity=FAIL",
    );
    for phase in [
        "container_identity",
        "openroad_identity",
        "export",
        "export_validation",
        "parse",
        "benchmark",
        "manifest",
        "comparison",
        "gate",
    ] {
        report = replace_one(
            &report,
            &format!("# phase_{phase}=PASS"),
            &format!("# phase_{phase}=NOT_RUN"),
        );
    }
    report = replace_one(
        &report,
        "# binding_gate=PASS\n",
        "# binding_gate=UNAVAILABLE\n",
    );
    report = remove_line(&report, &detailed_binding_gate_line(&report));

    assert_fixture_c_invalid(fixture_c_result(&report, false));
}

#[test]
fn fixture_c_parser_rejects_missing_or_extra_detailed_binding_rows() {
    let report = approved_fixture_c_report();
    let detail = detailed_binding_gate_line(&report);
    let missing = remove_line(&report, &detail);
    assert_fixture_c_invalid(fixture_c_result(&missing, true));

    let extra = format!("{report}\n{detail}\n");
    assert_fixture_c_invalid(fixture_c_result(&extra, true));
}

#[test]
fn fixture_c_parser_rejects_duplicate_or_wrong_frozen_reference_hashes() {
    let report = approved_fixture_c_report();
    let wrong = replace_one(
        &report,
        &format!("# input_hashes_gate_reference={FROZEN_REFERENCE_SHA256}"),
        "# input_hashes_gate_reference=0000000000000000000000000000000000000000000000000000000000000000",
    );
    assert_fixture_c_invalid(fixture_c_result(&wrong, true));

    let duplicate = format!("{report}\n# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}\n");
    assert_fixture_c_invalid(fixture_c_result(&duplicate, true));
}

#[test]
fn fixture_c_parser_rejects_wrong_commit_and_frozen_scalar_tokens() {
    let report = approved_fixture_c_report();
    let wrong_commit = replace_one(
        &report,
        &format!("# measured_commit_sha={FIXTURE_C_TEST_COMMIT}"),
        "# measured_commit_sha=2222222222222222222222222222222222222222",
    );
    assert_fixture_c_invalid(fixture_c_result(&wrong_commit, true));

    let wrong_reference = replace_one(
        &report,
        "reference_drop_V=1.200000000e-3",
        "reference_drop_V=1.199000000e-3",
    );
    assert_fixture_c_invalid(fixture_c_result(&wrong_reference, true));

    let wrong_tolerance = replace_one(
        &report,
        "tolerance_V=2.400000000e-5",
        "tolerance_V=2.500000000e-5",
    );
    assert_fixture_c_invalid(fixture_c_result(&wrong_tolerance, true));
}

#[test]
fn fixture_c_parser_rejects_missing_or_not_run_required_phases() {
    let report = approved_fixture_c_report();
    let missing = remove_line(&report, "# phase_parse=PASS");
    assert_fixture_c_invalid(fixture_c_result(&missing, true));

    for phase in ["comparison", "gate"] {
        let not_run = replace_one(
            &report,
            &format!("# phase_{phase}=PASS"),
            &format!("# phase_{phase}=NOT_RUN"),
        );
        let result = fixture_c_result(&not_run, true);
        assert!(!result.scalar_phases_complete, "{phase} is incomplete");
        assert_fixture_c_invalid(result);
    }
}

#[test]
fn fixture_c_parser_rejects_outer_status_and_child_status_disagreement() {
    let pass_report = approved_fixture_c_report();
    assert_fixture_c_invalid(fixture_c_result(&pass_report, false));

    let failure_status = replace_one(&pass_report, "# status=PASS", "# status=FAIL");
    assert_fixture_c_invalid(fixture_c_result(&failure_status, true));

    let duplicate_status = format!("{pass_report}\n# status=PASS\n");
    assert_fixture_c_invalid(fixture_c_result(&duplicate_status, true));
}

#[test]
fn fixture_c_parser_rejects_every_summary_and_detailed_verdict_disagreement() {
    let passing = approved_fixture_c_report();
    let failing = valid_fixture_c_failure_report();
    let cases = [
        (
            replace_one(&failing, "# binding_gate=FAIL\n", "# binding_gate=PASS\n"),
            false,
        ),
        (
            replace_one(&passing, "# binding_gate=PASS\n", "# binding_gate=FAIL\n"),
            true,
        ),
        (
            replace_one(
                &passing,
                "# binding_gate=PASS\n",
                "# binding_gate=UNAVAILABLE\n",
            ),
            true,
        ),
        (
            replace_one(
                &failing,
                "# binding_gate=FAIL\n",
                "# binding_gate=UNAVAILABLE\n",
            ),
            false,
        ),
    ];

    for (report, child_succeeded) in cases {
        let result = fixture_c_result(&report, child_succeeded);
        assert!(
            result.scalar_phases_complete,
            "phase completeness is independent of a later verdict disagreement"
        );
        assert_fixture_c_invalid(result);
    }
}

#[test]
fn fixture_c_parser_rejects_swapped_phase_lines() {
    let report = approved_fixture_c_report();
    let swapped = swap_report_lines(
        &report,
        "# phase_output_preflight=PASS",
        "# phase_host_identity=PASS",
    );

    assert_fixture_c_invalid(fixture_c_result(&swapped, true));
}

#[test]
fn fixture_c_parser_rejects_a_phase_moved_out_of_frozen_order() {
    let report = approved_fixture_c_report();
    let reordered = move_report_line_before(
        &report,
        "# phase_gate=PASS",
        "# phase_output_preflight=PASS",
    );

    assert_fixture_c_invalid(fixture_c_result(&reordered, true));
}

#[test]
fn fixture_c_parser_rejects_a_binding_summary_before_the_phase_layer() {
    let report = approved_fixture_c_report();
    let moved_summary = move_report_line_before(
        &report,
        "# binding_gate=PASS",
        "# phase_output_preflight=PASS",
    );

    assert_fixture_c_invalid(fixture_c_result(&moved_summary, true));
}

#[test]
fn fixture_c_parser_rejects_a_detailed_binding_row_in_the_outer_layer() {
    let report = approved_fixture_c_report();
    let detail = detailed_binding_gate_line(&report);
    let moved_detail = move_report_line_after(&report, &detail, "# binding_gate=PASS");

    assert_fixture_c_invalid(fixture_c_result(&moved_detail, true));
}

#[test]
fn fixture_c_parser_rejects_outer_status_moved_to_the_embedded_report() {
    let report = approved_fixture_c_report();
    let moved_status = move_report_line_after(
        &report,
        "# status=PASS",
        &format!("# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}"),
    );

    let result = fixture_c_result(&moved_status, true);
    assert!(result.scalar_phases_complete);
    assert_fixture_c_invalid(result);
}

#[test]
fn fixture_c_parser_rejects_outer_input_hash_moved_to_the_embedded_report() {
    let report = approved_fixture_c_report();
    let moved_hash = move_report_line_after(
        &report,
        &format!("# input_hashes_gate_reference={FROZEN_REFERENCE_SHA256}"),
        &format!("# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}"),
    );

    let result = fixture_c_result(&moved_hash, true);
    assert!(result.scalar_phases_complete);
    assert_fixture_c_invalid(result);
}

#[test]
fn fixture_c_parser_rejects_outer_manifest_hash_moved_to_the_embedded_report() {
    let report = approved_fixture_c_report();
    let moved_hash = move_report_line_after(
        &report,
        &format!("# manifest_input_sha256_gate_reference={FROZEN_REFERENCE_SHA256}"),
        &format!("# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}"),
    );

    let result = fixture_c_result(&moved_hash, true);
    assert!(result.scalar_phases_complete);
    assert_fixture_c_invalid(result);
}

#[test]
fn fixture_c_parser_rejects_embedded_frozen_hash_moved_to_the_outer_report() {
    let report = approved_fixture_c_report();
    let moved_hash = move_report_line_before(
        &report,
        &format!("# frozen_reference_sha256={FROZEN_REFERENCE_SHA256}"),
        "# phase_output_preflight=PASS",
    );

    let result = fixture_c_result(&moved_hash, true);
    assert!(result.scalar_phases_complete);
    assert_fixture_c_invalid(result);
}

#[test]
fn fixture_c_parser_rejects_embedded_input_hash_moved_to_the_outer_report() {
    let report = approved_fixture_c_report();
    let moved_hash = move_report_line_before(
        &report,
        &format!("# input_hashes.gate_reference={FROZEN_REFERENCE_SHA256}"),
        "# phase_output_preflight=PASS",
    );

    let result = fixture_c_result(&moved_hash, true);
    assert!(result.scalar_phases_complete);
    assert_fixture_c_invalid(result);
}

fn fixture_state(completeness: Completeness, verdict: FixtureVerdict) -> FixtureState {
    FixtureState {
        completeness,
        verdict,
    }
}

#[test]
fn decision_go_requires_three_complete_passing_fixture_states() {
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);

    assert_eq!(decide(pass, pass, pass), GateDecision::Go);
}

#[test]
fn decision_kills_for_each_complete_gated_fixture_failure() {
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let fail = fixture_state(Completeness::Complete, FixtureVerdict::Fail);

    assert_eq!(decide(fail, pass, pass), GateDecision::Kill);
    assert_eq!(decide(pass, fail, pass), GateDecision::Kill);
    assert_eq!(decide(pass, pass, fail), GateDecision::Kill);
}

#[test]
fn decision_kills_when_multiple_complete_fixture_states_fail() {
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let fail = fixture_state(Completeness::Complete, FixtureVerdict::Fail);

    assert_eq!(decide(fail, fail, pass), GateDecision::Kill);
}

#[test]
fn decision_gives_invalid_precedence_over_any_fixture_failure() {
    let fail = fixture_state(Completeness::Complete, FixtureVerdict::Fail);
    let incomplete = fixture_state(Completeness::Invalid, FixtureVerdict::Invalid);
    let inconsistent = fixture_state(Completeness::Complete, FixtureVerdict::Invalid);

    assert_eq!(decide(fail, incomplete, fail), GateDecision::Invalid);
    assert_eq!(decide(fail, inconsistent, fail), GateDecision::Invalid);
}

#[test]
fn decision_marks_absent_fixture_evidence_invalid() {
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let absent = fixture_state(Completeness::Invalid, FixtureVerdict::Invalid);

    assert_eq!(decide(absent, pass, pass), GateDecision::Invalid);
}

#[test]
fn decision_uses_typed_gated_fixture_states_not_informational_row_prose() {
    let informational_a_failure = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let informational_b_failure = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let c_pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);

    assert_eq!(
        decide(informational_a_failure, informational_b_failure, c_pass),
        GateDecision::Go
    );
}

fn report_hashes() -> FrozenHashSummary {
    FrozenHashSummary {
        gate_contract: "a".repeat(64),
        fixture_a: "b".repeat(64),
        fixture_b: "c".repeat(64),
        fixture_c_analysis: "d".repeat(64),
        reference: "e".repeat(64),
    }
}

fn portable_tool_fields() -> [(&'static str, &'static str); 4] {
    [
        ("package_manager", "homebrew"),
        ("version", "47"),
        ("architecture", "arm64"),
        ("direct_solver", "KLU"),
    ]
}

#[test]
fn ngspice_identity_renders_only_fixed_portable_fields() {
    let identity = NgspiceIdentity {
        executable: PathBuf::from("/private/host-only/ngspice"),
        package_manager: "homebrew",
        version: "47",
        architecture: "arm64",
        direct_solver: "KLU",
    };
    assert_eq!(identity.report_fields(), portable_tool_fields());

    let a_result = synthetic_result(
        SyntheticFixture::A,
        Completeness::Complete,
        FixtureVerdict::Pass,
        Some(report_comparison("A", 1, 1)),
        FreshFrozenReproduction::Pass,
    );
    let b_result = synthetic_result(
        SyntheticFixture::B,
        Completeness::Complete,
        FixtureVerdict::Pass,
        Some(report_comparison("B", 49, 100)),
        FreshFrozenReproduction::Pass,
    );
    let a = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        identity.report_fields(),
        &report_hashes(),
        &a_result,
    );
    let b = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        identity.report_fields(),
        &report_hashes(),
        &b_result,
    );
    let c = render_fixture_c_report(&FixtureCResult {
        completeness: Completeness::Invalid,
        verdict: FixtureVerdict::Invalid,
        scalar_phases_complete: false,
        portable_report: String::new(),
        diagnostics: vec!["fixture-C is not prepared".into()],
    });
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let decision = render_decision_report(
        "1111111111111111111111111111111111111111",
        "safe-label",
        pass,
        pass,
        pass,
        [&a, &b, &c],
        &docker_evidence(),
        GateDecision::Go,
    );

    let executable = identity.executable.as_os_str().as_encoded_bytes();
    for report in [&a, &b, &c, &decision] {
        assert!(
            !report
                .windows(executable.len())
                .any(|window| window == executable),
            "prepared reports must not render the resolved executable path"
        );
    }
}

fn report_comparison(fixture: &str, gated: usize, row_count: usize) -> FixtureComparison {
    FixtureComparison {
        fixture: fixture.to_owned(),
        rows: (0..row_count)
            .map(|index| {
                let gated_row = index < gated;
                NodeComparison {
                    reference: ReferenceMetric::new(
                        if fixture == "A" {
                            "n1".to_owned()
                        } else {
                            format!("n{}_{}", index / 10, index % 10)
                        },
                        1.8,
                        1.0e-3 + (index as f64 * 1.0e-6),
                        100.0 + index as f64,
                    ),
                    measured: NodeMetric {
                        node: if fixture == "A" {
                            "n1".to_owned()
                        } else {
                            format!("n{}_{}", index / 10, index % 10)
                        },
                        minimum_volts: 1.8,
                        droop_volts: 1.0e-3 + (index as f64 * 1.0e-6),
                        peak_ps: 100 + index as u64,
                    },
                    absolute_error_volts: 0.0,
                    percentage_error: Some(0.0),
                    tolerance_volts: 50.0e-6,
                    time_error_ps: 0.0,
                    gated: gated_row,
                    droop_pass: true,
                    timing_pass: true,
                }
            })
            .collect(),
    }
}

fn synthetic_result(
    fixture: SyntheticFixture,
    completeness: Completeness,
    verdict: FixtureVerdict,
    comparison: Option<FixtureComparison>,
    fresh_frozen_reproduction: FreshFrozenReproduction,
) -> SyntheticResult {
    SyntheticResult {
        fixture,
        completeness,
        verdict,
        comparison,
        fresh_frozen_reproduction,
        reference_mismatches: Vec::new(),
        diagnostics: Vec::new(),
    }
}

fn expected_synthetic_header(
    fixture: &str,
    completeness: &str,
    reproduction: &str,
    mismatch_count: usize,
    expected_rows: usize,
    expected_gated: usize,
    observed_rows: usize,
    observed_gated: usize,
) -> String {
    format!(
        "# PowerScope week-one synthetic gate report\n\
         # fixture={fixture}\n\
         # measured_commit_sha=1111111111111111111111111111111111111111\n\
         # package_manager=homebrew\n\
         # version=47\n\
         # architecture=arm64\n\
         # direct_solver=KLU\n\
         # frozen_hash_gate_contract_sha256={}\n\
         # frozen_hash_fixture_a_sha256={}\n\
         # frozen_hash_fixture_b_sha256={}\n\
         # frozen_hash_fixture_c_analysis_sha256={}\n\
         # frozen_hash_reference_sha256={}\n\
         # timestep_ps=1\n\
         # window_ps=1500\n\
         # completeness={completeness}\n\
         # fresh_frozen_reproduction={reproduction}\n\
         # fresh_frozen_mismatch_count={mismatch_count}\n\
         # expected_node_count={expected_rows}\n\
         # expected_gated_count={expected_gated}\n\
         # node_count={observed_rows}\n\
         # gated_count={observed_gated}\n",
        "a".repeat(64),
        "b".repeat(64),
        "c".repeat(64),
        "d".repeat(64),
        "e".repeat(64),
    )
}

#[test]
fn report_render_a_pass_is_exact_portable_bytes() {
    let comparison = report_comparison("A", 1, 1);
    let result = synthetic_result(
        SyntheticFixture::A,
        Completeness::Complete,
        FixtureVerdict::Pass,
        Some(comparison.clone()),
        FreshFrozenReproduction::Pass,
    );

    let actual = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &result,
    );
    let expected = format!(
        "{}{}# verdict=PASS\n",
        expected_synthetic_header("A", "COMPLETE", "PASS", 0, 1, 1, 1, 1),
        comparison.render_report(),
    );

    assert_eq!(actual, expected.into_bytes());
}

#[test]
fn report_render_a_fail_is_exact_portable_bytes() {
    let mut comparison = report_comparison("A", 1, 1);
    comparison.rows[0].absolute_error_volts = 51.0e-6;
    comparison.rows[0].droop_pass = false;
    let result = synthetic_result(
        SyntheticFixture::A,
        Completeness::Complete,
        FixtureVerdict::Fail,
        Some(comparison.clone()),
        FreshFrozenReproduction::Pass,
    );

    let actual = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &result,
    );
    let expected = format!(
        "{}{}# verdict=FAIL\n",
        expected_synthetic_header("A", "COMPLETE", "PASS", 0, 1, 1, 1, 1),
        comparison.render_report(),
    );

    assert_eq!(actual, expected.into_bytes());
}

#[test]
fn report_render_a_invalid_is_exact_portable_bytes() {
    let mut result = synthetic_result(
        SyntheticFixture::A,
        Completeness::Invalid,
        FixtureVerdict::Invalid,
        None,
        FreshFrozenReproduction::Fail,
    );
    result.reference_mismatches.push(ReferenceMismatch {
        node: "n1".into(),
        fresh_minimum_volts: 1.7,
        frozen_minimum_volts: 1.8,
        fresh_peak_seconds: 1.0e-9,
        frozen_peak_seconds: 2.0e-9,
    });
    result
        .diagnostics
        .push("internal detail is intentionally not rendered".into());

    let actual = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &result,
    );
    let expected = format!(
        "{}# fresh_frozen_mismatch node=n1 fresh_minimum_V=1.69999999999999996e0 frozen_minimum_V=1.80000000000000004e0 fresh_peak_s=1.00000000000000006e-9 frozen_peak_s=2.00000000000000012e-9\n\
         # diagnostic_count=1\n\
         # comparison=UNAVAILABLE\n\
         # verdict=INVALID\n",
        expected_synthetic_header("A", "INVALID", "FAIL", 1, 1, 1, 0, 0),
    );

    assert_eq!(actual, expected.into_bytes());
}

#[test]
fn report_render_a_unavailable_oracle_is_exact_portable_bytes() {
    let result = SyntheticResult::unavailable(SyntheticFixture::A, "ngspice process did not start");

    let actual = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &result,
    );
    let expected = format!(
        "{}# diagnostic_count=1\n# comparison=UNAVAILABLE\n# verdict=INVALID\n",
        expected_synthetic_header("A", "INVALID", "UNAVAILABLE", 0, 1, 1, 0, 0),
    );

    assert_eq!(actual, expected.into_bytes());
}

#[test]
fn report_render_b_keeps_all_one_hundred_rows_in_exact_bytes() {
    let comparison = report_comparison("B", 49, 100);
    let result = synthetic_result(
        SyntheticFixture::B,
        Completeness::Complete,
        FixtureVerdict::Pass,
        Some(comparison.clone()),
        FreshFrozenReproduction::Pass,
    );

    let actual = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &result,
    );
    let expected = format!(
        "{}{}# verdict=PASS\n",
        expected_synthetic_header("B", "COMPLETE", "PASS", 0, 100, 49, 100, 49),
        comparison.render_report(),
    );

    assert_eq!(actual, expected.into_bytes());
    assert_eq!(comparison.rows.len(), 100);
    assert_eq!(comparison.gated_count(), 49);
}

#[test]
fn report_render_fixture_c_copies_parsed_compact_evidence_byte_for_byte() {
    let compact = approved_fixture_c_report();
    let result = fixture_c_result(&compact, true);

    assert_eq!(
        render_fixture_c_report(&result),
        compact.as_bytes(),
        "valid parsed fixture-C evidence is not reformatted"
    );
}

#[test]
fn report_render_fixture_c_invalid_uses_fixed_portable_wrapper() {
    let result = FixtureCResult {
        completeness: Completeness::Invalid,
        verdict: FixtureVerdict::Invalid,
        scalar_phases_complete: false,
        portable_report: String::new(),
        diagnostics: vec!["/Users/private/diagnostic".into()],
    };

    assert_eq!(
        render_fixture_c_report(&result),
        b"# PowerScope fixture-C static cross-check\n# status=INVALID\n# failure_code=CHILD_EVIDENCE_INVALID\n"
    );
}

#[test]
fn report_fixture_c_failure_classes_have_exact_portable_wrapper_and_decision_bytes() {
    let invalid = FixtureCResult {
        completeness: Completeness::Invalid,
        verdict: FixtureVerdict::Invalid,
        scalar_phases_complete: false,
        portable_report: String::new(),
        diagnostics: vec!["/Users/private/path token=abc123".into()],
    };
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let classes = [
        FixtureCFailureClass::None,
        FixtureCFailureClass::NotStartedPreflight,
        FixtureCFailureClass::NotStartedCargoIdentity,
        FixtureCFailureClass::ChildReportedInvalid,
        FixtureCFailureClass::ChildEvidenceInvalid,
        FixtureCFailureClass::ChildTimeout,
        FixtureCFailureClass::ChildTimeoutForced,
        FixtureCFailureClass::ChildInterrupted,
        FixtureCFailureClass::ChildInterruptedForced,
        FixtureCFailureClass::ChildForcedTermination,
    ];

    for class in classes {
        let c = render_fixture_c_report_with_failure_class(&invalid, class);
        assert_eq!(
            c,
            format!(
                "# PowerScope fixture-C static cross-check\n# status=INVALID\n# failure_code={}\n",
                class.as_str()
            )
            .into_bytes()
        );
        let decision = render_decision_report_with_failure_class(
            "1111111111111111111111111111111111111111",
            "safe-label",
            pass,
            pass,
            fixture_state(Completeness::Invalid, FixtureVerdict::Invalid),
            [b"a\n", b"b\n", &c],
            &docker_evidence(),
            GateDecision::Invalid,
            class,
        );
        assert!(decision
            .windows(b"/Users/private/path".len())
            .all(|window| window != b"/Users/private/path"));
        assert!(decision
            .windows(b"token=abc123".len())
            .all(|window| window != b"token=abc123"));
        assert!(decision
            .ends_with(format!("# fixture_c_failure_class={}\n", class.as_str()).as_bytes()));
    }
}

#[test]
fn report_fixture_c_parseable_invalid_is_copied_byte_for_byte_with_reported_invalid_class() {
    let compact =
        "# PowerScope fixture-C static cross-check\n# status=INVALID\n# phase_gate=NOT_RUN\n";
    let invalid = FixtureCResult {
        completeness: Completeness::Invalid,
        verdict: FixtureVerdict::Invalid,
        scalar_phases_complete: false,
        portable_report: compact.into(),
        diagnostics: Vec::new(),
    };
    assert_eq!(
        render_fixture_c_report_with_failure_class(
            &invalid,
            FixtureCFailureClass::ChildReportedInvalid,
        ),
        compact.as_bytes()
    );
}

fn docker_evidence() -> DockerEvidenceSummary {
    DockerEvidenceSummary {
        receipts_valid: true,
        attempt_count: 4,
        completion_count: 4,
        cidfile_count: 3,
        owned_container_count: 2,
        cleanup_required: true,
        all_recorded_ids_absent: true,
        label_set_empty: true,
    }
}

fn expected_decision_report(
    result: &str,
    a_completeness: &str,
    a_verdict: &str,
    b_completeness: &str,
    b_verdict: &str,
    c_completeness: &str,
    c_verdict: &str,
) -> String {
    format!(
        "# PowerScope week-one gate decision\n\
         # measured_commit_sha=1111111111111111111111111111111111111111\n\
         # run_label=day5-safe\n\
         # report_sha256_a=87428fc522803d31065e7bce3cf03fe475096631e5e07bbd7a0fde60c4cf25c7\n\
         # report_sha256_b=0263829989b6fd954f72baaf2fc64bc2e2f01d692d4de72986ea808f6e99813f\n\
         # report_sha256_c=a3a5e715f0cc574a73c3f9bebb6bc24f32ffd5b67b387244c2c909da779a1478\n\
         # fixture_a_completeness={a_completeness}\n\
         # fixture_a_verdict={a_verdict}\n\
         # fixture_b_completeness={b_completeness}\n\
         # fixture_b_verdict={b_verdict}\n\
         # fixture_c_completeness={c_completeness}\n\
         # fixture_c_verdict={c_verdict}\n\
         # docker_receipts_valid=true\n\
         # docker_attempt_count=4\n\
         # docker_completion_count=4\n\
         # docker_cidfile_count=3\n\
         # docker_owned_container_count=2\n\
         # docker_cleanup_required=true\n\
         # docker_all_recorded_ids_absent=true\n\
         # docker_label_set_empty=true\n\
         # all_pass_rule=GO only if every gated A/B row and the fixture-C scalar pass\n\
         # result={result}\n\
         # caveat=The current stimulus is not validated as resembling a real chip.\n\
         # caveat=Accuracy is established only on the three frozen networks.\n\
         # caveat=No speed or scale claim is established.\n\
         # caveat=This is not signoff quality.\n\
         # caveat=Fixture C is static and establishes no real-design transient behavior.\n\
         # caveat=PowerScope and PDNSim share extraction, so physical extraction is not independently validated.\n\
         # caveat=Fixture-C gates one worst-drop scalar; per-instance values are diagnostic.\n"
    ) + "# fixture_c_failure_class=NONE\n"
}

#[test]
fn report_render_decision_go_is_exact_and_includes_cleanup_proof() {
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let actual = render_decision_report(
        "1111111111111111111111111111111111111111",
        "day5-safe",
        pass,
        pass,
        pass,
        [b"a\n", b"b\n", b"c\n"],
        &docker_evidence(),
        GateDecision::Go,
    );

    assert_eq!(
        actual,
        expected_decision_report("GO", "COMPLETE", "PASS", "COMPLETE", "PASS", "COMPLETE", "PASS")
            .into_bytes()
    );
}

#[test]
fn report_render_decision_kill_is_exact_and_includes_typed_states() {
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let fail = fixture_state(Completeness::Complete, FixtureVerdict::Fail);
    let actual = render_decision_report(
        "1111111111111111111111111111111111111111",
        "day5-safe",
        pass,
        fail,
        pass,
        [b"a\n", b"b\n", b"c\n"],
        &docker_evidence(),
        GateDecision::Kill,
    );
    let expected = expected_decision_report(
        "KILL", "COMPLETE", "PASS", "COMPLETE", "FAIL", "COMPLETE", "PASS",
    );

    assert_eq!(actual, expected.into_bytes());
}

#[test]
fn report_render_decision_invalid_is_exact_and_never_includes_private_ids() {
    let invalid = fixture_state(Completeness::Invalid, FixtureVerdict::Invalid);
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let actual = render_decision_report(
        "1111111111111111111111111111111111111111",
        "day5-safe",
        invalid,
        pass,
        pass,
        [b"a\n", b"b\n", b"c\n"],
        &docker_evidence(),
        GateDecision::Invalid,
    );
    let expected = expected_decision_report(
        "INVALID", "INVALID", "INVALID", "COMPLETE", "PASS", "COMPLETE", "PASS",
    );

    assert_eq!(actual, expected.into_bytes());
}

#[test]
fn report_container_id_accepts_only_docker_short_and_full_lowercase_hex() {
    let short = ContainerId::parse("0123456789ab").expect("12 lowercase hex characters parse");
    let full = ContainerId::parse(&"a".repeat(64)).expect("64 lowercase hex characters parse");

    assert_eq!(short.as_str(), "0123456789ab");
    assert_eq!(full.as_str(), "a".repeat(64));
}

#[test]
fn report_container_id_rejects_every_other_shape() {
    for invalid in [
        "0123456789a",
        "0123456789abc",
        "0123456789AB",
        "0123456789ag",
        "",
        "a",
    ] {
        assert!(
            ContainerId::parse(invalid).is_err(),
            "`{invalid}` must not be accepted as a Docker container ID"
        );
    }
    assert!(ContainerId::parse(&"A".repeat(64)).is_err());
    assert!(ContainerId::parse(&"a".repeat(63)).is_err());
}

#[test]
fn report_container_id_coalesces_a_short_id_to_its_unique_full_id() {
    let short = ContainerId::parse("abcdef012345").unwrap();
    let full = ContainerId::parse(&format!("abcdef012345{}", "6".repeat(52))).unwrap();
    let ids = [short, full.clone()].into_iter().collect::<BTreeSet<_>>();

    let coalesced = coalesce_container_ids(&ids).unwrap();

    assert_eq!(coalesced, [full].into_iter().collect());
}

#[test]
fn report_container_id_rejects_an_ambiguous_short_prefix_before_cleanup() {
    let short = ContainerId::parse("abcdef012345").unwrap();
    let first = ContainerId::parse(&format!("abcdef012345{}", "6".repeat(52))).unwrap();
    let second = ContainerId::parse(&format!("abcdef012345{}", "7".repeat(52))).unwrap();
    let ids = [short, first, second].into_iter().collect::<BTreeSet<_>>();

    assert!(coalesce_container_ids(&ids).is_err());
}

#[test]
fn report_container_id_preserves_disjoint_short_and_full_ids() {
    let short = ContainerId::parse("abcdef012345").unwrap();
    let full = ContainerId::parse(&format!("fedcba987654{}", "6".repeat(52))).unwrap();
    let ids = [short.clone(), full.clone()]
        .into_iter()
        .collect::<BTreeSet<_>>();

    assert_eq!(coalesce_container_ids(&ids).unwrap(), ids);
}

#[test]
fn report_targets_derive_all_four_suffixes_from_a_validated_prefix() {
    let targets = ReportTargets::from_prefix(Path::new("results/day5-gate")).unwrap();

    assert_eq!(targets.a, Path::new("results/day5-gate-a.txt"));
    assert_eq!(targets.b, Path::new("results/day5-gate-b.txt"));
    assert_eq!(targets.c, Path::new("results/day5-gate-c.txt"));
    assert_eq!(
        targets.decision,
        Path::new("results/day5-gate-decision.txt")
    );
}

const APPROVED_RAW_SCRATCH: &str = "scratch/fixture-c/day5-safe-raw";
const APPROVED_C_SCRATCH: &str = "scratch/fixture-c/day5-safe-c.txt";
const APPROVED_DOCKER_SCRATCH: &str = "scratch/fixture-c/day5-safe-docker";

fn portable_fixture_c_compact_report() -> String {
    approved_fixture_c_report()
        .replace("scratch/fixture-c/final-1", APPROVED_RAW_SCRATCH)
        .replace(
            "docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt",
            APPROVED_C_SCRATCH,
        )
}

fn portable_report_set() -> ReportSet {
    let a_result = synthetic_result(
        SyntheticFixture::A,
        Completeness::Complete,
        FixtureVerdict::Pass,
        Some(report_comparison("A", 1, 1)),
        FreshFrozenReproduction::Pass,
    );
    let b_result = synthetic_result(
        SyntheticFixture::B,
        Completeness::Complete,
        FixtureVerdict::Pass,
        Some(report_comparison("B", 49, 100)),
        FreshFrozenReproduction::Pass,
    );
    let a = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &a_result,
    );
    let b = render_synthetic_report(
        "1111111111111111111111111111111111111111",
        portable_tool_fields(),
        &report_hashes(),
        &b_result,
    );
    let c = portable_fixture_c_compact_report().into_bytes();
    let pass = fixture_state(Completeness::Complete, FixtureVerdict::Pass);
    let decision = render_decision_report(
        "1111111111111111111111111111111111111111",
        "day5-safe",
        pass,
        pass,
        pass,
        [&a, &b, &c],
        &docker_evidence(),
        GateDecision::Go,
    );
    ReportSet { a, b, c, decision }
}

fn portability_context<'a>(
    attempt_token: Option<&'a str>,
    observed_container_ids: &'a BTreeSet<ContainerId>,
) -> PortabilityContext<'a> {
    PortabilityContext {
        attempt_token,
        observed_container_ids,
        approved_scratch_paths: [
            APPROVED_RAW_SCRATCH,
            APPROVED_C_SCRATCH,
            APPROVED_DOCKER_SCRATCH,
        ],
    }
}

fn report_with_added_a_line(line: &str) -> ReportSet {
    let mut reports = portable_report_set();
    reports.a.extend_from_slice(line.as_bytes());
    reports.a.push(b'\n');
    reports
}

#[test]
fn report_portability_accepts_all_frozen_data_reports_and_verbatim_comparisons() {
    let reports = portable_report_set();
    let observed = BTreeSet::new();
    let a = String::from_utf8(reports.a.clone()).unwrap();
    let b = String::from_utf8(reports.b.clone()).unwrap();

    assert!(a.contains("# fixture A\n"));
    assert!(b.contains("# fixture B\n"));
    assert!(reports
        .c
        .starts_with(b"# PowerScope fixture-C static cross-check\n"));
    validate_portable_reports(&reports, &portability_context(None, &observed))
        .expect("A, B, compact C, and the decision report are portable frozen evidence");
}

#[test]
fn report_portability_allows_legitimate_full_hashes_and_image_digests() {
    let mut reports = portable_report_set();
    reports.decision.extend_from_slice(
        format!(
            "# allowed_hash={}\n# image_digest=sha256:{}\n",
            "a".repeat(64),
            "b".repeat(64)
        )
        .as_bytes(),
    );
    let observed = BTreeSet::new();

    validate_portable_reports(&reports, &portability_context(None, &observed))
        .expect("legitimate hashes are not generic container-ID leaks");
}

#[test]
fn report_portability_allows_id_and_attempt_token_substrings_inside_full_hashes() {
    let short = ContainerId::parse("abcdef012345").unwrap();
    let observed = [short.clone()].into_iter().collect::<BTreeSet<_>>();
    let attempt_token = "0123456789abcdef0123456789abcdef";
    let mut reports = portable_report_set();
    reports.decision.extend_from_slice(
        format!(
            "# frozen_hash_with_short_id={}{}\n# frozen_hash_with_attempt_nonce={}{}\n",
            short.as_str(),
            "a".repeat(52),
            attempt_token,
            "b".repeat(32),
        )
        .as_bytes(),
    );

    validate_portable_reports(
        &reports,
        &portability_context(Some(attempt_token), &observed),
    )
    .expect("an embedded prefix is not an exact leaked identifier");
}

#[test]
fn report_portability_rejects_sensitive_colon_and_spaced_delimiter_fields() {
    let observed = BTreeSet::new();
    for line in [
        "# OPENAI_API_KEY: value",
        "# pid:1234",
        "# process: 1234",
        "# process_id : 1234",
        "# session : local-session",
        "# session_id:\tlocal-session",
        "# PATH : inherited-toolchain",
    ] {
        let reports = report_with_added_a_line(line);
        assert!(
            validate_portable_reports(&reports, &portability_context(None, &observed)).is_err(),
            "{line} must be rejected as a sensitive field"
        );
    }
}

#[test]
fn report_portability_rejects_sensitive_colon_fields_nested_in_text() {
    let observed = BTreeSet::new();
    for line in [
        "# exact_command=OPENAI_API_KEY: value",
        "# diagnostic process: 1234",
        "# docker=PATH: inherited-toolchain",
    ] {
        let reports = report_with_added_a_line(line);
        assert!(
            validate_portable_reports(&reports, &portability_context(None, &observed)).is_err(),
            "{line} must not bypass a sensitive field check"
        );
    }
}

#[test]
fn report_portability_rejects_normalized_secret_key_suffixes() {
    let observed = BTreeSet::new();
    for line in [
        "# GOOGLE_API_KEY=value",
        "# GEMINI_API_KEY=value",
        "# DATABASE_PASSWORD=value",
        "# CUSTOM_TOKEN=value",
        "# SSH_PRIVATE_KEY=value",
    ] {
        let reports = report_with_added_a_line(line);
        assert!(
            validate_portable_reports(&reports, &portability_context(None, &observed)).is_err(),
            "{line} must be rejected as a secret field"
        );
    }
}

#[test]
fn report_portability_rejects_nested_sensitive_keys_with_separate_delimiter_tokens() {
    let observed = BTreeSet::new();
    for line in [
        "# diagnostic OPENAI_API_KEY : value",
        "# diagnostic OPENAI_API_KEY = value",
        "# exact_command=OPENAI_API_KEY : value",
        "# exact_command=OPENAI_API_KEY = value",
    ] {
        let reports = report_with_added_a_line(line);
        assert!(
            validate_portable_reports(&reports, &portability_context(None, &observed)).is_err(),
            "{line} must not bypass a sensitive field check"
        );
    }
}

#[test]
fn report_portability_allows_non_path_field_names_that_contain_path() {
    let reports = report_with_added_a_line("# pathology_status=clear");
    let observed = BTreeSet::new();

    validate_portable_reports(&reports, &portability_context(None, &observed))
        .expect("a non-path field name is not a path-valued field");
}

#[test]
fn report_portability_allows_exact_scratch_paths_after_colon_delimiters() {
    let observed = BTreeSet::new();
    for line in [
        format!("# raw_path: {APPROVED_RAW_SCRATCH}"),
        format!("# compact_path : {APPROVED_C_SCRATCH}"),
        format!("# docker_dir:\t{APPROVED_DOCKER_SCRATCH}"),
    ] {
        let reports = report_with_added_a_line(&line);
        validate_portable_reports(&reports, &portability_context(None, &observed))
            .expect("an exact approved scratch path remains portable after a colon delimiter");
    }
}

#[test]
fn report_portability_rejects_users_absolute_path() {
    let reports = report_with_added_a_line("# diagnostic=/Users/person/private.log");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_any_other_absolute_path_token() {
    let reports = report_with_added_a_line("# diagnostic=/private/tmp/gate.log");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_unapproved_relative_path_fields() {
    let reports = report_with_added_a_line("# evidence_path=scratch/fixture-c/day5-other-raw");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_a_bare_unapproved_relative_path_token() {
    let reports = report_with_added_a_line("# docs/benchmarks/results/unknown.txt");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_pid_fields() {
    let reports = report_with_added_a_line("# pid=1234");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_process_id_fields() {
    let reports = report_with_added_a_line("# process_id=1234");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_session_fields() {
    let reports = report_with_added_a_line("# session=local-session");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_session_id_fields() {
    let reports = report_with_added_a_line("# session_id=local-session");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_path_environment_fields() {
    let reports = report_with_added_a_line("# PATH=/opt/homebrew/bin");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_known_secret_environment_fields() {
    let reports = report_with_added_a_line("# OPENAI_API_KEY=not-a-secret");
    let observed = BTreeSet::new();

    assert!(validate_portable_reports(&reports, &portability_context(None, &observed)).is_err());
}

#[test]
fn report_portability_rejects_the_exact_attempt_token() {
    let token = "0123456789abcdef0123456789abcdef";
    let reports = report_with_added_a_line(&format!("# leaked={token}"));
    let observed = BTreeSet::new();

    assert!(
        validate_portable_reports(&reports, &portability_context(Some(token), &observed)).is_err()
    );
}

#[test]
fn report_portability_rejects_each_exact_observed_container_id() {
    let short = ContainerId::parse("abcdef012345").unwrap();
    let full = ContainerId::parse(&format!("fedcba987654{}", "a".repeat(52))).unwrap();
    let observed = [short.clone(), full.clone()]
        .into_iter()
        .collect::<BTreeSet<_>>();

    for id in [short, full] {
        let reports = report_with_added_a_line(&format!("# leaked={}", id.as_str()));
        assert!(
            validate_portable_reports(&reports, &portability_context(None, &observed)).is_err(),
            "the exact observed ID `{}` must be rejected",
            id.as_str()
        );
    }
}

static PUBLICATION_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn publication_test_directory(name: &str) -> PathBuf {
    let sequence = PUBLICATION_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the test clock is after the Unix epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "powerscope-week-one-gate-publication-{name}-{nanos}-{sequence}"
    ));
    fs::create_dir(&directory).expect("the isolated publication test directory is created");
    directory
}

fn publication_targets(root: &Path) -> ReportTargets {
    ReportTargets {
        a: root.join("a.txt"),
        b: root.join("b.txt"),
        c: root.join("c.txt"),
        decision: root.join("decision.txt"),
    }
}

fn publication_reports() -> ReportSet {
    ReportSet {
        a: b"A exact bytes\n".to_vec(),
        b: b"B exact bytes\n".to_vec(),
        c: b"C exact bytes\n".to_vec(),
        decision: b"decision exact bytes\n".to_vec(),
    }
}

fn assert_no_new_private_publication_temps(root: &Path) {
    let private = fs::read_dir(root)
        .expect("test directory remains readable")
        .map(|entry| entry.expect("test directory entry is readable").file_name())
        .filter(|name| name.to_string_lossy().starts_with(".powerscope-report-"))
        .collect::<Vec<_>>();
    assert!(private.is_empty(), "private temps remain: {private:?}");
}

#[test]
fn publication_success_rereads_every_final_byte_exactly() {
    let root = publication_test_directory("success");
    let targets = publication_targets(&root);
    let reports = publication_reports();

    let published = publish_report_set(&targets, &reports).expect("vacant targets publish");

    assert_eq!(
        published,
        vec![
            targets.a.clone(),
            targets.b.clone(),
            targets.c.clone(),
            targets.decision.clone(),
        ]
    );
    assert_eq!(fs::read(&targets.a).unwrap(), reports.a);
    assert_eq!(fs::read(&targets.b).unwrap(), reports.b);
    assert_eq!(fs::read(&targets.c).unwrap(), reports.c);
    assert_eq!(fs::read(&targets.decision).unwrap(), reports.decision);
    assert_no_new_private_publication_temps(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn publication_race_before_first_link_keeps_the_competing_creator() {
    let root = publication_test_directory("first-race");
    let targets = publication_targets(&root);
    let reports = publication_reports();
    let mut fired = false;

    let result = publish_report_set_with_hook(&targets, &reports, &mut |target| {
        if !fired && target == targets.a {
            fired = true;
            fs::write(target, b"competing A\n").unwrap();
        }
        Ok(())
    });

    assert!(result.is_err());
    assert_eq!(fs::read(&targets.a).unwrap(), b"competing A\n");
    assert!(!targets.b.exists());
    assert!(!targets.c.exists());
    assert!(!targets.decision.exists());
    assert_no_new_private_publication_temps(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn publication_race_between_c_and_decision_keeps_partial_fixture_evidence() {
    let root = publication_test_directory("decision-race");
    let targets = publication_targets(&root);
    let reports = publication_reports();
    let mut fired = false;

    let result = publish_report_set_with_hook(&targets, &reports, &mut |target| {
        if !fired && target == targets.decision {
            fired = true;
            fs::write(target, b"competing decision\n").unwrap();
        }
        Ok(())
    });

    assert!(result.is_err());
    assert_eq!(fs::read(&targets.a).unwrap(), reports.a);
    assert_eq!(fs::read(&targets.b).unwrap(), reports.b);
    assert_eq!(fs::read(&targets.c).unwrap(), reports.c);
    assert_eq!(
        fs::read(&targets.decision).unwrap(),
        b"competing decision\n"
    );
    assert_no_new_private_publication_temps(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn publication_rejects_an_occupied_directory_without_creating_private_temps() {
    let root = publication_test_directory("directory");
    let targets = publication_targets(&root);
    let reports = publication_reports();
    fs::create_dir(&targets.b).unwrap();

    assert!(publish_report_set(&targets, &reports).is_err());

    assert!(!targets.a.exists());
    assert!(targets.b.is_dir());
    assert!(!targets.c.exists());
    assert!(!targets.decision.exists());
    assert_no_new_private_publication_temps(&root);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn publication_rejects_a_symlink_leaf_without_following_it() {
    use std::os::unix::fs::symlink;

    let root = publication_test_directory("symlink");
    let targets = publication_targets(&root);
    let reports = publication_reports();
    symlink(root.join("elsewhere.txt"), &targets.c).unwrap();

    assert!(publish_report_set(&targets, &reports).is_err());

    assert!(fs::symlink_metadata(&targets.c)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_no_new_private_publication_temps(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn publication_hard_link_failure_keeps_prior_reports_and_cleans_remaining_temps() {
    let root = publication_test_directory("link-failure");
    let targets = publication_targets(&root);
    let reports = publication_reports();
    let mut fired = false;

    let result = publish_report_set_with_hook(&targets, &reports, &mut |target| {
        if !fired && target == targets.b {
            fired = true;
            fs::create_dir(target).unwrap();
        }
        Ok(())
    });

    assert!(result.is_err());
    assert_eq!(fs::read(&targets.a).unwrap(), reports.a);
    assert!(targets.b.is_dir());
    assert!(!targets.c.exists());
    assert!(!targets.decision.exists());
    assert_no_new_private_publication_temps(&root);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn publication_preserves_a_crash_leftover_private_temp_for_manual_review() {
    let root = publication_test_directory("stale-temp");
    let targets = publication_targets(&root);
    let reports = publication_reports();
    let stale = root.join(".powerscope-report-crash-leftover.tmp");
    fs::write(&stale, b"do not silently delete\n").unwrap();

    assert!(publish_report_set(&targets, &reports).is_err());

    assert_eq!(fs::read(&stale).unwrap(), b"do not silently delete\n");
    assert!(!targets.a.exists());
    assert!(!targets.b.exists());
    assert!(!targets.c.exists());
    assert!(!targets.decision.exists());
    fs::remove_dir_all(root).unwrap();
}

static DOCKER_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn docker_test_directory(name: &str) -> PathBuf {
    let sequence = DOCKER_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the test clock is after the Unix epoch")
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "powerscope-week-one-gate-docker-{name}-{nanos}-{sequence}"
    ));
    fs::create_dir(&directory).expect("isolated Docker test directory is created");
    directory
}

fn write_executable(path: &Path, source: &str) {
    fs::write(path, source).expect("test executable source is written");
    let mut permissions = fs::metadata(path)
        .expect("test executable metadata is available")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("test executable is made executable");
}

fn fake_docker(path: &Path) {
    let log = process_shell_quote(&format!("{}.log", path.display()));
    write_executable(
        path,
        &format!(
            "#!/bin/sh\nset -eu\nprintf '%s\\n' \"$@\" >> {log}\nprintf '%s\\n' -- >> {log}\nexit \"${{POWERSCOPE_FAKE_DOCKER_STATUS:-0}}\"\n"
        ),
    );
}

fn run_docker_control(
    path: &Path,
    control: DockerControl<'_>,
) -> Result<ProcessOutput, droop::week_one_gate::GateRunError> {
    let docker = ResolvedDocker::resolve(path)?;
    run_docker_control_with_capability(&docker, control)
}

fn clean_owned_containers(
    path: &Path,
    ownership_value: &str,
    recorded: &BTreeSet<ContainerId>,
) -> Result<CleanupProof, droop::week_one_gate::GateRunError> {
    let docker = ResolvedDocker::resolve(path)?;
    clean_owned_containers_with_capability(&docker, ownership_value, recorded)
}

fn fake_docker_invocations(path: &Path) -> Vec<Vec<String>> {
    let log = PathBuf::from(format!("{}.log", path.display()));
    if !log.exists() {
        return Vec::new();
    }
    let mut invocations = Vec::new();
    let mut current = Vec::new();
    for line in fs::read_to_string(log)
        .expect("fake Docker log is readable")
        .lines()
    {
        if line == "--" {
            invocations.push(current);
            current = Vec::new();
        } else {
            current.push(line.to_owned());
        }
    }
    assert!(
        current.is_empty(),
        "fake Docker log ends at an invocation boundary"
    );
    invocations
}

#[derive(Clone)]
struct FakeDockerResponse {
    status: i32,
    stdout: String,
    stderr: String,
}

fn docker_response(
    status: i32,
    stdout: impl Into<String>,
    stderr: impl Into<String>,
) -> FakeDockerResponse {
    FakeDockerResponse {
        status,
        stdout: stdout.into(),
        stderr: stderr.into(),
    }
}

fn fake_docker_with_responses(path: &Path, responses: &[FakeDockerResponse]) {
    let root = path.parent().expect("fake Docker has a parent directory");
    for (index, response) in responses.iter().enumerate() {
        let number = index + 1;
        fs::write(
            root.join(format!("response-{number}.status")),
            response.status.to_string(),
        )
        .expect("fake Docker response status is written");
        fs::write(
            root.join(format!("response-{number}.stdout")),
            &response.stdout,
        )
        .expect("fake Docker response stdout is written");
        fs::write(
            root.join(format!("response-{number}.stderr")),
            &response.stderr,
        )
        .expect("fake Docker response stderr is written");
    }
    let quoted_root = process_shell_quote(&root.display().to_string());
    let quoted_log = process_shell_quote(&format!("{}.log", path.display()));
    write_executable(
        path,
        &format!(
            "#!/bin/sh\nset -eu\nroot={quoted_root}\nlog={quoted_log}\nsequence=\"$root/sequence\"\nif [ -f \"$sequence\" ]; then number=$(cat \"$sequence\"); else number=0; fi\nnumber=$((number + 1))\nprintf '%s\\n' \"$number\" > \"$sequence\"\nprintf '%s\\n' \"$@\" >> \"$log\"\nprintf '%s\\n' -- >> \"$log\"\ncat \"$root/response-$number.stdout\"\ncat \"$root/response-$number.stderr\" >&2\nstatus=$(cat \"$root/response-$number.status\")\nexit \"$status\"\n"
        ),
    );
}

fn container_ids(tokens: &[&str]) -> BTreeSet<ContainerId> {
    tokens
        .iter()
        .map(|token| ContainerId::parse(token).expect("test container ID is valid"))
        .collect()
}

fn ownership_stdout(value: &str) -> String {
    format!("{value}\n")
}

fn absent_container_response() -> FakeDockerResponse {
    docker_response(1, "", "Error: No such object\n")
}

fn assert_cleanup_proof(proof: &CleanupProof, owned_container_count: usize) {
    assert_eq!(proof.owned_container_count, owned_container_count);
    assert_eq!(proof.cleanup_required, owned_container_count != 0);
    assert!(proof.all_recorded_ids_absent);
    assert!(proof.label_set_empty);
}

fn copied_day5_inventory_root(name: &str) -> PathBuf {
    let source_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = docker_test_directory(name);
    for relative in [
        "tests/fixture_c_openroad.rs",
        "tools/openroad",
        "src/week_one_gate.rs",
        "src/bin/week_one_gate.rs",
        "tools/day5/docker",
    ] {
        let destination = root.join(relative);
        fs::create_dir_all(destination.parent().expect("inventory path has a parent"))
            .expect("inventory parent exists");
        fs::copy(source_root.join(relative), &destination).expect("inventory source is copied");
        if relative == "tools/day5/docker" {
            let mut permissions = fs::metadata(&destination)
                .expect("shim copy metadata is available")
                .permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(&destination, permissions).expect("shim copy remains executable");
        }
    }
    root
}

fn successful_cleanup_responses(
    initial_label_output: impl Into<String>,
    owned_ids: &BTreeSet<ContainerId>,
) -> Vec<FakeDockerResponse> {
    let mut responses = vec![docker_response(0, initial_label_output, "")];
    for _ in owned_ids {
        responses.push(docker_response(
            0,
            ownership_stdout(DOCKER_OWNERSHIP_VALUE),
            "",
        ));
    }
    for id in owned_ids {
        responses.push(docker_response(
            0,
            ownership_stdout(DOCKER_OWNERSHIP_VALUE),
            "",
        ));
        responses.push(docker_response(0, "", ""));
        responses.push(docker_response(0, format!("{}\n", id.as_str()), ""));
        responses.push(docker_response(
            0,
            ownership_stdout(DOCKER_OWNERSHIP_VALUE),
            "",
        ));
        responses.push(docker_response(0, "", ""));
        responses.push(docker_response(0, "", ""));
    }
    responses.push(docker_response(0, "", ""));
    for _ in owned_ids {
        responses.push(docker_response(0, "", ""));
    }
    responses
}

const DOCKER_OWNERSHIP_VALUE: &str = "final-1.0123456789abcdef0123456789abcdef";
const DOCKER_OWNERSHIP_FILTER: &str =
    "org.powerscope.day5.run=final-1.0123456789abcdef0123456789abcdef";
const DOCKER_SHORT_ID: &str = "abcdef012345";
const DOCKER_FULL_ID: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

#[test]
fn docker_capability_resolves_an_executable_without_exposing_its_path() {
    let root = docker_test_directory("resolved-capability");
    let fake = root.join("fake-docker");
    fake_docker(&fake);

    let docker = ResolvedDocker::resolve(&fake)
        .expect("a regular executable becomes an opaque Docker control capability");
    let output = run_docker_control_with_capability(
        &docker,
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
    )
    .expect("the capability can only drive the reviewed Docker controls");
    assert!(output.success);
    assert!(ResolvedDocker::resolve(Path::new("relative-docker")).is_err());

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_control_accepts_the_resolved_capability_as_its_only_spawn_target() {
    let root = docker_test_directory("control-capability");
    let fake = root.join("fake-docker");
    fake_docker(&fake);
    let docker = ResolvedDocker::resolve(&fake).expect("fake Docker resolves once");

    let output = run_docker_control_with_capability(
        &docker,
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
    )
    .expect("the typed capability reaches the reviewed control boundary");
    assert!(output.success);
    assert_eq!(fake_docker_invocations(&fake).len(), 1);

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_absence_control_uses_a_successful_exact_id_filter() {
    let root = docker_test_directory("absence-id-filter");
    let fake = root.join("fake-docker");
    fake_docker_with_responses(&fake, &[docker_response(0, "", "")]);

    let docker = ResolvedDocker::resolve(&fake).expect("fake Docker resolves once");
    let output =
        run_docker_control_with_capability(&docker, DockerControl::InspectAbsent(DOCKER_SHORT_ID))
            .expect("fixed absence control runs");
    assert!(output.success);
    assert_eq!(output.stdout, b"");
    assert_eq!(output.stderr, b"");
    assert_eq!(
        fake_docker_invocations(&fake),
        vec![vec![
            "container".to_owned(),
            "ls".to_owned(),
            "--all".to_owned(),
            "--quiet".to_owned(),
            "--filter".to_owned(),
            format!("id={DOCKER_SHORT_ID}"),
        ]]
    );

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_control_rejects_output_above_the_process_capture_limit() {
    let root = docker_test_directory("control-output-limit");
    let fake = root.join("fake-docker");
    write_executable(
        &fake,
        "#!/bin/sh\nset -eu\ndd if=/dev/zero bs=1048576 count=9 2>/dev/null\n",
    );
    let docker = ResolvedDocker::resolve(&fake).expect("fake Docker resolves once");

    let error = run_docker_control_with_capability(
        &docker,
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
    )
    .expect_err("control output over 8 MiB must be bounded and rejected");
    assert!(error.to_string().contains("captured output exceeded"));

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_control_rejects_timeout_metadata_before_empty_label_or_absence_output_can_parse() {
    let root = docker_test_directory("control-timeout-exit-zero");
    let fake = root.join("fake-docker");
    let direct = process_shell_quote(&root.join("direct.pid").display().to_string());
    let grandchild = process_shell_quote(&root.join("grandchild.pid").display().to_string());
    write_executable(
        &fake,
        &format!(
            "#!/bin/sh\nset -eu\necho $$ > {direct}\ntrap 'exit 0' TERM\n/bin/sleep 60 & echo $! > {grandchild}\nwait\n"
        ),
    );
    let docker = ResolvedDocker::resolve(&fake).expect("fake Docker resolves once");

    let started = Instant::now();
    for (name, control) in [
        (
            "label listing",
            DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
        ),
        (
            "absence proof",
            DockerControl::InspectAbsent(DOCKER_SHORT_ID),
        ),
    ] {
        let error = run_docker_control_with_capability(&docker, control)
            .expect_err("a control timeout must not become empty successful output");
        assert!(
            error.to_string().contains("timed out"),
            "{name} reports its abnormal process metadata: {error}"
        );
    }
    assert!(
        started.elapsed() < DOCKER_CONTROL_TIMEOUT.saturating_mul(2) + Duration::from_secs(4),
        "both controls stay bounded without using the gate deadline"
    );
    assert_recorded_group_is_absent(&root);

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_control_times_out_and_reaps_its_process_group() {
    let root = docker_test_directory("control-timeout");
    let fake = root.join("fake-docker");
    let direct = process_shell_quote(&root.join("direct.pid").display().to_string());
    let grandchild = process_shell_quote(&root.join("grandchild.pid").display().to_string());
    write_executable(
        &fake,
        &format!("#!/bin/sh\necho $$ > {direct}\n/bin/sleep 12 & echo $! > {grandchild}\nwait\n"),
    );
    let docker = ResolvedDocker::resolve(&fake).expect("fake Docker resolves once");

    let started = Instant::now();
    let error = run_docker_control_with_capability(
        &docker,
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
    )
    .expect_err("a timed-out control is rejected after its process group is reaped");
    assert!(error.to_string().contains("timed out"));
    assert!(
        started.elapsed() < DOCKER_CONTROL_TIMEOUT + Duration::from_secs(2),
        "control execution remains bounded without using the gate deadline"
    );
    assert_recorded_group_is_absent(&root);

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_inventory_accepts_only_the_reviewed_spawn_sites_and_requires_the_shim() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = fs::read_to_string(root.join("tests/fixture_c_openroad.rs"))
        .expect("fixture-C harness source is readable");
    let digest_start = fixture
        .find("fn verify_container_digest")
        .expect("image-inspect source function exists");
    let hashes_start = fixture
        .find("fn verify_container_input_hashes")
        .expect("input-hash source function exists");
    let openroad_start = fixture
        .find("fn verify_openroad_commit")
        .expect("OpenROAD-version source function exists");
    let docker_call = "Command::new(\"docker\")";

    assert_eq!(fixture.matches(docker_call).count(), 2);
    assert_eq!(
        fixture[digest_start..hashes_start]
            .matches(docker_call)
            .count(),
        1
    );
    assert_eq!(
        fixture[hashes_start..openroad_start]
            .matches(docker_call)
            .count(),
        1
    );
    assert!(!fixture.contains("docker-compose"));
    assert!(!fixture.contains("docker compose"));
    assert!(!fixture.contains("Command::new(\"/docker"));
    assert!(!fixture.contains("Command::new(\"/usr/bin/docker"));

    let openroad = fs::read_to_string(root.join("tools/openroad"))
        .expect("OpenROAD wrapper source is readable");
    assert_eq!(openroad.matches("exec docker run").count(), 1);
    assert!(!openroad.contains("docker-compose"));
    assert!(!openroad.contains("docker compose"));
    assert!(!openroad.contains("exec /"));

    verify_day5_shim_inventory(root).expect("only the reviewed day-5 Docker inventory passes");
}

#[test]
fn source_guard_rejects_a_second_production_cargo_launch_and_pins_the_ignored_probe() {
    let second_launch_root = copied_day5_inventory_root("inventory-second-production-cargo");
    verify_day5_shim_inventory(&second_launch_root).expect("the copied inventory begins valid");
    let binary = second_launch_root.join("src/bin/week_one_gate.rs");
    let mut source = fs::read_to_string(&binary).expect("runner binary source is readable");
    source.push_str(
        "\nfn forbidden_second_production_cargo_launch() {\n    let _ = Command::new(\"cargo\").arg(\"test\");\n}\n",
    );
    fs::write(&binary, source).expect("the second production Cargo launch is injected");
    assert!(
        verify_day5_shim_inventory(&second_launch_root).is_err(),
        "a second production Cargo child must fail the behavioral source guard"
    );
    fs::remove_dir_all(second_launch_root).expect("inventory root is removed");

    for (name, before, after) in [
        (
            "probe-name",
            "fn real_machine_name_preserving_cargo_version_probe",
            "fn renamed_real_machine_cargo_probe",
        ),
        (
            "probe-ignore",
            "#[ignore = \"Step 10 runs this read-only real-machine probe before final-3\"]",
            "#[ignore = \"changed live-machine probe contract\"]",
        ),
        (
            "probe-argument",
            ".arg(\"--version\")",
            ".arg(\"--verbose\")",
        ),
        (
            "probe-output",
            ".starts_with(\"cargo \")",
            ".starts_with(\"rustup \")",
        ),
    ] {
        let root = copied_day5_inventory_root(&format!("inventory-{name}"));
        verify_day5_shim_inventory(&root).expect("the copied inventory begins valid");
        let binary = root.join("src/bin/week_one_gate.rs");
        let source = fs::read_to_string(&binary).expect("runner binary source is readable");
        assert!(source.contains(before), "the pinned probe token exists");
        fs::write(&binary, source.replacen(before, after, 1))
            .expect("the named ignored probe is mutated");
        assert!(
            verify_day5_shim_inventory(&root).is_err(),
            "{name} mutation must fail the behavioral source guard"
        );
        fs::remove_dir_all(root).expect("inventory root is removed");
    }
}

#[test]
fn source_guard_rejects_a_second_fixture_c_request_execution() {
    let second_execution_root =
        copied_day5_inventory_root("inventory-second-fixture-request-execution");
    verify_day5_shim_inventory(&second_execution_root).expect("the copied inventory begins valid");
    let binary = second_execution_root.join("src/bin/week_one_gate.rs");
    let source = fs::read_to_string(&binary).expect("runner binary source is readable");
    let execution = "fixture_c_launch_outcome(request.execute_system(interrupted, before_spawn))";
    assert!(source.contains(execution), "the reviewed execution exists");
    fs::write(
        &binary,
        source.replacen(
            execution,
            &format!(
                "{{ let _ = request.execute_system(interrupted, before_spawn); {execution} }}"
            ),
            1,
        ),
    )
    .expect("a second request execution is injected");
    assert!(
        verify_day5_shim_inventory(&second_execution_root).is_err(),
        "a second FixtureCLaunchRequest execution must fail the source guard"
    );
    fs::remove_dir_all(second_execution_root).expect("inventory root is removed");
}

#[test]
fn source_guard_rejects_a_wrapper_around_fixture_c_request_execution() {
    let wrapper_root = copied_day5_inventory_root("inventory-fixture-request-wrapper");
    verify_day5_shim_inventory(&wrapper_root).expect("the copied inventory begins valid");
    let binary = wrapper_root.join("src/bin/week_one_gate.rs");
    let mut source = fs::read_to_string(&binary).expect("runner binary source is readable");
    source.push_str(
        "\nfn forbidden_fixture_request_wrapper(\n    request: FixtureCLaunchRequest,\n    interrupted: &AtomicBool,\n    before_spawn: &mut dyn FnMut(),\n) {\n    let _ = request.execute_system(interrupted, before_spawn);\n}\n",
    );
    fs::write(&binary, source).expect("an execute_system wrapper is injected");
    assert!(
        verify_day5_shim_inventory(&wrapper_root).is_err(),
        "a wrapper around FixtureCLaunchRequest::execute_system must fail the source guard"
    );
    fs::remove_dir_all(wrapper_root).expect("inventory root is removed");
}

#[test]
fn source_guard_rejects_a_second_fixture_c_request_creation() {
    let second_request_root = copied_day5_inventory_root("inventory-second-request-creation");
    verify_day5_shim_inventory(&second_request_root).expect("the copied inventory begins valid");
    let binary = second_request_root.join("src/bin/week_one_gate.rs");
    let mut source = fs::read_to_string(&binary).expect("runner binary source is readable");
    source.push_str(
        "\nfn forbidden_second_request_creation() {\n    let _ = FixtureCLaunchRequest::new();\n}\n",
    );
    fs::write(&binary, source).expect("a second fixed request creation is injected");
    assert!(
        verify_day5_shim_inventory(&second_request_root).is_err(),
        "a second FixtureCLaunchRequest creation must fail the source guard"
    );
    fs::remove_dir_all(second_request_root).expect("inventory root is removed");
}

#[test]
fn source_guard_rejects_added_args_on_the_ignored_cargo_probe() {
    let probe_args_root = copied_day5_inventory_root("inventory-probe-extra-args");
    verify_day5_shim_inventory(&probe_args_root).expect("the copied inventory begins valid");
    let binary = probe_args_root.join("src/bin/week_one_gate.rs");
    let source = fs::read_to_string(&binary).expect("runner binary source is readable");
    let replacement = source.replacen(
        ".arg(\"--version\")",
        ".arg(\"--version\")\n            .args([\"--verbose\"])",
        1,
    );
    assert_ne!(source, replacement, "the pinned probe argument exists");
    fs::write(&binary, replacement).expect("extra probe args are injected");
    assert!(
        verify_day5_shim_inventory(&probe_args_root).is_err(),
        "an added probe .args(...) call must fail the source guard"
    );
    fs::remove_dir_all(probe_args_root).expect("inventory root is removed");
}

#[test]
fn docker_inventory_rejects_weakened_shared_daemon_environment_policy() {
    for (name, before, after) in [
        (
            "control-policy",
            "ProcessEnvironmentPolicy::SanitizedDockerDaemon(&docker.daemon_environment)",
            "ProcessEnvironmentPolicy::Inherit",
        ),
        (
            "fixture-c-policy",
            "ProcessEnvironmentPolicy::SanitizedDockerDaemon(daemon_environment)",
            "ProcessEnvironmentPolicy::Inherit",
        ),
        ("compose-prefix", "name.starts_with(\"COMPOSE_\")", "false"),
    ] {
        let root = copied_day5_inventory_root(&format!("inventory-daemon-environment-{name}"));
        verify_day5_shim_inventory(&root).expect("copied reviewed inventory is valid");
        let runner = root.join("src/week_one_gate.rs");
        let source = fs::read_to_string(&runner).expect("runner source is readable");
        let replacement = source.replacen(before, after, 1);
        assert_ne!(source, replacement, "{name} mutation target is present");
        fs::write(&runner, replacement).expect("environment-policy weakening is injected");
        assert!(
            verify_day5_shim_inventory(&root).is_err(),
            "{name} weakening must be rejected before fixture C can launch"
        );
        fs::remove_dir_all(root).expect("inventory root is removed");
    }
}

#[test]
fn docker_inventory_controls_render_fixed_argv_without_a_shell() {
    let root = docker_test_directory("control-argv");
    let fake = root.join("fake-docker");
    fake_docker(&fake);

    let controls = [
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
        DockerControl::InspectOwnership(DOCKER_SHORT_ID),
        DockerControl::Stop(DOCKER_FULL_ID),
        DockerControl::Kill(DOCKER_SHORT_ID),
        DockerControl::Remove(DOCKER_FULL_ID),
        DockerControl::InspectAbsent(DOCKER_SHORT_ID),
    ];
    for control in controls {
        let output = run_docker_control(&fake, control)
            .expect("a fake Docker control command is started directly");
        assert!(output.success);
        assert!(!output.timed_out);
        assert!(!output.interrupted);
        assert!(!output.required_sigkill);
    }

    assert_eq!(
        fake_docker_invocations(&fake),
        vec![
            vec![
                "container",
                "ls",
                "--all",
                "--quiet",
                "--filter",
                "label=org.powerscope.day5.run=final-1.0123456789abcdef0123456789abcdef",
            ],
            vec![
                "container",
                "inspect",
                "--format",
                "{{index .Config.Labels \"org.powerscope.day5.run\"}}",
                DOCKER_SHORT_ID,
            ],
            vec!["container", "stop", "--time", "5", DOCKER_FULL_ID],
            vec!["container", "kill", DOCKER_SHORT_ID],
            vec!["container", "rm", "--force", DOCKER_FULL_ID],
            vec![
                "container",
                "ls",
                "--all",
                "--quiet",
                "--filter",
                "id=abcdef012345",
            ],
        ]
        .into_iter()
        .map(|arguments| {
            arguments
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<String>>()
        })
        .collect::<Vec<Vec<String>>>()
    );

    let before_invalid = fake_docker_invocations(&fake);
    assert!(run_docker_control(
        &fake,
        DockerControl::ListByLabel("org.powerscope.day5.run=bad label")
    )
    .is_err());
    assert!(run_docker_control(&fake, DockerControl::InspectOwnership("uppercaseID12")).is_err());
    assert!(run_docker_control(
        Path::new("relative-docker"),
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER)
    )
    .is_err());
    assert_eq!(fake_docker_invocations(&fake), before_invalid);

    fs::remove_dir_all(root).expect("Docker test directory is removed");
}

#[test]
fn docker_inventory_rejects_shell_built_or_extra_docker_spawn_paths() {
    let shell_root = copied_day5_inventory_root("inventory-shell-spawn");
    verify_day5_shim_inventory(&shell_root).expect("copied reviewed inventory is valid");
    let binary = shell_root.join("src/bin/week_one_gate.rs");
    let mut binary_source =
        fs::read_to_string(&binary).expect("inventory binary source is readable");
    let insertion = binary_source
        .find("\n#[cfg(test)]")
        .unwrap_or(binary_source.len());
    binary_source.insert_str(
        insertion,
        "\nfn forbidden_shell_docker() {\n    let mut shell = Command::new(\"/bin/sh\");\n    shell.arg(\"-c\");\n    shell.arg(\"docker run unexpected\");\n}\n",
    );
    fs::write(&binary, binary_source).expect("shell-built Docker spawn is injected");
    assert!(verify_day5_shim_inventory(&shell_root).is_err());
    fs::remove_dir_all(shell_root).expect("inventory root is removed");

    let direct_root = copied_day5_inventory_root("inventory-extra-docker-spawn");
    verify_day5_shim_inventory(&direct_root).expect("copied reviewed inventory is valid");
    let runner = direct_root.join("src/week_one_gate.rs");
    let mut runner_source =
        fs::read_to_string(&runner).expect("inventory runner source is readable");
    let insertion = runner_source
        .find("\nfn checked_source_text")
        .expect("inventory helper boundary exists");
    runner_source.insert_str(
        insertion,
        "\nfn forbidden_direct_docker() {\n    let _ = Command::new(\"/usr/local/bin/docker\");\n}\n",
    );
    fs::write(&runner, runner_source).expect("extra Docker spawn is injected");
    assert!(verify_day5_shim_inventory(&direct_root).is_err());
    fs::remove_dir_all(direct_root).expect("inventory root is removed");

    let post_cutoff_root = copied_day5_inventory_root("inventory-post-cutoff-docker-spawn");
    verify_day5_shim_inventory(&post_cutoff_root).expect("copied reviewed inventory is valid");
    let runner = post_cutoff_root.join("src/week_one_gate.rs");
    let mut runner_source =
        fs::read_to_string(&runner).expect("inventory runner source is readable");
    runner_source.push_str(
        "\nfn forbidden_docker_after_old_inventory_cutoff() {\n    let _ = Command::new(\"docker\");\n}\n",
    );
    fs::write(&runner, runner_source).expect("post-cutoff Docker spawn is injected");
    assert!(verify_day5_shim_inventory(&post_cutoff_root).is_err());
    fs::remove_dir_all(post_cutoff_root).expect("inventory root is removed");

    let binary_root = copied_day5_inventory_root("inventory-binary-tail-docker-spawn");
    verify_day5_shim_inventory(&binary_root).expect("copied reviewed inventory is valid");
    let binary = binary_root.join("src/bin/week_one_gate.rs");
    let mut binary_source =
        fs::read_to_string(&binary).expect("inventory binary source is readable");
    binary_source.push_str(
        "\nfn forbidden_docker_after_test_module() {\n    let _ = Command::new(\"docker\");\n}\n",
    );
    fs::write(&binary, binary_source).expect("binary-tail Docker spawn is injected");
    assert!(verify_day5_shim_inventory(&binary_root).is_err());
    fs::remove_dir_all(binary_root).expect("inventory root is removed");

    let shim_root = copied_day5_inventory_root("inventory-shim-compose");
    let shim = shim_root.join("tools/day5/docker");
    let mut shim_source = fs::read_to_string(&shim).expect("inventory shim source is readable");
    shim_source.push_str("\nexec docker compose up\n");
    fs::write(&shim, shim_source).expect("unreviewed shim spawn is injected");
    assert!(verify_day5_shim_inventory(&shim_root).is_err());
    fs::remove_dir_all(shim_root).expect("inventory root is removed");
}

#[test]
fn docker_inventory_rejects_qualified_alias_variable_wrapper_and_generic_runner_bypasses() {
    let mutations = [
        (
            "qualified",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_qualified_docker() {\n    let _ = std::process::Command::new(\"docker\");\n}\n",
        ),
        (
            "alias",
            "src/bin/week_one_gate.rs",
            "\nuse std::process::Command as DockerCommand;\nfn forbidden_aliased_docker() {\n    let _ = DockerCommand::new(\"docker\");\n}\n",
        ),
        (
            "variable",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_real_docker_variable() {\n    let launch = std::env::var_os(\"POWERSCOPE_REAL_DOCKER\").unwrap();\n    let _ = Command::new(launch);\n}\n",
        ),
        (
            "wrapper",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_docker_wrapper(path: &Path) {\n    let _ = Command::new(path);\n}\nfn forbidden_wrapper_call() {\n    forbidden_docker_wrapper(Path::new(\"/usr/local/bin/docker\"));\n}\n",
        ),
        (
            "generic-runner",
            "src/week_one_gate.rs",
            "\nfn forbidden_generic_docker_runner(docker: &ResolvedDocker) {\n    let arguments = Vec::<OsString>::new();\n    let interrupted = AtomicBool::new(false);\n    let _ = run_process_group(docker.as_path(), &arguments, Path::new(\"/\"), &[], Duration::from_secs(1), &interrupted);\n}\n",
        ),
        (
            "generic-runner-alias",
            "src/week_one_gate.rs",
            "\nfn forbidden_generic_docker_runner_alias(docker: &ResolvedDocker) {\n    let generic_runner = run_process_group;\n    let arguments = Vec::<OsString>::new();\n    let interrupted = AtomicBool::new(false);\n    let _ = generic_runner(docker.as_path(), &arguments, Path::new(\"/\"), &[], Duration::from_secs(1), &interrupted);\n}\n",
        ),
        (
            "direct-real-docker-environment",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_direct_real_docker_environment() {\n    let _ = std::env::var_os(\"POWERSCOPE_REAL_DOCKER\");\n}\n",
        ),
        (
            "direct-real-docker-constant",
            "src/week_one_gate.rs",
            "\nfn forbidden_direct_real_docker_constant() {\n    let _ = std::env::var_os(DAY5_REAL_DOCKER_ENV);\n}\n",
        ),
        (
            "binary-generic-runner",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_binary_generic_docker_runner() {\n    let arguments = Vec::<OsString>::new();\n    let interrupted = AtomicBool::new(false);\n    let _ = run_process_group(Path::new(\"/usr/local/bin/docker\"), &arguments, Path::new(\"/\"), &[], Duration::from_secs(1), &interrupted);\n}\n",
        ),
    ];

    for (name, relative, mutation) in mutations {
        let root = copied_day5_inventory_root(&format!("inventory-bypass-{name}"));
        let path = root.join(relative);
        let mut source = fs::read_to_string(&path).expect("inventory source is readable");
        source.push_str(mutation);
        fs::write(&path, source).expect("Docker bypass source is injected");
        assert!(
            verify_day5_shim_inventory(&root).is_err(),
            "{name} bypass must be rejected from all production source"
        );
        fs::remove_dir_all(root).expect("inventory root is removed");
    }
}

#[test]
fn docker_inventory_rejects_a_qualified_replacement_of_an_approved_probe() {
    let root = copied_day5_inventory_root("inventory-qualified-approved-probe");
    let binary = root.join("src/bin/week_one_gate.rs");
    let source = fs::read_to_string(&binary).expect("inventory binary source is readable");
    let replacement = source.replacen("Command::new(&git)", "std::process::Command::new(&git)", 1);
    assert_ne!(
        source, replacement,
        "the approved Git probe exists to mutate"
    );
    fs::write(&binary, replacement).expect("qualified approved probe is injected");

    assert!(
        verify_day5_shim_inventory(&root).is_err(),
        "qualified process construction is outside the reviewed source inventory"
    );
    fs::remove_dir_all(root).expect("inventory root is removed");
}

#[test]
fn docker_inventory_rejects_raw_path_escape_and_generic_probe_reuse() {
    let mutations = [
        (
            "pre-wrap-docker-probe",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_pre_wrap_docker_probe(initial: &InitialPreflight) {\n    let docker_path = resolve_executable_from_path(\"docker\", &initial.original_path).unwrap();\n    let context = PreflightContext { root: initial.root.clone(), path: initial.original_path.clone() };\n    let _ = checked_probe(&context, &docker_path, \"unreviewed Docker probe\", &[]);\n    let _ = ResolvedDocker::resolve(&docker_path);\n}\n",
        ),
        (
            "extra-generic-probe",
            "src/bin/week_one_gate.rs",
            "\nfn forbidden_extra_generic_probe(context: &PreflightContext, executable: &Path) {\n    let _ = checked_probe(context, executable, \"unreviewed probe\", &[]);\n}\n",
        ),
        (
            "path-serialization",
            "src/week_one_gate.rs",
            "\nimpl ResolvedDocker {\n    fn forbidden_path_serialization(&self, environment: &mut Vec<(OsString, OsString)>) {\n        environment.push((OsString::from(\"unreviewed\"), self.executable.as_os_str().to_os_string()));\n    }\n}\n",
        ),
        (
            "spaced-private-field",
            "src/week_one_gate.rs",
            "\nfn forbidden_spaced_docker_field(docker: &ResolvedDocker) {\n    let _ = docker . executable;\n}\n",
        ),
        (
            "second-fixed-fixture-c-launch",
            "src/week_one_gate.rs",
            "\nimpl FixtureCLaunchRequest {\n    fn forbidden_second_fixed_launch(&self) {\n        let arguments = Vec::<OsString>::new();\n        let interrupted = AtomicBool::new(false);\n        let _ = run_process_group(Path::new(\"/usr/bin/false\"), &arguments, Path::new(\"/\"), &[], Duration::from_secs(1), &interrupted);\n    }\n}\n",
        ),
        (
            "second-reviewed-fixed-fixture-c-process",
            "src/week_one_gate.rs",
            "\nfn forbidden_second_fixture_c_process() {\n    let arguments = Vec::<OsString>::new();\n    let interrupted = AtomicBool::new(false);\n    let _ = run_fixture_c_process(Path::new(\"/usr/bin/false\"), &arguments, Path::new(\"/\"), &[], Duration::from_secs(1), &interrupted);\n}\n",
        ),
    ];

    for (name, relative, mutation) in mutations {
        let root = copied_day5_inventory_root(&format!("inventory-path-escape-{name}"));
        let path = root.join(relative);
        let mut source = fs::read_to_string(&path).expect("inventory source is readable");
        source.push_str(mutation);
        fs::write(&path, source).expect("path escape source is injected");
        assert!(
            verify_day5_shim_inventory(&root).is_err(),
            "{name} must be rejected before it can expose a Docker path"
        );
        fs::remove_dir_all(root).expect("inventory root is removed");
    }
}

#[test]
fn docker_inventory_excludes_only_a_structural_test_module() {
    let root = copied_day5_inventory_root("inventory-test-module-docker-fixture");
    let binary = root.join("src/bin/week_one_gate.rs");
    let mut binary_source =
        fs::read_to_string(&binary).expect("inventory binary source is readable");
    let module_end = binary_source
        .rfind("\n}")
        .expect("binary test module has its final closing delimiter");
    binary_source.insert_str(
        module_end,
        "\n    fn test_only_docker_fixture() {\n        let _ = Command::new(\"docker\");\n    }\n",
    );
    fs::write(&binary, binary_source).expect("test-only Docker fixture is injected");
    verify_day5_shim_inventory(&root)
        .expect("a Docker string in the structural test module is not production inventory");
    fs::remove_dir_all(root).expect("inventory root is removed");
}

struct DockerShimTest {
    root: PathBuf,
    home: PathBuf,
    fake: PathBuf,
    receipts: PathBuf,
}

fn fake_docker_with_receipt_checks(path: &Path, receipts: &Path) {
    let log = process_shell_quote(&format!("{}.log", path.display()));
    let receipts = process_shell_quote(&receipts.display().to_string());
    write_executable(
        path,
        &format!(
            "#!/bin/sh\nset -eu\nreceipts={receipts}\ncase \"${{1-}}\" in\n  image) stem=1-image-inspect ;;\n  run)\n    case \"${{5-}}\" in\n      */slot-2-input-hash-run/container-id) stem=2-input-hash-run; id=1111111111111111111111111111111111111111111111111111111111111111 ;;\n      */slot-3-openroad-version-run/container-id) stem=3-openroad-version-run; id=2222222222222222222222222222222222222222222222222222222222222222 ;;\n      */slot-4-openroad-export-run/container-id) stem=4-openroad-export-run; id=3333333333333333333333333333333333333333333333333333333333333333 ;;\n      *) exit 73 ;;\n    esac\n    if [ \"${{POWERSCOPE_FAKE_DOCKER_RACE:-}}\" = swap-cidfile-namespace ]; then\n      cidfile_directory=${{5%/*}}\n      case \"$cidfile_directory\" in \"$receipts\"/slot-*) ;; *) exit 72 ;; esac\n      mv \"$cidfile_directory\" \"$cidfile_directory.replaced\"\n      mkdir \"$cidfile_directory\"\n      exit 0\n    fi\n    ;;\n  *) exit 74 ;;\nesac\n[ -f \"$receipts/attempt-$stem.receipt\" ] || exit 75\n[ ! -e \"$receipts/completion-$stem.receipt\" ] || exit 76\nprintf '%s\\n' \"$@\" >> {log}\nprintf '%s\\n' -- >> {log}\nif [ \"${{1-}}\" = run ]; then printf '%s' \"$id\" > \"$5\"; fi\nexit \"${{POWERSCOPE_FAKE_DOCKER_STATUS:-0}}\"\n"
        ),
    );
}

fn docker_shim_test(name: &str) -> DockerShimTest {
    let root = docker_test_directory(name);
    let home = root.join("home");
    fs::create_dir_all(home.join("dev")).expect("fake HOME/dev mount source is created");
    let receipts = root.join("receipts");
    fs::create_dir(&receipts).expect("private receipt directory is created");
    let mut permissions = fs::metadata(&receipts)
        .expect("receipt directory metadata is available")
        .permissions();
    permissions.set_mode(0o700);
    fs::set_permissions(&receipts, permissions).expect("receipt directory is private");
    let fake = root.join("real-docker");
    fake_docker_with_receipt_checks(&fake, &receipts);
    DockerShimTest {
        root,
        home,
        fake,
        receipts,
    }
}

fn docker_shim_command<'a>(setup: &'a DockerShimTest, arguments: &[&str]) -> Command {
    let shim = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/day5/docker");
    let mut command = Command::new(shim);
    command
        .args(arguments)
        .current_dir(&setup.root)
        .env("HOME", &setup.home)
        .env("PWD", &setup.root)
        .env("PATH", "/usr/bin:/bin")
        .env("POWERSCOPE_REAL_DOCKER", &setup.fake)
        .env("POWERSCOPE_DAY5_DOCKER_LABEL", DOCKER_OWNERSHIP_VALUE)
        .env("POWERSCOPE_DAY5_DOCKER_RECEIPTS", &setup.receipts);
    command
}

fn docker_input_hash_command() -> &'static str {
    "set -eu; sha256sum /OpenROAD-flow-scripts/flow/platforms/sky130hd/lef/sky130_fd_sc_hd.tlef /OpenROAD-flow-scripts/flow/platforms/sky130hd/lef/sky130_fd_sc_hd_merged.lef /OpenROAD-flow-scripts/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib /OpenROAD-flow-scripts/flow/platforms/sky130hd/setRC.tcl"
}

fn accepted_input_hash_args() -> Vec<&'static str> {
    vec![
        "run",
        "--rm",
        "--platform",
        "linux/amd64",
        "--entrypoint",
        "/bin/sh",
        "openroad/orfs:latest",
        "-c",
        docker_input_hash_command(),
    ]
}

fn accepted_openroad_args<'a>(setup: &'a DockerShimTest, trailing: &'a [&'a str]) -> Vec<&'a str> {
    let mount = format!("{}/dev:{}/dev", setup.home.display(), setup.home.display());
    let home = format!("HOME={}", setup.home.display());
    let cwd = setup.root.display().to_string();
    let mut arguments = vec![
        "run",
        "--rm",
        "-i",
        "--platform",
        "linux/amd64",
        "-v",
        Box::leak(mount.into_boxed_str()) as &str,
        "-e",
        Box::leak(home.into_boxed_str()) as &str,
        "-w",
        Box::leak(cwd.into_boxed_str()) as &str,
        "openroad/orfs:latest",
        "/OpenROAD-flow-scripts/tools/install/OpenROAD/bin/openroad",
    ];
    arguments.extend_from_slice(trailing);
    arguments
}

fn assert_receipt(path: &Path, expected: &str) {
    assert_eq!(
        fs::read_to_string(path).expect("receipt is readable"),
        expected,
        "receipt bytes are stable"
    );
}

const DOCKER_RECEIPT_SLOTS: [(&str, &str, &str, Option<&str>); 4] = [
    ("image-inspect", "image-inspect-v1", "-", None),
    (
        "input-hash-run",
        "input-hash-run-v1",
        "slot-2-input-hash-run/container-id",
        Some("1111111111111111111111111111111111111111111111111111111111111111"),
    ),
    (
        "openroad-version-run",
        "openroad-version-run-v1",
        "slot-3-openroad-version-run/container-id",
        Some("2222222222222222222222222222222222222222222222222222222222222222"),
    ),
    (
        "openroad-export-run",
        "openroad-export-run-v1",
        "slot-4-openroad-export-run/container-id",
        Some("3333333333333333333333333333333333333333333333333333333333333333"),
    ),
];

fn docker_receipt_directory(name: &str) -> PathBuf {
    let root = docker_test_directory(name);
    let receipts = root.join("receipts");
    fs::create_dir(&receipts).expect("receipt test directory is created");
    receipts
}

fn docker_receipt_slot(kind: &str) -> (usize, &str, Option<&str>) {
    DOCKER_RECEIPT_SLOTS
        .iter()
        .enumerate()
        .find_map(|(index, (candidate, signature, cidfile_name, id))| {
            (*candidate == kind)
                .then_some((index + 1, *signature, *id))
                .map(|(slot, signature, id)| (slot, signature, id.map(|_| *cidfile_name)))
        })
        .expect("reviewed receipt kind exists")
}

fn write_docker_receipt(receipts: &Path, receipt_type: &str, kind: &str, create_cidfile: bool) {
    let (slot, signature, cidfile_name) = docker_receipt_slot(kind);
    let cidfile = cidfile_name.unwrap_or("-");
    let status = match receipt_type {
        "attempt" => "FORWARDED",
        "completion" => "SUCCESS",
        other => panic!("unknown test receipt type {other}"),
    };
    fs::write(
        receipts.join(format!("{receipt_type}-{slot}-{kind}.receipt")),
        format!(
            "powerscope-day5-docker-receipt-v1\ntype={receipt_type}\nkind={kind}\nslot={slot}\nsignature={signature}\ncidfile={cidfile}\nstatus={status}\n"
        ),
    )
    .expect("strict test receipt is written");
    if create_cidfile {
        let (_, _, _, id) = DOCKER_RECEIPT_SLOTS[slot - 1];
        fs::create_dir_all(
            receipts
                .join(cidfile)
                .parent()
                .expect("reviewed cidfile has a namespace"),
        )
        .expect("test cidfile namespace is created");
        fs::write(
            receipts.join(cidfile),
            format!("{}\n", id.expect("run receipt has a full test ID")),
        )
        .expect("test cidfile is written");
    }
}

fn write_completed_receipt_prefix(receipts: &Path, calls: usize) {
    for (kind, _, _, id) in DOCKER_RECEIPT_SLOTS.iter().take(calls) {
        write_docker_receipt(receipts, "attempt", kind, id.is_some());
        write_docker_receipt(receipts, "completion", kind, false);
    }
}

fn write_receipt_event_prefix(receipts: &Path, events: usize) {
    for event in 0..events {
        let (kind, _, _, id) = DOCKER_RECEIPT_SLOTS[event / 2];
        let completed = event % 2 == 1;
        write_docker_receipt(
            receipts,
            if completed { "completion" } else { "attempt" },
            kind,
            completed && id.is_some(),
        );
    }
}

#[test]
fn docker_shim_accepts_no_newline_cidfiles_in_the_full_four_call_sequence() {
    let setup = docker_shim_test("accepted");
    let image = [
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        "openroad/orfs:latest",
    ];
    assert!(docker_shim_command(&setup, &image)
        .output()
        .expect("shim is launched")
        .status
        .success());
    let input = accepted_input_hash_args();
    assert!(docker_shim_command(&setup, &input)
        .output()
        .expect("shim is launched")
        .status
        .success());
    let version = accepted_openroad_args(&setup, &["-no_init", "-exit"]);
    assert!(docker_shim_command(&setup, &version)
        .output()
        .expect("shim is launched")
        .status
        .success());
    let export = accepted_openroad_args(&setup, &["-no_init", "-exit", "driver.tcl"]);
    assert!(docker_shim_command(&setup, &export)
        .output()
        .expect("shim is launched")
        .status
        .success());

    let canonical_receipts = fs::canonicalize(&setup.receipts)
        .expect("private receipt directory has one canonical path");
    let input_cidfile = canonical_receipts
        .join("slot-2-input-hash-run/container-id")
        .display()
        .to_string();
    let version_cidfile = canonical_receipts
        .join("slot-3-openroad-version-run/container-id")
        .display()
        .to_string();
    let export_cidfile = canonical_receipts
        .join("slot-4-openroad-export-run/container-id")
        .display()
        .to_string();
    let openroad_mount = format!("{}/dev:{}/dev", setup.home.display(), setup.home.display());
    let openroad_home = format!("HOME={}", setup.home.display());
    let openroad_cwd = setup.root.display().to_string();

    assert_eq!(
        fake_docker_invocations(&setup.fake),
        vec![
            image
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<Vec<String>>(),
            vec![
                "run",
                "--label",
                "org.powerscope.day5.run=final-1.0123456789abcdef0123456789abcdef",
                "--cidfile",
                input_cidfile.as_str(),
                "--rm",
                "--platform",
                "linux/amd64",
                "--entrypoint",
                "/bin/sh",
                "openroad/orfs:latest",
                "-c",
                docker_input_hash_command(),
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            vec![
                "run",
                "--label",
                "org.powerscope.day5.run=final-1.0123456789abcdef0123456789abcdef",
                "--cidfile",
                version_cidfile.as_str(),
                "--rm",
                "-i",
                "--platform",
                "linux/amd64",
                "-v",
                openroad_mount.as_str(),
                "-e",
                openroad_home.as_str(),
                "-w",
                openroad_cwd.as_str(),
                "openroad/orfs:latest",
                "/OpenROAD-flow-scripts/tools/install/OpenROAD/bin/openroad",
                "-no_init",
                "-exit",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            vec![
                "run",
                "--label",
                "org.powerscope.day5.run=final-1.0123456789abcdef0123456789abcdef",
                "--cidfile",
                export_cidfile.as_str(),
                "--rm",
                "-i",
                "--platform",
                "linux/amd64",
                "-v",
                openroad_mount.as_str(),
                "-e",
                openroad_home.as_str(),
                "-w",
                openroad_cwd.as_str(),
                "openroad/orfs:latest",
                "/OpenROAD-flow-scripts/tools/install/OpenROAD/bin/openroad",
                "-no_init",
                "-exit",
                "driver.tcl",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        ]
    );
    assert_receipt(
        &setup.receipts.join("attempt-1-image-inspect.receipt"),
        "powerscope-day5-docker-receipt-v1\ntype=attempt\nkind=image-inspect\nslot=1\nsignature=image-inspect-v1\ncidfile=-\nstatus=FORWARDED\n",
    );
    assert_receipt(
        &setup.receipts.join("completion-4-openroad-export-run.receipt"),
        "powerscope-day5-docker-receipt-v1\ntype=completion\nkind=openroad-export-run\nslot=4\nsignature=openroad-export-run-v1\ncidfile=slot-4-openroad-export-run/container-id\nstatus=SUCCESS\n",
    );
    let cidfiles = [
        (
            canonical_receipts.join("slot-2-input-hash-run/container-id"),
            "1111111111111111111111111111111111111111111111111111111111111111",
        ),
        (
            canonical_receipts.join("slot-3-openroad-version-run/container-id"),
            "2222222222222222222222222222222222222222222222222222222222222222",
        ),
        (
            canonical_receipts.join("slot-4-openroad-export-run/container-id"),
            "3333333333333333333333333333333333333333333333333333333333333333",
        ),
    ];
    let before_collection = cidfiles
        .iter()
        .map(|(path, expected)| {
            let bytes = fs::read(path).expect("the fake Docker cidfile is readable");
            assert_eq!(
                bytes,
                expected.as_bytes(),
                "the fake Docker form ends at EOF"
            );
            assert_eq!(bytes.len(), 64, "the fake Docker form has no final LF");
            bytes
        })
        .collect::<Vec<_>>();
    assert_eq!(
        fs::metadata(&setup.receipts).unwrap().permissions().mode() & 0o077,
        0,
        "receipt directory remains private"
    );
    assert_eq!(
        fs::metadata(setup.receipts.join("slot-2-input-hash-run"))
            .unwrap()
            .permissions()
            .mode()
            & 0o077,
        0,
        "the atomically claimed cidfile namespace remains private"
    );
    let parsed = classify_docker_receipts(
        &setup.receipts,
        ReceiptExpectation::CompleteScalarComparison,
        true,
    );
    assert!(
        parsed.valid,
        "the shim receipt transcript is the strict full sequence"
    );
    assert_eq!(parsed.attempt_count, 4);
    assert_eq!(parsed.completion_count, 4);
    assert_eq!(parsed.cidfile_count, 3);
    for ((path, _), before) in cidfiles.iter().zip(before_collection) {
        assert_eq!(
            fs::read(path).expect("the cidfile remains readable after collection"),
            before,
            "receipt collection does not rewrite cidfile bytes"
        );
    }
    fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_shim_rejects_a_preoccupied_cidfile_namespace_before_forwarding() {
    let setup = docker_shim_test("cidfile-namespace-preoccupied");
    let image = [
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        "openroad/orfs:latest",
    ];
    assert!(docker_shim_command(&setup, &image)
        .output()
        .expect("shim image inspect is launched")
        .status
        .success());
    fs::create_dir(setup.receipts.join("slot-2-input-hash-run"))
        .expect("competing cidfile namespace is occupied");

    let input = accepted_input_hash_args();
    let output = docker_shim_command(&setup, &input)
        .output()
        .expect("shim input-hash call is launched");
    assert!(
        !output.status.success(),
        "a preoccupied cidfile namespace is rejected before Docker can be forwarded"
    );
    assert_eq!(
        fake_docker_invocations(&setup.fake).len(),
        1,
        "the competing namespace prevents the second fake Docker invocation"
    );
    assert!(
        !setup
            .receipts
            .join("attempt-2-input-hash-run.receipt")
            .exists(),
        "the failed namespace claim happens before the attempt receipt"
    );
    fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_shim_rejects_a_cidfile_namespace_replacement_without_a_fake_docker_log() {
    let setup = docker_shim_test("cidfile-namespace-replaced");
    let image = [
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        "openroad/orfs:latest",
    ];
    assert!(docker_shim_command(&setup, &image)
        .output()
        .expect("shim image inspect is launched")
        .status
        .success());

    let input = accepted_input_hash_args();
    let output = docker_shim_command(&setup, &input)
        .env("POWERSCOPE_FAKE_DOCKER_RACE", "swap-cidfile-namespace")
        .output()
        .expect("shim input-hash call is launched");
    assert!(
        !output.status.success(),
        "a fake that swaps the claimed cidfile namespace is rejected after return"
    );
    assert_eq!(
        fake_docker_invocations(&setup.fake).len(),
        1,
        "the race hook exits before recording or creating a cidfile for the run"
    );
    assert!(
        setup
            .receipts
            .join("attempt-2-input-hash-run.receipt")
            .is_file(),
        "the receipt proves the namespace was claimed before the forwarded attempt"
    );
    assert!(
        !setup
            .receipts
            .join("completion-2-input-hash-run.receipt")
            .exists(),
        "a replaced namespace can never publish a completion receipt"
    );
    fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_shim_writes_an_attempt_but_no_completion_for_a_failed_real_docker() {
    let setup = docker_shim_test("failed-forward");
    let image = [
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        "openroad/orfs:latest",
    ];
    let output = docker_shim_command(&setup, &image)
        .env("POWERSCOPE_FAKE_DOCKER_STATUS", "17")
        .output()
        .expect("shim is launched");
    assert_eq!(output.status.code(), Some(17));
    assert!(setup
        .receipts
        .join("attempt-1-image-inspect.receipt")
        .is_file());
    assert!(!setup
        .receipts
        .join("completion-1-image-inspect.receipt")
        .exists());
    assert_eq!(fake_docker_invocations(&setup.fake).len(), 1);
    fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_shim_rejects_every_unreviewed_shape_before_the_fake_docker_runs() {
    let cases: Vec<Vec<&str>> = vec![
        vec![
            "--debug",
            "image",
            "inspect",
            "--format",
            "{{index .RepoDigests 0}}",
            "openroad/orfs:latest",
        ],
        vec![
            "run",
            "--platform",
            "linux/amd64",
            "--rm",
            "--entrypoint",
            "/bin/sh",
            "openroad/orfs:latest",
            "-c",
            docker_input_hash_command(),
        ],
        vec![
            "run",
            "--rm",
            "--platform",
            "linux/amd64",
            "--entrypoint",
            "/bin/bash",
            "openroad/orfs:latest",
            "-c",
            docker_input_hash_command(),
        ],
        vec!["create", "openroad/orfs:latest"],
        vec!["start", "abcdef012345"],
        vec!["container", "run", "openroad/orfs:latest"],
        vec!["compose", "up"],
        vec!["stack", "deploy"],
        vec!["service", "create"],
        vec!["docker-compose", "up"],
        vec!["unknown"],
    ];
    for (index, arguments) in cases.into_iter().enumerate() {
        let setup = docker_shim_test(&format!("reject-{index}"));
        let output = docker_shim_command(&setup, &arguments)
            .output()
            .expect("shim is launched");
        assert!(
            !output.status.success(),
            "unreviewed Docker form {arguments:?} is rejected"
        );
        assert!(
            fake_docker_invocations(&setup.fake).is_empty(),
            "unreviewed Docker form {arguments:?} never reaches the fake Docker"
        );
        fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
    }
}

#[test]
fn docker_shim_rejects_changed_reviewed_tokens_and_invalid_environment_before_forwarding() {
    let token_cases = [
        ("mount", 6, "/wrong:/wrong"),
        ("home", 8, "HOME=/wrong"),
        ("working-directory", 10, "/wrong"),
        ("image", 11, "wrong/openroad:latest"),
        ("executable", 12, "/wrong/openroad"),
    ];
    for (name, index, replacement) in token_cases {
        let setup = docker_shim_test(&format!("reject-token-{name}"));
        let mut arguments = accepted_openroad_args(&setup, &["-no_init", "-exit"]);
        arguments[index] = replacement;
        assert!(
            !docker_shim_command(&setup, &arguments)
                .output()
                .expect("shim is launched")
                .status
                .success(),
            "changed reviewed OpenROAD {name} token is rejected"
        );
        assert!(fake_docker_invocations(&setup.fake).is_empty());
        fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
    }

    for (name, index, replacement) in [
        ("input-image", 6, "wrong/openroad:latest"),
        ("hash-command", 8, "sha256sum /tmp/not-frozen"),
    ] {
        let setup = docker_shim_test(&format!("reject-input-{name}"));
        let mut arguments = accepted_input_hash_args();
        arguments[index] = replacement;
        assert!(
            !docker_shim_command(&setup, &arguments)
                .output()
                .expect("shim is launched")
                .status
                .success(),
            "changed reviewed input-hash {name} is rejected"
        );
        assert!(fake_docker_invocations(&setup.fake).is_empty());
        fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
    }

    let environment_cases = [
        ("relative-real", Some("relative-docker"), None, None),
        (
            "missing-real",
            Some("/definitely/missing/docker"),
            None,
            None,
        ),
        (
            "unsafe-label",
            None,
            Some("unsafe label.0123456789abcdef0123456789abcdef"),
            None,
        ),
        ("missing-receipts", None, None, Some("missing")),
    ];
    let image = [
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        "openroad/orfs:latest",
    ];
    for (name, real, label, receipts) in environment_cases {
        let setup = docker_shim_test(&format!("reject-environment-{name}"));
        let mut command = docker_shim_command(&setup, &image);
        if let Some(real) = real {
            command.env("POWERSCOPE_REAL_DOCKER", real);
        }
        if let Some(label) = label {
            command.env("POWERSCOPE_DAY5_DOCKER_LABEL", label);
        }
        if receipts.is_some() {
            command.env_remove("POWERSCOPE_DAY5_DOCKER_RECEIPTS");
        }
        assert!(
            !command.output().expect("shim is launched").status.success(),
            "invalid {name} shim environment is rejected"
        );
        assert!(fake_docker_invocations(&setup.fake).is_empty());
        fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
    }

    let nonexecutable = docker_shim_test("reject-environment-nonexecutable");
    let inert = nonexecutable.root.join("not-executable-docker");
    fs::write(&inert, "#!/bin/sh\nexit 0\n").expect("inert fake Docker is written");
    assert!(!docker_shim_command(&nonexecutable, &image)
        .env("POWERSCOPE_REAL_DOCKER", &inert)
        .output()
        .expect("shim is launched")
        .status
        .success());
    assert!(fake_docker_invocations(&nonexecutable.fake).is_empty());
    fs::remove_dir_all(nonexecutable.root).expect("Docker shim test directory is removed");

    let self_alias = docker_shim_test("reject-environment-self");
    let shim = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/day5/docker");
    assert!(!docker_shim_command(&self_alias, &image)
        .env("POWERSCOPE_REAL_DOCKER", shim)
        .output()
        .expect("shim is launched")
        .status
        .success());
    assert!(fake_docker_invocations(&self_alias.fake).is_empty());
    fs::remove_dir_all(self_alias.root).expect("Docker shim test directory is removed");

    let nonprivate = docker_shim_test("reject-environment-nonprivate-receipts");
    let mut permissions = fs::metadata(&nonprivate.receipts)
        .expect("receipt directory metadata exists")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&nonprivate.receipts, permissions)
        .expect("test receipt directory becomes non-private");
    assert!(!docker_shim_command(&nonprivate, &image)
        .output()
        .expect("shim is launched")
        .status
        .success());
    assert!(fake_docker_invocations(&nonprivate.fake).is_empty());
    fs::remove_dir_all(nonprivate.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_shim_rejects_a_third_openroad_call_before_forwarding() {
    let setup = docker_shim_test("reject-third-openroad");
    let image = [
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        "openroad/orfs:latest",
    ];
    assert!(docker_shim_command(&setup, &image)
        .output()
        .unwrap()
        .status
        .success());
    assert!(docker_shim_command(&setup, &accepted_input_hash_args())
        .output()
        .unwrap()
        .status
        .success());
    assert!(docker_shim_command(
        &setup,
        &accepted_openroad_args(&setup, &["-no_init", "-exit"])
    )
    .output()
    .unwrap()
    .status
    .success());
    assert!(docker_shim_command(
        &setup,
        &accepted_openroad_args(&setup, &["-no_init", "-exit", "driver.tcl"])
    )
    .output()
    .unwrap()
    .status
    .success());
    assert!(!docker_shim_command(
        &setup,
        &accepted_openroad_args(&setup, &["-no_init", "-exit"])
    )
    .output()
    .expect("shim is launched")
    .status
    .success());
    assert_eq!(fake_docker_invocations(&setup.fake).len(), 4);
    fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_shim_canonicalizes_itself_when_found_through_path() {
    let setup = docker_shim_test("path-invocation");
    let shim_directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/day5");
    let mut path = shim_directory.into_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").expect("test PATH is set"));
    let output = Command::new("docker")
        .env("PATH", path)
        .env("HOME", &setup.home)
        .env("PWD", &setup.root)
        .env("POWERSCOPE_REAL_DOCKER", &setup.fake)
        .env("POWERSCOPE_DAY5_DOCKER_LABEL", DOCKER_OWNERSHIP_VALUE)
        .env("POWERSCOPE_DAY5_DOCKER_RECEIPTS", &setup.receipts)
        .args([
            "image",
            "inspect",
            "--format",
            "{{index .RepoDigests 0}}",
            "openroad/orfs:latest",
        ])
        .output()
        .expect("PATH-resolved shim is launched");
    assert!(
        output.status.success(),
        "PATH invocation does not defeat self canonicalization"
    );
    assert_eq!(fake_docker_invocations(&setup.fake).len(), 1);
    fs::remove_dir_all(setup.root).expect("Docker shim test directory is removed");
}

#[test]
fn docker_receipt_collection_accepts_one_final_lf_for_compatibility() {
    for (name, child_succeeded) in [("receipt-full-pass", true), ("receipt-full-fail", false)] {
        let receipts = docker_receipt_directory(name);
        write_completed_receipt_prefix(&receipts, DOCKER_RECEIPT_SLOTS.len());

        let cidfiles = [
            receipts.join("slot-2-input-hash-run/container-id"),
            receipts.join("slot-3-openroad-version-run/container-id"),
            receipts.join("slot-4-openroad-export-run/container-id"),
        ];
        let before_collection = cidfiles
            .iter()
            .map(|path| {
                let bytes = fs::read(path).expect("the one-final-LF cidfile is readable");
                assert_eq!(
                    bytes.len(),
                    65,
                    "the compatibility fixture has one final LF"
                );
                assert_eq!(bytes.last(), Some(&b'\n'));
                bytes
            })
            .collect::<Vec<_>>();

        let collection = collect_docker_receipts(&receipts);
        assert!(collection.diagnostics.is_empty());
        assert_eq!(collection.observations.len(), 8);
        assert_eq!(collection.valid_cidfile_ids.len(), 3);
        assert_eq!(
            collection
                .observations
                .iter()
                .map(|receipt| (receipt.kind, receipt.completed))
                .collect::<Vec<_>>(),
            vec![
                (DockerCallKind::ImageInspect, false),
                (DockerCallKind::ImageInspect, true),
                (DockerCallKind::InputHashRun, false),
                (DockerCallKind::InputHashRun, true),
                (DockerCallKind::OpenroadVersionRun, false),
                (DockerCallKind::OpenroadVersionRun, true),
                (DockerCallKind::OpenroadExportRun, false),
                (DockerCallKind::OpenroadExportRun, true),
            ]
        );

        let outcome = classify_docker_receipts(
            &receipts,
            ReceiptExpectation::CompleteScalarComparison,
            child_succeeded,
        );
        assert!(outcome.valid, "a complete scalar result may PASS or FAIL");
        assert_eq!(outcome.attempt_count, 4);
        assert_eq!(outcome.completion_count, 4);
        assert_eq!(outcome.cidfile_count, 3);
        assert!(outcome.diagnostics.is_empty());
        for (path, before) in cidfiles.iter().zip(&before_collection) {
            assert_eq!(
                fs::read(path).expect("the one-final-LF cidfile remains readable"),
                *before,
                "receipt collection preserves the compatibility cidfile bytes"
            );
        }

        fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
    }
}

#[test]
fn docker_receipt_collection_rejects_malformed_cidfiles_fail_closed() {
    enum MalformedCidfile {
        Bytes(Vec<u8>),
        Missing,
        Directory,
        Symlink,
    }

    let valid_id = DOCKER_RECEIPT_SLOTS[1]
        .3
        .expect("input-hash receipt has a test ID")
        .as_bytes();
    let mut padded = valid_id.to_vec();
    padded.push(b'x');
    let cases = vec![
        ("empty", MalformedCidfile::Bytes(Vec::new())),
        ("short", MalformedCidfile::Bytes(valid_id[..12].to_vec())),
        ("padded", MalformedCidfile::Bytes(padded)),
        ("missing", MalformedCidfile::Missing),
        ("directory", MalformedCidfile::Directory),
        ("symlink", MalformedCidfile::Symlink),
    ];

    for (name, malformed) in cases {
        let receipts = docker_receipt_directory(&format!("receipt-malformed-{name}"));
        write_completed_receipt_prefix(&receipts, DOCKER_RECEIPT_SLOTS.len());
        let cidfile = receipts.join("slot-2-input-hash-run/container-id");
        let is_symlink = matches!(&malformed, MalformedCidfile::Symlink);
        match malformed {
            MalformedCidfile::Bytes(bytes) => {
                fs::write(&cidfile, bytes).expect("malformed cidfile bytes are written");
            }
            MalformedCidfile::Missing => {
                fs::remove_file(&cidfile).expect("the malformed cidfile is removed");
            }
            MalformedCidfile::Directory => {
                fs::remove_file(&cidfile).expect("the file-form cidfile is removed");
                fs::create_dir(&cidfile).expect("the directory-form cidfile is created");
            }
            MalformedCidfile::Symlink => {
                fs::remove_file(&cidfile).expect("the file-form cidfile is removed");
                let target = receipts.parent().unwrap().join("symlink-target");
                fs::write(
                    &target,
                    "4444444444444444444444444444444444444444444444444444444444444444",
                )
                .expect("the unique symlink target is written outside the receipts directory");
                std::os::unix::fs::symlink(&target, &cidfile)
                    .expect("the symlink-form cidfile is created");
            }
        }

        let collection = collect_docker_receipts(&receipts);
        assert_eq!(
            collection.valid_cidfile_ids,
            container_ids(&[
                "2222222222222222222222222222222222222222222222222222222222222222",
                "3333333333333333333333333333333333333333333333333333333333333333",
            ]),
            "safe cidfiles remain collectable for {name}"
        );
        if is_symlink {
            assert!(
                collection.diagnostics.iter().any(|diagnostic| {
                    diagnostic.contains(
                        "cidfile `slot-2-input-hash-run/container-id` is not a regular non-symlink file",
                    )
                }),
                "symlink collection must report the exact slot-2 rejection: {:?}",
                collection.diagnostics
            );
        }
        let outcome = classify_docker_receipts(
            &receipts,
            ReceiptExpectation::CompleteScalarComparison,
            true,
        );
        assert!(!outcome.valid, "malformed {name} cidfile must fail closed");
        assert_eq!(outcome.attempt_count, 4);
        assert_eq!(outcome.completion_count, 4);
        assert_eq!(outcome.cidfile_count, 2);
        assert!(
            !collection.diagnostics.is_empty() || !outcome.diagnostics.is_empty(),
            "malformed {name} cidfile must leave a diagnostic"
        );

        fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
    }

    let receipts = docker_receipt_directory("receipt-malformed-all");
    write_completed_receipt_prefix(&receipts, DOCKER_RECEIPT_SLOTS.len());
    fs::write(receipts.join("slot-2-input-hash-run/container-id"), [])
        .expect("empty cidfile is written");
    fs::write(
        receipts.join("slot-3-openroad-version-run/container-id"),
        valid_id[..12].to_vec(),
    )
    .expect("short cidfile is written");
    fs::write(receipts.join("slot-4-openroad-export-run/container-id"), {
        let mut bytes = DOCKER_RECEIPT_SLOTS[3]
            .3
            .expect("export receipt has a test ID")
            .as_bytes()
            .to_vec();
        bytes.push(b'x');
        bytes
    })
    .expect("padded cidfile is written");
    let collection = collect_docker_receipts(&receipts);
    assert!(collection.valid_cidfile_ids.is_empty());
    assert!(!collection.diagnostics.is_empty());
    let outcome = classify_docker_receipts(
        &receipts,
        ReceiptExpectation::CompleteScalarComparison,
        true,
    );
    assert!(!outcome.valid, "all malformed cidfiles must fail closed");
    assert_eq!(outcome.cidfile_count, 0);
    assert!(!outcome.diagnostics.is_empty());
    fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
}

#[test]
fn docker_receipt_early_exit_accepts_every_strict_event_prefix_only_on_child_failure() {
    for events in 0..(DOCKER_RECEIPT_SLOTS.len() * 2) {
        let receipts = docker_receipt_directory(&format!("receipt-prefix-{events}"));
        write_receipt_event_prefix(&receipts, events);

        let failed_child =
            classify_docker_receipts(&receipts, ReceiptExpectation::EarlyExit, false);
        assert!(
            failed_child.valid,
            "the first {events} receipt events are a strict early prefix"
        );
        assert_eq!(failed_child.attempt_count, (events + 1) / 2);
        assert_eq!(failed_child.completion_count, events / 2);

        let successful_child =
            classify_docker_receipts(&receipts, ReceiptExpectation::EarlyExit, true);
        assert!(
            !successful_child.valid,
            "an early receipt prefix disagrees with a successful C child"
        );

        fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
    }
}

#[test]
fn docker_receipt_rejects_complete_early_exit_and_nonprefix_or_incomplete_sequences() {
    let complete = docker_receipt_directory("receipt-complete-early");
    write_completed_receipt_prefix(&complete, DOCKER_RECEIPT_SLOTS.len());
    assert!(
        !classify_docker_receipts(&complete, ReceiptExpectation::EarlyExit, false).valid,
        "a complete sequence is not an early exit"
    );
    fs::remove_dir_all(complete.parent().unwrap()).expect("receipt test root is removed");

    let skipped = docker_receipt_directory("receipt-skipped");
    write_completed_receipt_prefix(&skipped, 1);
    write_docker_receipt(&skipped, "attempt", "openroad-version-run", true);
    write_docker_receipt(&skipped, "completion", "openroad-version-run", false);
    assert!(
        !classify_docker_receipts(&skipped, ReceiptExpectation::EarlyExit, false).valid,
        "skipping input hash is never a strict prefix"
    );
    fs::remove_dir_all(skipped.parent().unwrap()).expect("receipt test root is removed");

    let missing_cidfile = docker_receipt_directory("receipt-missing-cidfile");
    write_completed_receipt_prefix(&missing_cidfile, DOCKER_RECEIPT_SLOTS.len());
    fs::remove_file(missing_cidfile.join("slot-4-openroad-export-run/container-id"))
        .expect("test removes one cidfile");
    let missing = classify_docker_receipts(
        &missing_cidfile,
        ReceiptExpectation::CompleteScalarComparison,
        true,
    );
    assert!(!missing.valid);
    assert_eq!(missing.cidfile_count, 2);
    fs::remove_dir_all(missing_cidfile.parent().unwrap()).expect("receipt test root is removed");
}

#[test]
fn docker_receipt_collection_retains_safe_cidfiles_despite_malformed_metadata() {
    let receipts = docker_receipt_directory("receipt-malformed-collect");
    write_completed_receipt_prefix(&receipts, DOCKER_RECEIPT_SLOTS.len());
    fs::write(
        receipts.join("completion-3-openroad-version-run.receipt"),
        "powerscope-day5-docker-receipt-v1\ntype=completion\nkind=openroad-version-run\nslot=3\nsignature=wrong\ncidfile=slot-3-openroad-version-run/container-id\nstatus=SUCCESS\n",
    )
    .expect("malformed receipt metadata is written");

    let collection = collect_docker_receipts(&receipts);
    assert!(
        !collection.diagnostics.is_empty(),
        "malformed metadata is diagnostic rather than an early return"
    );
    assert_eq!(collection.valid_cidfile_ids.len(), 3);
    assert!(collection.valid_cidfile_ids.contains(
        &ContainerId::parse("2222222222222222222222222222222222222222222222222222222222222222")
            .expect("full test ID is valid")
    ));
    assert!(
        !classify_docker_receipts(
            &receipts,
            ReceiptExpectation::CompleteScalarComparison,
            true,
        )
        .valid
    );

    fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
}

#[test]
fn docker_receipt_requires_the_cidfile_bound_to_each_completed_run() {
    let receipts = docker_receipt_directory("receipt-cidfile-binding");
    write_completed_receipt_prefix(&receipts, 2);
    fs::create_dir(receipts.join("slot-3-openroad-version-run"))
        .expect("wrong reviewed cidfile namespace is created");
    fs::rename(
        receipts.join("slot-2-input-hash-run/container-id"),
        receipts.join("slot-3-openroad-version-run/container-id"),
    )
    .expect("test moves the valid ID to a reviewed but wrong cidfile slot");

    let outcome = classify_docker_receipts(&receipts, ReceiptExpectation::EarlyExit, false);
    assert!(
        !outcome.valid,
        "a valid ID in another reviewed cidfile cannot stand in for the input-hash cidfile"
    );
    assert_eq!(outcome.cidfile_count, 1);
    fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
}

#[test]
fn docker_receipt_allows_a_safe_cidfile_from_a_terminal_failed_run_attempt() {
    let receipts = docker_receipt_directory("receipt-terminal-attempt-cidfile");
    write_receipt_event_prefix(&receipts, 3);
    write_docker_receipt(&receipts, "attempt", "input-hash-run", true);

    let outcome = classify_docker_receipts(&receipts, ReceiptExpectation::EarlyExit, false);
    assert!(
        outcome.valid,
        "a terminal failed run can still leave a cleanup cidfile"
    );
    assert_eq!(outcome.attempt_count, 2);
    assert_eq!(outcome.completion_count, 1);
    assert_eq!(outcome.cidfile_count, 1);
    fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");
}

#[test]
fn docker_receipt_rejects_duplicate_reordered_unexpected_and_status_inconsistent_metadata() {
    let receipts = docker_receipt_directory("receipt-malformed-sequence");
    write_completed_receipt_prefix(&receipts, DOCKER_RECEIPT_SLOTS.len());
    fs::write(
        receipts.join("attempt-5-image-inspect.receipt"),
        "powerscope-day5-docker-receipt-v1\ntype=attempt\nkind=image-inspect\nslot=5\nsignature=image-inspect-v1\ncidfile=-\nstatus=FORWARDED\n",
    )
    .expect("unexpected duplicate receipt is written");
    let duplicate = classify_docker_receipts(
        &receipts,
        ReceiptExpectation::CompleteScalarComparison,
        true,
    );
    assert!(!duplicate.valid);
    assert!(!duplicate.diagnostics.is_empty());
    fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");

    let reordered = docker_receipt_directory("receipt-reordered");
    write_completed_receipt_prefix(&reordered, DOCKER_RECEIPT_SLOTS.len());
    fs::write(
        reordered.join("attempt-2-input-hash-run.receipt"),
        "powerscope-day5-docker-receipt-v1\ntype=attempt\nkind=openroad-version-run\nslot=2\nsignature=openroad-version-run-v1\ncidfile=slot-3-openroad-version-run/container-id\nstatus=FORWARDED\n",
    )
    .expect("reordered metadata is written");
    assert!(
        !classify_docker_receipts(
            &reordered,
            ReceiptExpectation::CompleteScalarComparison,
            true,
        )
        .valid
    );
    fs::remove_dir_all(reordered.parent().unwrap()).expect("receipt test root is removed");

    let incomplete = docker_receipt_directory("receipt-completion-without-attempt");
    write_docker_receipt(&incomplete, "completion", "image-inspect", false);
    assert!(
        !classify_docker_receipts(&incomplete, ReceiptExpectation::EarlyExit, false).valid,
        "a completion without its preceding attempt is not a strict event prefix"
    );
    fs::remove_dir_all(incomplete.parent().unwrap()).expect("receipt test root is removed");
}

#[test]
fn docker_cleanup_removes_label_only_cidfile_only_and_overlapping_discoveries_once() {
    let cases = [
        (
            "label-only",
            format!("{DOCKER_FULL_ID}\n"),
            container_ids(&[]),
            container_ids(&[DOCKER_FULL_ID]),
        ),
        (
            "cidfile-only",
            String::new(),
            container_ids(&[DOCKER_FULL_ID]),
            container_ids(&[DOCKER_FULL_ID]),
        ),
        (
            "overlap",
            format!("{DOCKER_SHORT_ID}\n"),
            container_ids(&[DOCKER_FULL_ID]),
            container_ids(&[DOCKER_FULL_ID]),
        ),
    ];

    for (name, label_output, recorded, owned) in cases {
        let root = docker_test_directory(&format!("cleanup-{name}"));
        let fake = root.join("real-docker");
        fake_docker_with_responses(&fake, &successful_cleanup_responses(label_output, &owned));

        let proof = clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded)
            .expect("all exact-owned containers are safely cleaned");
        assert_cleanup_proof(&proof, 1);
        let invocations = fake_docker_invocations(&fake);
        assert_eq!(
            invocations
                .iter()
                .filter(|arguments| arguments.as_slice()
                    == ["container", "stop", "--time", "5", DOCKER_FULL_ID])
                .count(),
            1,
            "coalesced discovery stops the container only once"
        );
        assert_eq!(
            invocations
                .iter()
                .filter(|arguments| arguments.as_slice()
                    == ["container", "rm", "--force", DOCKER_FULL_ID])
                .count(),
            1,
            "coalesced discovery removes the container only once"
        );
        fs::remove_dir_all(root).expect("cleanup test directory is removed");
    }
}

#[test]
fn docker_cleanup_handles_zero_and_several_owned_containers() {
    let zero_root = docker_test_directory("cleanup-zero");
    let zero_fake = zero_root.join("real-docker");
    fake_docker_with_responses(
        &zero_fake,
        &successful_cleanup_responses("", &BTreeSet::new()),
    );
    let zero = clean_owned_containers(&zero_fake, DOCKER_OWNERSHIP_VALUE, &BTreeSet::new())
        .expect("empty label sweep proves no cleanup is needed");
    assert_cleanup_proof(&zero, 0);
    assert_eq!(fake_docker_invocations(&zero_fake).len(), 2);
    fs::remove_dir_all(zero_root).expect("cleanup test directory is removed");

    let second = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let third = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let owned = container_ids(&[DOCKER_FULL_ID, second, third]);
    let several_root = docker_test_directory("cleanup-several");
    let several_fake = several_root.join("real-docker");
    fake_docker_with_responses(
        &several_fake,
        &successful_cleanup_responses(format!("{second}\n{third}\n"), &owned),
    );
    let several = clean_owned_containers(&several_fake, DOCKER_OWNERSHIP_VALUE, &recorded)
        .expect("all union-discovered containers are safely cleaned");
    assert_cleanup_proof(&several, 3);
    let invocations = fake_docker_invocations(&several_fake);
    assert_eq!(
        invocations
            .iter()
            .filter(|arguments| arguments.get(1).is_some_and(|command| command == "stop"))
            .count(),
        3
    );
    assert_eq!(
        invocations
            .iter()
            .filter(|arguments| arguments.get(1).is_some_and(|command| command == "rm"))
            .count(),
        3
    );
    fs::remove_dir_all(several_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_treats_recorded_cidfile_ids_already_removed_by_rm_as_clean() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let root = docker_test_directory("cleanup-cidfile-already-removed");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &[
            docker_response(0, "", ""),
            absent_container_response(),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
        ],
    );

    let proof = clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded)
        .expect("a --rm cidfile ID confirmed absent is already clean");
    assert_cleanup_proof(&proof, 0);
    let invocations = fake_docker_invocations(&fake);
    assert_eq!(invocations.len(), 5);
    assert_eq!(
        invocations
            .iter()
            .filter(|arguments| arguments.as_slice()
                == [
                    "container",
                    "ls",
                    "--all",
                    "--quiet",
                    "--filter",
                    &format!("id={DOCKER_FULL_ID}")
                ])
            .count(),
        2,
        "both the failed ownership inspection and final proof use exact successful ID queries"
    );
    assert!(!invocations.iter().any(|arguments| {
        arguments
            .get(1)
            .is_some_and(|command| matches!(command.as_str(), "stop" | "kill" | "rm"))
    }));
    fs::remove_dir_all(root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_refuses_an_unclassified_ownership_inspect_failure_without_touching_ids() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let root = docker_test_directory("cleanup-ownership-inspect-failure");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &[
            docker_response(0, "", ""),
            docker_response(1, "", "daemon unavailable\\n"),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
        ],
    );

    assert!(clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    let invocations = fake_docker_invocations(&fake);
    assert_eq!(invocations.len(), 5);
    assert!(!invocations.iter().any(|arguments| {
        arguments
            .get(1)
            .is_some_and(|command| matches!(command.as_str(), "stop" | "kill" | "rm"))
    }));
    fs::remove_dir_all(root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_kills_after_a_failed_stop_and_blocks_unremovable_containers() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let kill_root = docker_test_directory("cleanup-kill");
    let kill_fake = kill_root.join("real-docker");
    fake_docker_with_responses(
        &kill_fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(1, "", "still running\n"),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
        ],
    );
    let proof = clean_owned_containers(&kill_fake, DOCKER_OWNERSHIP_VALUE, &recorded)
        .expect("a failed stop is followed by kill and removal");
    assert_cleanup_proof(&proof, 1);
    assert!(fake_docker_invocations(&kill_fake)
        .iter()
        .any(|arguments| arguments.as_slice() == ["container", "kill", DOCKER_FULL_ID]));
    fs::remove_dir_all(kill_root).expect("cleanup test directory is removed");

    let stuck_root = docker_test_directory("cleanup-unremovable");
    let stuck_fake = stuck_root.join("real-docker");
    fake_docker_with_responses(
        &stuck_fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(1, "", "remove failed\n"),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
        ],
    );
    assert!(clean_owned_containers(&stuck_fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    let invocations = fake_docker_invocations(&stuck_fake);
    assert!(
        invocations.len() >= 8,
        "final cleanup proofs still run after remove failure"
    );
    fs::remove_dir_all(stuck_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_refuses_label_query_and_nonmatching_owners_without_touching_them() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let query_root = docker_test_directory("cleanup-list-failure");
    let query_fake = query_root.join("real-docker");
    fake_docker_with_responses(
        &query_fake,
        &[docker_response(7, "", "daemon unavailable\n")],
    );
    assert!(clean_owned_containers(&query_fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    assert!(!fake_docker_invocations(&query_fake)
        .iter()
        .any(|arguments| {
            arguments
                .get(1)
                .is_some_and(|command| matches!(command.as_str(), "stop" | "kill" | "rm"))
        }));
    fs::remove_dir_all(query_root).expect("cleanup test directory is removed");

    let mismatch_root = docker_test_directory("cleanup-owner-mismatch");
    let mismatch_fake = mismatch_root.join("real-docker");
    fake_docker_with_responses(
        &mismatch_fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, "final-1.ffffffffffffffffffffffffffffffff\n", ""),
        ],
    );
    assert!(clean_owned_containers(&mismatch_fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    assert!(!fake_docker_invocations(&mismatch_fake)
        .iter()
        .any(|arguments| arguments.get(1).is_some_and(|command| command == "stop")));
    fs::remove_dir_all(mismatch_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_requires_final_label_and_recorded_id_absence() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let root = docker_test_directory("cleanup-final-absence");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
        ],
    );
    assert!(clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    assert!(fake_docker_invocations(&fake).len() >= 5);
    fs::remove_dir_all(root).expect("cleanup test directory is removed");

    let label_root = docker_test_directory("cleanup-final-label");
    let label_fake = label_root.join("real-docker");
    fake_docker_with_responses(
        &label_fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
        ],
    );
    assert!(clean_owned_containers(&label_fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    assert!(fake_docker_invocations(&label_fake).len() >= 5);
    fs::remove_dir_all(label_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_collects_live_owned_ids_before_receipt_classification_and_sweeps_missing_cidfiles(
) {
    let receipts = docker_receipt_directory("cleanup-malformed-receipt");
    write_docker_receipt(&receipts, "attempt", "input-hash-run", true);
    fs::write(
        receipts.join("attempt-2-input-hash-run.receipt"),
        "malformed receipt\n",
    )
    .expect("malformed attempt receipt is written");
    let collection = collect_docker_receipts(&receipts);
    assert_eq!(collection.valid_cidfile_ids.len(), 1);

    let root = docker_test_directory("cleanup-malformed-receipt-docker");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &successful_cleanup_responses("", &collection.valid_cidfile_ids),
    );
    let proof =
        clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &collection.valid_cidfile_ids)
            .expect("a live cidfile ID is cleaned before the malformed transcript is classified");
    assert_cleanup_proof(&proof, 1);
    assert!(!classify_docker_receipts(&receipts, ReceiptExpectation::EarlyExit, false,).valid);
    fs::remove_dir_all(root).expect("cleanup test directory is removed");
    fs::remove_dir_all(receipts.parent().unwrap()).expect("receipt test root is removed");

    let missing_root = docker_test_directory("cleanup-missing-cid-label-sweep");
    let missing_fake = missing_root.join("real-docker");
    let label_owned = container_ids(&[DOCKER_FULL_ID]);
    fake_docker_with_responses(
        &missing_fake,
        &successful_cleanup_responses(format!("{DOCKER_FULL_ID}\n"), &label_owned),
    );
    let proof = clean_owned_containers(&missing_fake, DOCKER_OWNERSHIP_VALUE, &BTreeSet::new())
        .expect("label sweep cleans a live owned container despite no cidfile ID");
    assert_cleanup_proof(&proof, 1);
    fs::remove_dir_all(missing_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_fixed_list_reports_a_preexisting_match_and_never_crosses_ownership_values() {
    let list_root = docker_test_directory("cleanup-preexisting-list");
    let list_fake = list_root.join("real-docker");
    fake_docker_with_responses(
        &list_fake,
        &[docker_response(0, format!("{DOCKER_FULL_ID}\n"), "")],
    );
    let listed = run_docker_control(
        &list_fake,
        DockerControl::ListByLabel(DOCKER_OWNERSHIP_FILTER),
    )
    .expect("fixed label control runs");
    assert!(listed.success);
    assert_eq!(listed.stdout, format!("{DOCKER_FULL_ID}\n").into_bytes());
    fs::remove_dir_all(list_root).expect("cleanup test directory is removed");

    let distinct_root = docker_test_directory("cleanup-distinct-owner");
    let distinct_fake = distinct_root.join("real-docker");
    fake_docker_with_responses(
        &distinct_fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, "other-2.0123456789abcdef0123456789abcdef\n", ""),
        ],
    );
    assert!(clean_owned_containers(
        &distinct_fake,
        DOCKER_OWNERSHIP_VALUE,
        &container_ids(&[DOCKER_FULL_ID]),
    )
    .is_err());
    assert!(!fake_docker_invocations(&distinct_fake)
        .iter()
        .any(|arguments| arguments.get(1).is_some_and(|command| command == "stop")));
    fs::remove_dir_all(distinct_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_accepts_containers_auto_removed_after_stop_or_before_recheck() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let stop_root = docker_test_directory("cleanup-auto-removed-after-stop");
    let stop_fake = stop_root.join("real-docker");
    fake_docker_with_responses(
        &stop_fake,
        &[
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
        ],
    );
    assert_cleanup_proof(
        &clean_owned_containers(&stop_fake, DOCKER_OWNERSHIP_VALUE, &recorded)
            .expect("a container removed by --rm immediately after stop is already clean"),
        1,
    );
    assert!(!fake_docker_invocations(&stop_fake)
        .iter()
        .any(|arguments| arguments.get(1).is_some_and(|command| command == "rm")));
    fs::remove_dir_all(stop_root).expect("cleanup test directory is removed");

    let vanished_root = docker_test_directory("cleanup-disappeared-before-recheck");
    let vanished_fake = vanished_root.join("real-docker");
    fake_docker_with_responses(
        &vanished_fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(1, "", "Error: No such object\n"),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
        ],
    );
    assert_cleanup_proof(
        &clean_owned_containers(&vanished_fake, DOCKER_OWNERSHIP_VALUE, &recorded)
            .expect("a container that disappears before a destructive recheck is already clean"),
        1,
    );
    assert!(!fake_docker_invocations(&vanished_fake)
        .iter()
        .any(|arguments| {
            arguments
                .get(1)
                .is_some_and(|command| matches!(command.as_str(), "stop" | "kill" | "rm"))
        }));
    fs::remove_dir_all(vanished_root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_continues_with_later_owned_ids_after_an_unremovable_one() {
    let second = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let recorded = container_ids(&[DOCKER_FULL_ID, second]);
    let root = docker_test_directory("cleanup-aggregate-later-id");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(1, "", "remove failed\n"),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, "", ""),
        ],
    );

    assert!(clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    assert!(fake_docker_invocations(&fake)
        .iter()
        .any(|arguments| { arguments.as_slice() == ["container", "rm", "--force", second] }));
    fs::remove_dir_all(root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_rechecks_ownership_before_actions_and_never_touches_a_changed_owner() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let root = docker_test_directory("cleanup-changed-owner-before-stop");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &[
            docker_response(0, "", ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "different-1.0123456789abcdef0123456789abcdef\n", ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
        ],
    );

    assert!(clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err());
    assert!(
        !fake_docker_invocations(&fake).iter().any(|arguments| {
            arguments
                .get(1)
                .is_some_and(|command| matches!(command.as_str(), "stop" | "kill" | "rm"))
        }),
        "a container whose owner changes after discovery is never touched"
    );
    fs::remove_dir_all(root).expect("cleanup test directory is removed");
}

#[test]
fn docker_cleanup_rejects_misleading_daemon_text_as_an_absence_proof() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let cases = [
        (
            "non-success",
            docker_response(1, "", "Error: No such object\n"),
        ),
        (
            "success-with-stderr",
            docker_response(0, "", "Error: No such object\n"),
        ),
        (
            "conflicting-stdout-and-stderr",
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), "Error: No such object\n"),
        ),
    ];

    for (name, absence) in cases {
        let root = docker_test_directory(&format!("cleanup-misleading-absence-{name}"));
        let fake = root.join("real-docker");
        fake_docker_with_responses(
            &fake,
            &[
                docker_response(0, "", ""),
                docker_response(1, "", "Error: No such object\n"),
                absence,
                docker_response(0, "", ""),
                docker_response(0, "", ""),
            ],
        );

        assert!(
            clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err(),
            "{name} daemon text cannot prove that a specific container is absent"
        );
        assert!(!fake_docker_invocations(&fake).iter().any(|arguments| {
            arguments
                .get(1)
                .is_some_and(|command| matches!(command.as_str(), "stop" | "kill" | "rm"))
        }));
        fs::remove_dir_all(root).expect("cleanup test directory is removed");
    }
}

#[test]
fn docker_cleanup_continues_from_a_label_query_failure_to_a_provable_recorded_owner() {
    let recorded = container_ids(&[DOCKER_FULL_ID]);
    let root = docker_test_directory("cleanup-label-query-failure-later-owner");
    let fake = root.join("real-docker");
    fake_docker_with_responses(
        &fake,
        &[
            docker_response(1, "", "daemon unavailable\n"),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, format!("{DOCKER_FULL_ID}\n"), ""),
            docker_response(0, ownership_stdout(DOCKER_OWNERSHIP_VALUE), ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
            docker_response(0, "", ""),
        ],
    );

    assert!(
        clean_owned_containers(&fake, DOCKER_OWNERSHIP_VALUE, &recorded).is_err(),
        "the initial query failure remains an unsafe cleanup diagnostic"
    );
    assert!(fake_docker_invocations(&fake).iter().any(|arguments| {
        arguments.as_slice() == ["container", "rm", "--force", DOCKER_FULL_ID]
    }));
    fs::remove_dir_all(root).expect("cleanup test directory is removed");
}
