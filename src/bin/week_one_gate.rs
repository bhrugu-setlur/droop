use droop::week_one_gate::{
    classify_docker_receipts, clean_owned_containers_with_control, collect_docker_receipts, decide,
    evaluate_synthetic_fixture, parse_fixture_c_evidence, parse_frozen_ab_references,
    parse_labeled_container_ids, parse_ngspice_measurements, publish_report_set,
    render_decision_report_with_failure_class, render_fixture_c_report_with_failure_class,
    render_synthetic_report, run_docker_control, run_synthetic_process, validate_portable_reports,
    verify_day5_shim_inventory, Completeness, ContainerId, DockerControl, DockerEvidenceSummary,
    FixtureCExecutionOutcome, FixtureCFailureClass, FixtureCLaunchRequest, FixtureCPreSpawnCause,
    FixtureCResult, FixtureState, FixtureVerdict, FreshFrozenReproduction, FrozenAbMetric,
    FrozenHashSummary, GateDecision, GateRunError, NgspiceIdentity, NgspiceMetric,
    PortabilityContext, ProcessOutput, ReceiptExpectation, ReportSet, ReportTargets,
    ResolvedDocker, SyntheticFixture, SyntheticResult, NGSPICE_TIMEOUT,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Cursor, Read},
    path::{Component, Path, PathBuf},
    process::{self, Command, Output},
    sync::atomic::AtomicBool,
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::{
    ffi::OsStrExt,
    fs::{MetadataExt, PermissionsExt},
    io::{AsRawFd, FromRawFd},
};

#[cfg(unix)]
use std::sync::Arc;

#[cfg(unix)]
const INTERRUPTION_SIGNALS: [libc::c_int; 3] = [
    signal_hook::consts::SIGINT,
    signal_hook::consts::SIGTERM,
    signal_hook::consts::SIGHUP,
];

struct RunRequest {
    run_label: String,
    output_prefix: PathBuf,
}

struct RunCompletion {
    decision: GateDecision,
    #[cfg_attr(not(test), allow(dead_code))]
    published: Vec<PathBuf>,
}

const FROZEN_INPUT_HASHES: [(&str, &str); 5] = [
    (
        "docs/superpowers/specs/2026-08-20-gate-contract.md",
        "f68bfd551e7a5aad8268f5162a011efe3e3f4b2dd6b0b27866432f7b38d79a7a",
    ),
    (
        "fixtures/a_single_node.cir",
        "6d4ca1eb85fd2002e9b0062379a64eb00800b258d01877effd24974e7e6a2e6a",
    ),
    (
        "fixtures/b_mesh10x10.cir",
        "a62ffb6e47adb00b5dc86440793440d0463322e4bc5601920a19aaef02aab3c7",
    ),
    (
        "fixtures/c_cpu/analyze.tcl",
        "558a02321abd4b97b5b4c81561ca41f4f33f0ccccf5880bd0a6aa96e0f3a12ae",
    ),
    (
        "fixtures/gate-reference.txt",
        "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c",
    ),
];
const RESULTS_DIRECTORY: &str = "docs/benchmarks/results";
const FIXTURE_C_SCRATCH_DIRECTORY: &str = "scratch/fixture-c";

struct InitialPreflight {
    root: PathBuf,
    commit: String,
    run_label: String,
    targets: ReportTargets,
    ngspice: NgspiceIdentity,
    original_path: OsString,
    cargo: Option<OsString>,
}

struct ScratchPaths {
    raw: PathBuf,
    compact_evidence: PathBuf,
    receipts: PathBuf,
    anchor: Option<ScratchDirectoryAnchor>,
}

/// A no-follow handle to the workspace and any already-existing fixed
/// fixture-C scratch ancestors.  Task 6 uses it when it creates receipts, so
/// a later lexical-path swap cannot redirect that create into source or Git
/// metadata.
#[cfg(unix)]
struct ScratchDirectoryAnchor {
    workspace: fs::File,
    scratch_root: Option<fs::File>,
    fixture_root: Option<fs::File>,
}

#[cfg(not(unix))]
struct ScratchDirectoryAnchor;

struct FixtureCInputs {
    scratch: ScratchPaths,
    cargo: Option<ResolvedCargo>,
    docker: ResolvedDocker,
    attempt_token: String,
    ownership_value: String,
}

/// The C host command must have a single, auditable transition sequence:
/// `NotStarted` until the fixed request is handed to the runtime, `Started`
/// while that runtime call owns the host process group, and `Cleaned` only
/// after explicit host-reap and union Docker-cleanup proofs succeed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CLaunchState {
    NotStarted,
    Started,
    Cleaned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostProcessReap {
    Proven,
    Unproven,
}

/// The runtime must make the host-process reaping fact explicit.  A completed
/// fixed runner call proves reaping because the process-group runner returns
/// only after it has completed its owned cleanup.  An error from that runner
/// does not establish the same fact, even if Docker cleanup later succeeds.
#[derive(Debug)]
enum FixtureCLaunchOutcome {
    NotStarted {
        cause: FixtureCPreSpawnCause,
        error: GateRunError,
    },
    Completed(ProcessOutput),
    Failed {
        error: GateRunError,
        host_reap: HostProcessReap,
    },
}

impl FixtureCLaunchOutcome {
    fn host_reap(&self) -> HostProcessReap {
        match self {
            Self::NotStarted { .. } => HostProcessReap::Proven,
            Self::Completed(_) => HostProcessReap::Proven,
            Self::Failed { host_reap, .. } => *host_reap,
        }
    }

    fn into_process_result(self) -> Result<ProcessOutput, GateRunError> {
        match self {
            Self::NotStarted { error, .. } => Err(error),
            Self::Completed(output) => Ok(output),
            Self::Failed { error, .. } => Err(error),
        }
    }
}

/// `run_process_group` errors intentionally map to `Unproven`: an error can
/// arise after a host child was spawned, and callers cannot infer a successful
/// reap merely from a subsequent Docker absence proof.
fn fixture_c_launch_outcome(result: FixtureCExecutionOutcome) -> FixtureCLaunchOutcome {
    match result {
        FixtureCExecutionOutcome::NotStarted { cause, error } => {
            FixtureCLaunchOutcome::NotStarted { cause, error }
        }
        FixtureCExecutionOutcome::Started(Ok(output)) => FixtureCLaunchOutcome::Completed(output),
        FixtureCExecutionOutcome::Started(Err(error)) => FixtureCLaunchOutcome::Failed {
            error,
            host_reap: HostProcessReap::Unproven,
        },
    }
}

struct PublicationContext {
    attempt_token: Option<String>,
    observed_container_ids: BTreeSet<ContainerId>,
    approved_scratch_paths: [String; 3],
}

struct PreflightContext {
    root: PathBuf,
    path: OsString,
    cargo: Option<OsString>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CargoMetadataIdentity {
    is_file: bool,
    is_symlink: bool,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    length: u64,
    #[cfg(unix)]
    mode: u32,
    #[cfg(unix)]
    mtime_seconds: i64,
    #[cfg(unix)]
    mtime_nanoseconds: i64,
    #[cfg(unix)]
    ctime_seconds: i64,
    #[cfg(unix)]
    ctime_nanoseconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CargoIdentitySnapshot {
    launch_metadata: CargoMetadataIdentity,
    raw_link_target: Option<PathBuf>,
    canonical_target: PathBuf,
    canonical_target_metadata: CargoMetadataIdentity,
}

/// The Cargo selection stays opaque after preflight. It preserves the chosen
/// `cargo`-named launch path while retaining a separate canonical target only
/// for exact identity checks immediately before the one fixed C launch.
#[derive(Debug)]
struct ResolvedCargo {
    launch_path: PathBuf,
    snapshot: CargoIdentitySnapshot,
}

fn preflight_error(message: impl Into<String>) -> GateRunError {
    GateRunError::Preflight(message.into())
}

fn initial_preflight(request: &RunRequest) -> Result<InitialPreflight, GateRunError> {
    let path = env::var_os("PATH").ok_or_else(|| preflight_error("PATH is not set"))?;
    let current = env::current_dir().map_err(|error| {
        preflight_error(format!("could not read the current directory: {error}"))
    })?;
    let bootstrap = PreflightContext {
        root: current,
        path: path.clone(),
        cargo: env::var_os("CARGO"),
    };
    let git = resolve_executable_from_path("git", &bootstrap.path)?;
    let arguments = [
        OsString::from("rev-parse"),
        OsString::from("--show-toplevel"),
    ];
    let output = checked_probe(&bootstrap, &git, "git repository root", &arguments)?;
    let root_text = required_utf8_probe_output("git repository root", &output.stdout)?;
    let root_path = PathBuf::from(root_text.trim());
    if !root_path.is_absolute() {
        return Err(preflight_error(
            "git repository root is not an absolute path",
        ));
    }
    let root = fs::canonicalize(&root_path).map_err(|error| {
        preflight_error(format!("could not canonicalize repository root: {error}"))
    })?;
    initial_preflight_with_context(
        request,
        &PreflightContext {
            root,
            path,
            cargo: bootstrap.cargo,
        },
    )
}

fn initial_preflight_with_context(
    request: &RunRequest,
    context: &PreflightContext,
) -> Result<InitialPreflight, GateRunError> {
    let root = fs::canonicalize(&context.root).map_err(|error| {
        preflight_error(format!("could not canonicalize repository root: {error}"))
    })?;
    if !fs::metadata(&root)
        .map_err(|error| preflight_error(format!("could not inspect repository root: {error}")))?
        .is_dir()
    {
        return Err(preflight_error("repository root is not a directory"));
    }
    let scoped = PreflightContext {
        root: root.clone(),
        path: context.path.clone(),
        cargo: context.cargo.clone(),
    };

    validate_run_label(&request.run_label)?;
    let targets = validate_report_targets(&root, &request.output_prefix)?;
    let commit = read_clean_source_commit(&scoped)?;
    verify_frozen_hashes(&root)?;
    let ngspice = resolve_ngspice_identity(&scoped)?;
    let verified_commit = read_clean_source_commit(&scoped)?;
    if verified_commit != commit {
        return Err(preflight_error(
            "repository HEAD changed during ngspice identity preflight",
        ));
    }
    verify_frozen_hashes(&root)?;

    Ok(InitialPreflight {
        root,
        commit,
        run_label: request.run_label.clone(),
        targets,
        ngspice,
        original_path: context.path.clone(),
        cargo: context.cargo.clone(),
    })
}

fn verify_source_identity(initial: &InitialPreflight) -> Result<(), GateRunError> {
    let current = read_clean_source_commit(&PreflightContext {
        root: initial.root.clone(),
        path: initial.original_path.clone(),
        cargo: initial.cargo.clone(),
    })?;
    if current != initial.commit {
        return Err(preflight_error(
            "repository HEAD changed after initial preflight",
        ));
    }
    Ok(())
}

fn finalize_fixture_c_inputs(
    initial: &InitialPreflight,
    random: &mut dyn Read,
    cargo: ResolvedCargo,
    docker: ResolvedDocker,
) -> Result<FixtureCInputs, GateRunError> {
    let mut scratch = scratch_paths_for_label(&initial.run_label)?;
    validate_fixture_c_scratch_paths(initial, &mut scratch)?;

    let mut token_bytes = [0_u8; 16];
    random.read_exact(&mut token_bytes).map_err(|error| {
        preflight_error(format!("could not read exactly 16 random bytes: {error}"))
    })?;
    let attempt_token = token_bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let ownership_value = format!("{}.{}", initial.run_label, attempt_token);

    Ok(FixtureCInputs {
        scratch,
        cargo: Some(cargo),
        docker,
        attempt_token,
        ownership_value,
    })
}

#[cfg(test)]
fn resolve_fixture_c_inputs(
    initial: &InitialPreflight,
    random: &mut dyn Read,
) -> Result<FixtureCInputs, GateRunError> {
    let cargo = ResolvedCargo::resolve(initial)?;
    let docker = resolve_fixture_c_docker(initial)?;
    finalize_fixture_c_inputs(initial, random, cargo, docker)
}

fn cargo_metadata_identity(metadata: &fs::Metadata) -> CargoMetadataIdentity {
    CargoMetadataIdentity {
        is_file: metadata.is_file(),
        is_symlink: metadata.file_type().is_symlink(),
        #[cfg(unix)]
        device: metadata.dev(),
        #[cfg(unix)]
        inode: metadata.ino(),
        length: metadata.len(),
        #[cfg(unix)]
        mode: metadata.mode(),
        #[cfg(unix)]
        mtime_seconds: metadata.mtime(),
        #[cfg(unix)]
        mtime_nanoseconds: metadata.mtime_nsec(),
        #[cfg(unix)]
        ctime_seconds: metadata.ctime(),
        #[cfg(unix)]
        ctime_nanoseconds: metadata.ctime_nsec(),
    }
}

fn platform_cargo_filename() -> &'static OsStr {
    if cfg!(windows) {
        OsStr::new("cargo.exe")
    } else {
        OsStr::new("cargo")
    }
}

fn cargo_filename_is_valid(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    name == platform_cargo_filename()
}

fn capture_cargo_identity(launch_path: &Path) -> Result<CargoIdentitySnapshot, GateRunError> {
    if !launch_path.is_absolute() {
        return Err(preflight_error("Cargo launch path is not absolute"));
    }
    if !cargo_filename_is_valid(launch_path) {
        return Err(preflight_error(
            "Cargo launch path does not have the Cargo filename",
        ));
    }
    let launch = fs::symlink_metadata(launch_path).map_err(|error| {
        preflight_error(format!("could not inspect Cargo launch path: {error}"))
    })?;
    if !launch.is_file() && !launch.file_type().is_symlink() {
        return Err(preflight_error(
            "Cargo launch path is not a regular file or symlink",
        ));
    }
    let raw_link_target = if launch.file_type().is_symlink() {
        Some(fs::read_link(launch_path).map_err(|error| {
            preflight_error(format!("could not read Cargo launch symlink: {error}"))
        })?)
    } else {
        None
    };
    let canonical_target = fs::canonicalize(launch_path).map_err(|error| {
        preflight_error(format!("could not resolve Cargo launch path: {error}"))
    })?;
    let target = fs::metadata(&canonical_target)
        .map_err(|error| preflight_error(format!("could not inspect Cargo target: {error}")))?;
    if !target.is_file() {
        return Err(preflight_error(
            "Cargo canonical target is not a regular file",
        ));
    }
    #[cfg(unix)]
    if target.mode() & 0o111 == 0 {
        return Err(preflight_error("Cargo canonical target is not executable"));
    }
    Ok(CargoIdentitySnapshot {
        launch_metadata: cargo_metadata_identity(&launch),
        raw_link_target,
        canonical_target,
        canonical_target_metadata: cargo_metadata_identity(&target),
    })
}

impl ResolvedCargo {
    fn resolve(initial: &InitialPreflight) -> Result<Self, GateRunError> {
        let launch_path = match &initial.cargo {
            Some(cargo) => {
                let launch_path = PathBuf::from(cargo);
                if cargo.as_os_str().is_empty() || !launch_path.is_absolute() {
                    return Err(preflight_error(
                        "captured CARGO must be a non-empty absolute path",
                    ));
                }
                if !cargo_filename_is_valid(&launch_path) {
                    return Err(preflight_error(
                        "captured CARGO must have the platform Cargo filename",
                    ));
                }
                launch_path
            }
            None => {
                let mut selected = None;
                for directory in env::split_paths(&initial.original_path) {
                    if directory.as_os_str().is_empty() || !directory.is_absolute() {
                        return Err(preflight_error("PATH entry for cargo is not absolute"));
                    }
                    let candidate = directory.join(platform_cargo_filename());
                    match fs::symlink_metadata(&candidate) {
                        Ok(_) => {
                            selected = Some(candidate);
                            break;
                        }
                        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                        Err(error) => {
                            return Err(preflight_error(format!(
                                "could not inspect Cargo PATH candidate: {error}"
                            )));
                        }
                    }
                }
                selected.ok_or_else(|| preflight_error("could not resolve Cargo from PATH"))?
            }
        };
        let snapshot = capture_cargo_identity(&launch_path)?;
        Ok(Self {
            launch_path,
            snapshot,
        })
    }

    fn fixed_fixture_c_launch_request(
        self,
        docker: ResolvedDocker,
        cwd: PathBuf,
        raw_directory: PathBuf,
        compact_evidence: PathBuf,
        ownership_value: String,
        receipts_directory: PathBuf,
        child_path: OsString,
    ) -> Result<FixtureCLaunchRequest, GateRunError> {
        let Self {
            launch_path,
            snapshot,
        } = self;
        FixtureCLaunchRequest::new(
            launch_path,
            move |launch_path| {
                let current = capture_cargo_identity(launch_path)?;
                if current != snapshot {
                    return Err(preflight_error(
                        "Cargo launch identity changed before fixture-C spawn",
                    ));
                }
                Ok(())
            },
            docker,
            cwd,
            raw_directory,
            compact_evidence,
            ownership_value,
            receipts_directory,
            child_path,
        )
    }
}

fn resolve_fixture_c_docker(initial: &InitialPreflight) -> Result<ResolvedDocker, GateRunError> {
    let executable = resolve_executable_from_path("docker", &initial.original_path)?;
    reject_docker_shim_alias(&initial.root, &executable)?;
    ResolvedDocker::resolve(&executable)
}

fn fixture_c_child_path(initial: &InitialPreflight) -> OsString {
    let mut path = initial.root.join("tools/day5").into_os_string();
    path.push(if cfg!(windows) { ";" } else { ":" });
    path.push(&initial.original_path);
    path
}

fn validate_run_label(label: &str) -> Result<(), GateRunError> {
    if label.is_empty()
        || !label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(preflight_error(
            "run label must be non-empty ASCII letters, digits, period, underscore, or hyphen",
        ));
    }
    Ok(())
}

fn normalize_workspace_relative(path: &Path, description: &str) -> Result<PathBuf, GateRunError> {
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err(preflight_error(format!(
            "{description} must be a non-empty workspace-relative path"
        )));
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => normalized.push(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(preflight_error(format!(
                    "{description} must not escape the workspace"
                )));
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(preflight_error(format!("{description} must not be empty")));
    }
    Ok(normalized)
}

fn canonical_directory(path: &Path, description: &str) -> Result<PathBuf, GateRunError> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| preflight_error(format!("could not resolve {description}: {error}")))?;
    if !fs::metadata(&canonical)
        .map_err(|error| preflight_error(format!("could not inspect {description}: {error}")))?
        .is_dir()
    {
        return Err(preflight_error(format!("{description} is not a directory")));
    }
    Ok(canonical)
}

fn resolve_existing_parent(
    root: &Path,
    relative_parent: &Path,
    description: &str,
) -> Result<PathBuf, GateRunError> {
    let mut current = root.to_path_buf();
    for component in relative_parent.components() {
        let Component::Normal(part) = component else {
            return Err(preflight_error(format!(
                "{description} parent is not safely normalized"
            )));
        };
        let candidate = current.join(part);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) => {
                if !metadata.file_type().is_symlink() && !metadata.is_dir() {
                    return Err(preflight_error(format!(
                        "{description} parent contains a non-directory component"
                    )));
                }
                let resolved = fs::canonicalize(&candidate).map_err(|error| {
                    preflight_error(format!("could not resolve {description} parent: {error}"))
                })?;
                if !fs::metadata(&resolved)
                    .map_err(|error| {
                        preflight_error(format!("could not inspect {description} parent: {error}"))
                    })?
                    .is_dir()
                {
                    return Err(preflight_error(format!(
                        "{description} parent is not a directory"
                    )));
                }
                if !resolved.starts_with(root) {
                    return Err(preflight_error(format!(
                        "{description} parent escapes the canonical workspace"
                    )));
                }
                current = resolved;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                current.push(part);
            }
            Err(error) => {
                return Err(preflight_error(format!(
                    "could not inspect {description} parent: {error}"
                )));
            }
        }
    }
    Ok(current)
}

fn ensure_leaf_absent(path: &Path, description: &str) -> Result<(), GateRunError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(preflight_error(format!(
            "{description} is already occupied"
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(preflight_error(format!(
            "could not inspect {description}: {error}"
        ))),
    }
}

fn validate_report_targets(root: &Path, prefix: &Path) -> Result<ReportTargets, GateRunError> {
    let prefix = normalize_workspace_relative(prefix, "report output prefix")?;
    let leaf = prefix
        .file_name()
        .ok_or_else(|| preflight_error("report output prefix must name a leaf"))?
        .to_os_string();
    let relative_parent = prefix.parent().unwrap_or_else(|| Path::new(""));
    let results = canonical_directory(&root.join(RESULTS_DIRECTORY), "results directory")?;
    if !results.starts_with(root) {
        return Err(preflight_error(
            "results directory escapes the canonical workspace",
        ));
    }
    let parent = resolve_existing_parent(root, relative_parent, "report output prefix")?;
    if !parent.starts_with(&results) {
        return Err(preflight_error(
            "report output prefix parent is outside docs/benchmarks/results",
        ));
    }
    if !parent.is_dir() {
        return Err(preflight_error(
            "report output prefix parent does not exist as a directory",
        ));
    }
    let targets = ReportTargets::from_prefix(&parent.join(leaf))?;
    for target in [&targets.a, &targets.b, &targets.c, &targets.decision] {
        ensure_leaf_absent(target, "report output target")?;
    }
    Ok(targets)
}

fn read_clean_source_commit(context: &PreflightContext) -> Result<String, GateRunError> {
    let git = resolve_executable_from_path("git", &context.path)?;
    let status_arguments = [
        OsString::from("status"),
        OsString::from("--porcelain=v1"),
        OsString::from("--untracked-files=all"),
    ];
    let status = checked_probe(context, &git, "git status", &status_arguments)?;
    if !status.stdout.is_empty() {
        return Err(preflight_error("repository source tree is not clean"));
    }
    let head_arguments = [OsString::from("rev-parse"), OsString::from("HEAD")];
    let head = checked_probe(context, &git, "git HEAD", &head_arguments)?;
    let commit = required_utf8_probe_output("git HEAD", &head.stdout)?
        .trim()
        .to_owned();
    if commit.len() != 40
        || !commit
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(preflight_error("git HEAD is not a full lowercase SHA-1"));
    }
    Ok(commit)
}

fn verify_frozen_hashes(root: &Path) -> Result<(), GateRunError> {
    for (relative, expected) in FROZEN_INPUT_HASHES {
        let path = root.join(relative);
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            preflight_error(format!(
                "could not inspect frozen input {relative}: {error}"
            ))
        })?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(preflight_error(format!(
                "frozen input {relative} is not a regular file"
            )));
        }
        let bytes = fs::read(&path).map_err(|error| {
            preflight_error(format!("could not read frozen input {relative}: {error}"))
        })?;
        let actual = format!("{:x}", Sha256::digest(bytes));
        if actual != expected {
            return Err(preflight_error(format!(
                "frozen input hash mismatch for {relative}"
            )));
        }
    }
    Ok(())
}

fn resolve_ngspice_identity(context: &PreflightContext) -> Result<NgspiceIdentity, GateRunError> {
    let brew = resolve_executable_from_path("brew", &context.path)?;
    let list_arguments = [
        OsString::from("list"),
        OsString::from("--versions"),
        OsString::from("ngspice"),
    ];
    let list = checked_probe(context, &brew, "Homebrew ngspice version", &list_arguments)?;
    let list_text = required_utf8_probe_output("Homebrew ngspice version", &list.stdout)?;
    if list_text.split_whitespace().collect::<Vec<_>>() != ["ngspice", "47"] {
        return Err(preflight_error(
            "Homebrew must report exactly ngspice formula version 47",
        ));
    }

    let prefix_arguments = [OsString::from("--prefix"), OsString::from("ngspice")];
    let prefix = checked_probe(context, &brew, "Homebrew ngspice prefix", &prefix_arguments)?;
    let prefix_text = required_utf8_probe_output("Homebrew ngspice prefix", &prefix.stdout)?;
    let formula_prefix = PathBuf::from(prefix_text.trim());
    if !formula_prefix.is_absolute() {
        return Err(preflight_error("Homebrew ngspice prefix is not absolute"));
    }
    let formula_executable = formula_prefix.join("bin/ngspice");
    let formula_executable =
        canonical_executable(&formula_executable, "Homebrew ngspice executable")?;

    let which = resolve_executable_from_path("which", &context.path)?;
    let which_arguments = [OsString::from("ngspice")];
    let which_output = checked_probe(context, &which, "which ngspice", &which_arguments)?;
    let which_text = required_utf8_probe_output("which ngspice", &which_output.stdout)?;
    let which_path = PathBuf::from(which_text.trim());
    if !which_path.is_absolute() {
        return Err(preflight_error(
            "which ngspice did not return an absolute path",
        ));
    }
    let which_executable = canonical_executable(&which_path, "which ngspice executable")?;
    if which_executable != formula_executable {
        return Err(preflight_error(
            "which ngspice does not resolve to the Homebrew formula executable",
        ));
    }

    let file = resolve_executable_from_path("file", &context.path)?;
    let file_arguments = [
        OsString::from("-b"),
        formula_executable.clone().into_os_string(),
    ];
    let file_output = checked_probe(context, &file, "ngspice architecture", &file_arguments)?;
    let file_text = required_utf8_probe_output("ngspice architecture", &file_output.stdout)?;
    if !file_text.contains("Mach-O") || !file_text.contains("arm64") {
        return Err(preflight_error(
            "ngspice executable is not a native arm64 Mach-O binary",
        ));
    }

    let banner_arguments = [OsString::from("-v")];
    let banner = checked_probe(
        context,
        &formula_executable,
        "ngspice version banner",
        &banner_arguments,
    )?;
    let mut banner_bytes = banner.stdout;
    banner_bytes.extend_from_slice(&banner.stderr);
    let banner_text = required_utf8_probe_output("ngspice version banner", &banner_bytes)?;
    let has_version_47 = banner_text
        .lines()
        .any(|line| line.trim_start().starts_with("** ngspice-47 : "));
    if !has_version_47 || !banner_text.contains("Compiled with KLU Direct Linear Solver") {
        return Err(preflight_error(
            "ngspice banner does not prove version 47 with the KLU direct solver",
        ));
    }

    Ok(NgspiceIdentity {
        executable: formula_executable,
        package_manager: "homebrew",
        version: "47",
        architecture: "arm64",
        direct_solver: "KLU",
    })
}

#[allow(dead_code)] // Task 7 consumes the resolved scratch paths.
fn scratch_paths_for_label(label: &str) -> Result<ScratchPaths, GateRunError> {
    validate_run_label(label)?;
    let base = format!("scratch/fixture-c/day5-{label}");
    Ok(ScratchPaths {
        raw: PathBuf::from(format!("{base}-raw")),
        compact_evidence: PathBuf::from(format!("{base}-c.txt")),
        receipts: PathBuf::from(format!("{base}-docker")),
        anchor: None,
    })
}

#[allow(dead_code)] // Task 7 invokes this through fixture-C input resolution.
fn validate_fixture_c_scratch_paths(
    initial: &InitialPreflight,
    scratch: &mut ScratchPaths,
) -> Result<(), GateRunError> {
    let root = fs::canonicalize(&initial.root)
        .map_err(|error| preflight_error(format!("could not canonicalize workspace: {error}")))?;
    let scratch_root = normalize_workspace_relative(
        Path::new(FIXTURE_C_SCRATCH_DIRECTORY),
        "fixture-C scratch directory",
    )?;
    reject_fixed_scratch_symlink_ancestry(&root, &scratch_root)?;
    let resolved_scratch_root =
        resolve_existing_parent(&root, &scratch_root, "fixture-C scratch directory")?;
    if !resolved_scratch_root.starts_with(&root) {
        return Err(preflight_error(
            "fixture-C scratch directory escapes the canonical workspace",
        ));
    }

    for (description, relative) in [
        ("fixture-C raw scratch target", &scratch.raw),
        (
            "fixture-C compact scratch target",
            &scratch.compact_evidence,
        ),
        ("fixture-C Docker receipt directory", &scratch.receipts),
    ] {
        let relative = normalize_workspace_relative(relative, description)?;
        let parent = relative
            .parent()
            .ok_or_else(|| preflight_error(format!("{description} has no parent")))?;
        let resolved_parent = resolve_existing_parent(&root, parent, description)?;
        if !resolved_parent.starts_with(&resolved_scratch_root) {
            return Err(preflight_error(format!(
                "{description} is outside the approved fixture-C scratch directory"
            )));
        }
        ensure_leaf_absent(&root.join(&relative), description)?;
        require_git_ignored(initial, &relative, description)?;
    }
    scratch.anchor = Some(ScratchDirectoryAnchor::open(&root)?);
    Ok(())
}

fn reject_fixed_scratch_symlink_ancestry(
    root: &Path,
    scratch_root: &Path,
) -> Result<(), GateRunError> {
    let mut current = root.to_path_buf();
    for component in scratch_root.components() {
        let Component::Normal(part) = component else {
            return Err(preflight_error(
                "fixture-C scratch directory is not safely normalized",
            ));
        };
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(preflight_error(format!(
                    "fixture-C scratch ancestry contains a symlink: {}",
                    current.display()
                )));
            }
            Ok(metadata) if !metadata.is_dir() => {
                return Err(preflight_error(format!(
                    "fixture-C scratch ancestry contains a non-directory: {}",
                    current.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                return Err(preflight_error(format!(
                    "could not inspect fixture-C scratch ancestry {}: {error}",
                    current.display()
                )));
            }
        }
    }
    Ok(())
}

impl ScratchPaths {
    #[allow(dead_code)] // Task 6 creates this exact receipt directory.
    fn create_receipt_directory(&self) -> Result<(), GateRunError> {
        let leaf = self
            .receipts
            .file_name()
            .ok_or_else(|| preflight_error("fixture-C Docker receipt directory has no leaf"))?;
        self.anchor
            .as_ref()
            .ok_or_else(|| preflight_error("fixture-C scratch directory is not anchored"))?
            .create_private_child(leaf, "fixture-C Docker receipt directory")
    }
}

#[cfg(unix)]
impl ScratchDirectoryAnchor {
    fn open(root: &Path) -> Result<Self, GateRunError> {
        let workspace = open_directory_no_follow(root).map_err(|error| {
            preflight_error(format!(
                "could not open canonical workspace without following symlinks: {error}"
            ))
        })?;
        let scratch_root = match open_directory_at_no_follow(&workspace, OsStr::new("scratch")) {
            Ok(directory) => Some(directory),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(preflight_error(format!(
                    "could not anchor fixture-C scratch directory without following symlinks: {error}"
                )));
            }
        };
        let fixture_root = match scratch_root.as_ref() {
            Some(scratch_root) => {
                match open_directory_at_no_follow(scratch_root, OsStr::new("fixture-c")) {
                    Ok(directory) => Some(directory),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                    Err(error) => {
                        return Err(preflight_error(format!(
                            "could not anchor fixture-C scratch root without following symlinks: {error}"
                        )));
                    }
                }
            }
            None => None,
        };
        Ok(Self {
            workspace,
            scratch_root,
            fixture_root,
        })
    }

    fn create_private_child(&self, leaf: &OsStr, description: &str) -> Result<(), GateRunError> {
        let created_scratch = if self.scratch_root.is_none() {
            Some(
                open_or_create_directory_at_no_follow(&self.workspace, OsStr::new("scratch"))
                    .map_err(|error| {
                        preflight_error(format!(
                            "could not safely create fixture-C scratch parent: {error}"
                        ))
                    })?,
            )
        } else {
            None
        };
        let scratch_root = self
            .scratch_root
            .as_ref()
            .or(created_scratch.as_ref())
            .expect("fixture-C scratch anchor always has a directory");
        let created_fixture = if self.fixture_root.is_none() {
            Some(
                open_or_create_directory_at_no_follow(scratch_root, OsStr::new("fixture-c"))
                    .map_err(|error| {
                        preflight_error(format!(
                            "could not safely create fixture-C scratch root: {error}"
                        ))
                    })?,
            )
        } else {
            None
        };
        let fixture_root = self
            .fixture_root
            .as_ref()
            .or(created_fixture.as_ref())
            .expect("fixture-C scratch anchor always has a root directory");
        mkdir_private_directory_at(fixture_root, leaf).map_err(|error| {
            preflight_error(format!("could not create {description} safely: {error}"))
        })
    }
}

#[cfg(not(unix))]
impl ScratchDirectoryAnchor {
    fn open(_root: &Path) -> Result<Self, GateRunError> {
        Err(preflight_error(
            "fixture-C scratch anchoring requires Unix directory descriptors",
        ))
    }

    fn create_private_child(&self, _leaf: &OsStr, _description: &str) -> Result<(), GateRunError> {
        Err(preflight_error(
            "fixture-C scratch anchoring requires Unix directory descriptors",
        ))
    }
}

#[cfg(unix)]
fn open_directory_no_follow(path: &Path) -> io::Result<fs::File> {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    // SAFETY: `path` is NUL-terminated and remains valid for this call.
    let descriptor = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `open` returned a unique owned descriptor above.
    Ok(unsafe { fs::File::from_raw_fd(descriptor) })
}

#[cfg(unix)]
fn open_directory_at_no_follow(parent: &fs::File, name: &OsStr) -> io::Result<fs::File> {
    let name = std::ffi::CString::new(name.as_bytes())?;
    // SAFETY: `parent` is an open directory descriptor and `name` remains
    // valid for the call. O_NOFOLLOW rejects a swapped symlink component.
    let descriptor = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `openat` returned a unique owned descriptor above.
    Ok(unsafe { fs::File::from_raw_fd(descriptor) })
}

#[cfg(unix)]
fn open_or_create_directory_at_no_follow(parent: &fs::File, name: &OsStr) -> io::Result<fs::File> {
    match open_directory_at_no_follow(parent, name) {
        Ok(directory) => Ok(directory),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let encoded_name = std::ffi::CString::new(name.as_bytes())?;
            // SAFETY: `parent` is anchored and `name` is one fixed path component.
            let result = unsafe { libc::mkdirat(parent.as_raw_fd(), encoded_name.as_ptr(), 0o700) };
            if result < 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::EEXIST) {
                    return Err(error);
                }
            }
            open_directory_at_no_follow(parent, name)
        }
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn mkdir_private_directory_at(parent: &fs::File, leaf: &OsStr) -> io::Result<()> {
    let leaf = std::ffi::CString::new(leaf.as_bytes())?;
    // SAFETY: `parent` is a retained no-follow directory descriptor and
    // `leaf` is a single trusted filename derived from the validated label.
    let result = unsafe { libc::mkdirat(parent.as_raw_fd(), leaf.as_ptr(), 0o700) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[allow(dead_code)] // Task 7 invokes this through fixture-C input resolution.
fn require_git_ignored(
    initial: &InitialPreflight,
    path: &Path,
    description: &str,
) -> Result<(), GateRunError> {
    let context = PreflightContext {
        root: initial.root.clone(),
        path: initial.original_path.clone(),
        cargo: initial.cargo.clone(),
    };
    let git = resolve_executable_from_path("git", &context.path)?;
    let arguments = [
        OsString::from("check-ignore"),
        OsString::from("-q"),
        OsString::from("--no-index"),
        OsString::from("--"),
        path.as_os_str().to_os_string(),
    ];
    let output = Command::new(&git)
        .args(&arguments)
        .current_dir(&context.root)
        .env("PATH", &context.path)
        .output()
        .map_err(|error| preflight_error(format!("could not run git check-ignore: {error}")))?;
    if output.status.success() {
        return Ok(());
    }
    if output.status.code() == Some(1) {
        return Err(preflight_error(format!("{description} is not Git-ignored")));
    }
    Err(preflight_error(format!(
        "git check-ignore could not validate {description}"
    )))
}

#[allow(dead_code)] // Task 7 invokes this through fixture-C input resolution.
fn reject_docker_shim_alias(root: &Path, docker: &Path) -> Result<(), GateRunError> {
    let shim = root.join("tools/day5/docker");
    match fs::symlink_metadata(&shim) {
        Ok(_) => {
            let canonical_shim = canonical_executable(&shim, "day-5 Docker shim")?;
            if canonical_shim == docker {
                return Err(preflight_error(
                    "real Docker executable resolves to the day-5 Docker shim",
                ));
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(preflight_error(format!(
                "could not inspect day-5 Docker shim: {error}"
            )));
        }
    }
    Ok(())
}

fn resolve_executable_from_path(name: &str, path: &OsStr) -> Result<PathBuf, GateRunError> {
    for directory in env::split_paths(path) {
        if directory.as_os_str().is_empty() || !directory.is_absolute() {
            return Err(preflight_error(format!(
                "PATH entry for {name} is not absolute"
            )));
        }
        let candidate = directory.join(name);
        match fs::symlink_metadata(&candidate) {
            Ok(_) => return canonical_executable(&candidate, name),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(preflight_error(format!(
                    "could not inspect executable {name}: {error}"
                )));
            }
        }
    }
    Err(preflight_error(format!(
        "could not resolve executable {name}"
    )))
}

fn canonical_executable(path: &Path, description: &str) -> Result<PathBuf, GateRunError> {
    if !path.is_absolute() {
        return Err(preflight_error(format!(
            "{description} is not an absolute path"
        )));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| preflight_error(format!("could not resolve {description}: {error}")))?;
    let metadata = fs::metadata(&canonical)
        .map_err(|error| preflight_error(format!("could not inspect {description}: {error}")))?;
    if !metadata.is_file() {
        return Err(preflight_error(format!(
            "{description} is not a regular file"
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(preflight_error(format!("{description} is not executable")));
        }
    }
    Ok(canonical)
}

fn checked_probe(
    context: &PreflightContext,
    executable: &Path,
    description: &str,
    arguments: &[OsString],
) -> Result<Output, GateRunError> {
    let output = Command::new(executable)
        .args(arguments)
        .current_dir(&context.root)
        .env("PATH", &context.path)
        .output()
        .map_err(|error| preflight_error(format!("could not start {description}: {error}")))?;
    if !output.status.success() {
        return Err(preflight_error(format!(
            "{description} exited unsuccessfully"
        )));
    }
    Ok(output)
}

fn required_utf8_probe_output<'a>(
    description: &str,
    bytes: &'a [u8],
) -> Result<&'a str, GateRunError> {
    std::str::from_utf8(bytes)
        .map_err(|_| preflight_error(format!("{description} output is not UTF-8")))
}

fn parse_cli(args: &[OsString]) -> Result<RunRequest, GateRunError> {
    let mut run_label = None;
    let mut output_prefix = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index]
            .to_str()
            .ok_or_else(|| GateRunError::InvalidRequest("flag is not UTF-8".into()))?;
        let value = args
            .get(index + 1)
            .ok_or_else(|| GateRunError::InvalidRequest(format!("missing value for {flag}")))?;
        match flag {
            "--run-label" if run_label.is_none() => {
                run_label = Some(
                    value
                        .to_str()
                        .ok_or_else(|| {
                            GateRunError::InvalidRequest("run label is not UTF-8".into())
                        })?
                        .to_owned(),
                );
            }
            "--output-prefix" if output_prefix.is_none() => {
                output_prefix = Some(PathBuf::from(value));
            }
            "--run-label" | "--output-prefix" => {
                return Err(GateRunError::InvalidRequest(format!("duplicate {flag}")));
            }
            _ => return Err(GateRunError::InvalidRequest(format!("unknown flag {flag}"))),
        }
        index += 2;
    }
    Ok(RunRequest {
        run_label: run_label
            .ok_or_else(|| GateRunError::InvalidRequest("missing --run-label".into()))?,
        output_prefix: output_prefix
            .ok_or_else(|| GateRunError::InvalidRequest("missing --output-prefix".into()))?,
    })
}

fn skip_program_name<I>(arguments: I) -> Vec<OsString>
where
    I: IntoIterator<Item = OsString>,
{
    arguments.into_iter().skip(1).collect()
}

fn exit_code(decision: GateDecision) -> i32 {
    match decision {
        GateDecision::Go => 0,
        GateDecision::Kill => 2,
        GateDecision::Invalid => 1,
    }
}

trait Runtime {
    fn initial_preflight(&self, request: &RunRequest) -> Result<InitialPreflight, GateRunError>;
    fn verify_source_identity(&self, initial: &InitialPreflight) -> Result<(), GateRunError>;
    fn run_process(
        &self,
        command: &Path,
        arguments: &[OsString],
        cwd: &Path,
        environment: &[(OsString, OsString)],
        timeout: Duration,
        interrupted: &AtomicBool,
    ) -> Result<ProcessOutput, GateRunError>;
    fn evaluate_synthetic(
        &self,
        fixture: SyntheticFixture,
        netlist: &str,
        fresh: &[NgspiceMetric],
        frozen: &[FrozenAbMetric],
    ) -> SyntheticResult {
        evaluate_synthetic_fixture(fixture, netlist, fresh, frozen)
    }
    fn random_bytes(&self, length: usize) -> Result<Vec<u8>, GateRunError>;
    fn docker_control(
        &self,
        docker: &ResolvedDocker,
        control: DockerControl<'_>,
    ) -> Result<ProcessOutput, GateRunError>;
    fn launch_fixture_c(
        &self,
        request: FixtureCLaunchRequest,
        interrupted: &AtomicBool,
        before_spawn: &mut dyn FnMut(),
    ) -> FixtureCLaunchOutcome;
    fn check_report_targets_vacant(&self, targets: &ReportTargets) -> Result<(), GateRunError>;
    fn validate_portability(
        &self,
        reports: &ReportSet,
        context: &PortabilityContext<'_>,
    ) -> Result<(), GateRunError>;
    fn publish(
        &self,
        targets: &ReportTargets,
        reports: &ReportSet,
    ) -> Result<Vec<PathBuf>, GateRunError>;
}

struct SystemRuntime;

impl Runtime for SystemRuntime {
    fn initial_preflight(&self, request: &RunRequest) -> Result<InitialPreflight, GateRunError> {
        initial_preflight(request)
    }

    fn verify_source_identity(&self, initial: &InitialPreflight) -> Result<(), GateRunError> {
        verify_source_identity(initial)
    }

    fn run_process(
        &self,
        command: &Path,
        arguments: &[OsString],
        cwd: &Path,
        environment: &[(OsString, OsString)],
        timeout: Duration,
        interrupted: &AtomicBool,
    ) -> Result<ProcessOutput, GateRunError> {
        run_synthetic_process(command, arguments, cwd, environment, timeout, interrupted)
    }

    fn random_bytes(&self, length: usize) -> Result<Vec<u8>, GateRunError> {
        let mut bytes = vec![0_u8; length];
        fs::File::open("/dev/urandom")
            .map_err(|error| preflight_error(format!("could not open random source: {error}")))?
            .read_exact(&mut bytes)
            .map_err(|error| preflight_error(format!("could not read random source: {error}")))?;
        Ok(bytes)
    }

    fn docker_control(
        &self,
        docker: &ResolvedDocker,
        control: DockerControl<'_>,
    ) -> Result<ProcessOutput, GateRunError> {
        run_docker_control(docker, control)
    }

    fn launch_fixture_c(
        &self,
        request: FixtureCLaunchRequest,
        interrupted: &AtomicBool,
        before_spawn: &mut dyn FnMut(),
    ) -> FixtureCLaunchOutcome {
        fixture_c_launch_outcome(request.execute_system(interrupted, before_spawn))
    }

    fn check_report_targets_vacant(&self, targets: &ReportTargets) -> Result<(), GateRunError> {
        for target in [&targets.a, &targets.b, &targets.c, &targets.decision] {
            ensure_leaf_absent(target, "report output target")?;
        }
        Ok(())
    }

    fn validate_portability(
        &self,
        reports: &ReportSet,
        context: &PortabilityContext<'_>,
    ) -> Result<(), GateRunError> {
        validate_portable_reports(reports, context)
    }

    fn publish(
        &self,
        targets: &ReportTargets,
        reports: &ReportSet,
    ) -> Result<Vec<PathBuf>, GateRunError> {
        publish_report_set(targets, reports)
    }
}

#[allow(dead_code)] // Task 8's ignored live A/B check reads these audit fields.
struct SyntheticAttempt {
    fresh: Vec<NgspiceMetric>,
    result: SyntheticResult,
    reproduced_decimal_fields: usize,
    host_group_reaped: bool,
}

fn synthetic_fixture_paths(fixture: SyntheticFixture) -> (&'static str, &'static str) {
    match fixture {
        SyntheticFixture::A => ("fixtures/a_single_node.cir", "A"),
        SyntheticFixture::B => ("fixtures/b_mesh10x10.cir", "B"),
    }
}

fn fixture_state_from_synthetic(result: &SyntheticResult) -> FixtureState {
    FixtureState {
        completeness: result.completeness,
        verdict: result.verdict,
    }
}

fn invalid_fixture_c(diagnostic: impl Into<String>) -> FixtureCResult {
    FixtureCResult {
        completeness: Completeness::Invalid,
        verdict: FixtureVerdict::Invalid,
        scalar_phases_complete: false,
        portable_report: String::new(),
        diagnostics: vec![diagnostic.into()],
    }
}

fn unattempted_synthetic_attempt(fixture: SyntheticFixture) -> SyntheticAttempt {
    SyntheticAttempt {
        fresh: Vec::new(),
        result: SyntheticResult::unavailable(
            fixture,
            "fixture was not attempted because the gate stopped before its child started",
        ),
        reproduced_decimal_fields: 0,
        host_group_reaped: true,
    }
}

fn require_synthetic_groups_reaped(
    a: &SyntheticAttempt,
    b: &SyntheticAttempt,
) -> Result<(), GateRunError> {
    require_synthetic_group_reaped(a)?;
    require_synthetic_group_reaped(b)
}

fn require_synthetic_group_reaped(attempt: &SyntheticAttempt) -> Result<(), GateRunError> {
    if attempt.host_group_reaped {
        Ok(())
    } else {
        Err(GateRunError::Process(
            "synthetic fixture host process-group reaping is unproven".into(),
        ))
    }
}

fn run_synthetic_fixture<R: Runtime>(
    runtime: &R,
    initial: &InitialPreflight,
    fixture: SyntheticFixture,
    interrupted: &AtomicBool,
) -> Result<SyntheticAttempt, GateRunError> {
    let (relative_netlist, fixture_name) = synthetic_fixture_paths(fixture);
    let arguments = [OsString::from("-b"), OsString::from(relative_netlist)];
    let environment = [(OsString::from("PATH"), initial.original_path.clone())];
    let output = match runtime.run_process(
        &initial.ngspice.executable,
        &arguments,
        &initial.root,
        &environment,
        NGSPICE_TIMEOUT,
        interrupted,
    ) {
        Ok(output) => output,
        Err(error) => {
            return Ok(SyntheticAttempt {
                fresh: Vec::new(),
                result: SyntheticResult::unavailable(
                    fixture,
                    format!("fixture {fixture_name} ngspice process unavailable: {error}"),
                ),
                reproduced_decimal_fields: 0,
                host_group_reaped: false,
            });
        }
    };
    if !output.success || output.timed_out || output.interrupted || output.required_sigkill {
        return Ok(SyntheticAttempt {
            fresh: Vec::new(),
            result: SyntheticResult::unavailable(
                fixture,
                format!(
                    "fixture {fixture_name} ngspice did not complete normally (success={}, timed_out={}, interrupted={}, required_sigkill={})",
                    output.success, output.timed_out, output.interrupted, output.required_sigkill
                ),
            ),
            reproduced_decimal_fields: 0,
            host_group_reaped: true,
        });
    }

    let stdout = match std::str::from_utf8(&output.stdout) {
        Ok(stdout) => stdout,
        Err(_) => {
            return Ok(SyntheticAttempt {
                fresh: Vec::new(),
                result: SyntheticResult::unavailable(
                    fixture,
                    format!("fixture {fixture_name} ngspice stdout is not UTF-8"),
                ),
                reproduced_decimal_fields: 0,
                host_group_reaped: true,
            });
        }
    };
    let fresh = match parse_ngspice_measurements(fixture, stdout) {
        Ok(fresh) => fresh,
        Err(error) => {
            return Ok(SyntheticAttempt {
                fresh: Vec::new(),
                result: SyntheticResult::unavailable(
                    fixture,
                    format!("fixture {fixture_name} ngspice output is unavailable: {error}"),
                ),
                reproduced_decimal_fields: 0,
                host_group_reaped: true,
            });
        }
    };
    let frozen_text = match fs::read_to_string(initial.root.join("fixtures/gate-reference.txt")) {
        Ok(text) => text,
        Err(error) => {
            return Ok(SyntheticAttempt {
                fresh,
                result: SyntheticResult::unavailable(
                    fixture,
                    format!("fixture {fixture_name} frozen reference is unavailable: {error}"),
                ),
                reproduced_decimal_fields: 0,
                host_group_reaped: true,
            });
        }
    };
    let frozen = match parse_frozen_ab_references(&frozen_text) {
        Ok(references) => match fixture {
            SyntheticFixture::A => references.a,
            SyntheticFixture::B => references.b,
        },
        Err(error) => {
            return Ok(SyntheticAttempt {
                fresh,
                result: SyntheticResult::unavailable(
                    fixture,
                    format!("fixture {fixture_name} frozen reference is invalid: {error}"),
                ),
                reproduced_decimal_fields: 0,
                host_group_reaped: true,
            });
        }
    };
    let netlist = match fs::read_to_string(initial.root.join(relative_netlist)) {
        Ok(netlist) => netlist,
        Err(error) => {
            return Ok(SyntheticAttempt {
                fresh,
                result: SyntheticResult::unavailable(
                    fixture,
                    format!("fixture {fixture_name} netlist is unavailable: {error}"),
                ),
                reproduced_decimal_fields: 0,
                host_group_reaped: true,
            });
        }
    };
    let result = runtime.evaluate_synthetic(fixture, &netlist, &fresh, &frozen);
    let reproduced_decimal_fields = matches!(
        result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Pass
    )
    .then_some(fresh.len() * 2)
    .unwrap_or(0);
    Ok(SyntheticAttempt {
        fresh,
        result,
        reproduced_decimal_fields,
        host_group_reaped: true,
    })
}

fn require_no_preexisting_ownership<R: Runtime>(
    runtime: &R,
    inputs: &FixtureCInputs,
) -> Result<(), GateRunError> {
    let label = format!("org.powerscope.day5.run={}", inputs.ownership_value);
    let output = runtime.docker_control(&inputs.docker, DockerControl::ListByLabel(&label))?;
    if output.timed_out || output.interrupted || output.required_sigkill {
        return Err(GateRunError::Evidence(
            "fixture-C exact-label query did not complete normally".into(),
        ));
    }
    let ids = parse_labeled_container_ids(&output)?;
    if ids.is_empty() {
        Ok(())
    } else {
        Err(preflight_error(
            "fixture-C attempt ownership already has live Docker containers",
        ))
    }
}

fn fixture_c_preflight<R: Runtime>(
    runtime: &R,
    initial: &InitialPreflight,
) -> Result<FixtureCInputs, GateRunError> {
    verify_day5_shim_inventory(&initial.root)?;
    let cargo = ResolvedCargo::resolve(initial)?;
    let docker = resolve_fixture_c_docker(initial)?;
    let bytes = runtime.random_bytes(16)?;
    if bytes.len() != 16 {
        return Err(preflight_error(
            "random source did not return exactly 16 bytes",
        ));
    }
    let mut reader = Cursor::new(bytes);
    finalize_fixture_c_inputs(initial, &mut reader, cargo, docker)
}

fn validate_created_fixture_c_scratch(initial: &InitialPreflight) -> Result<(), GateRunError> {
    let root = fs::canonicalize(&initial.root)
        .map_err(|error| preflight_error(format!("could not canonicalize workspace: {error}")))?;
    let relative = Path::new(FIXTURE_C_SCRATCH_DIRECTORY);
    reject_fixed_scratch_symlink_ancestry(&root, relative)?;
    let scratch = canonical_directory(&root.join(relative), "fixture-C scratch directory")?;
    if !scratch.starts_with(&root) {
        return Err(preflight_error(
            "fixture-C scratch directory escapes the canonical workspace",
        ));
    }
    Ok(())
}

fn prepare_fixture_c_attempt_directories(
    initial: &InitialPreflight,
    inputs: &FixtureCInputs,
) -> Result<(), GateRunError> {
    inputs.scratch.create_receipt_directory()?;
    validate_created_fixture_c_scratch(initial)?;
    let receipts = initial.root.join(&inputs.scratch.receipts);
    let metadata = fs::symlink_metadata(&receipts).map_err(|error| {
        preflight_error(format!(
            "could not inspect fixture-C receipt directory: {error}"
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(preflight_error(
            "fixture-C receipt directory is not a real directory",
        ));
    }
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o777 != 0o700 {
        return Err(preflight_error(
            "fixture-C receipt directory does not have owner-only 0700 permissions",
        ));
    }
    ensure_leaf_absent(
        &initial.root.join(&inputs.scratch.raw),
        "fixture-C raw scratch target",
    )?;
    ensure_leaf_absent(
        &initial.root.join(&inputs.scratch.compact_evidence),
        "fixture-C compact scratch target",
    )?;
    Ok(())
}

fn fixture_c_launch_request(
    initial: &InitialPreflight,
    inputs: &mut FixtureCInputs,
) -> Result<FixtureCLaunchRequest, GateRunError> {
    let cargo = inputs
        .cargo
        .take()
        .ok_or_else(|| preflight_error("fixture-C Cargo capability was already consumed"))?;
    cargo.fixed_fixture_c_launch_request(
        inputs.docker.clone(),
        initial.root.clone(),
        initial.root.join(&inputs.scratch.raw),
        initial.root.join(&inputs.scratch.compact_evidence),
        inputs.ownership_value.clone(),
        initial.root.join(&inputs.scratch.receipts),
        fixture_c_child_path(initial),
    )
}

fn frozen_hash_summary() -> FrozenHashSummary {
    FrozenHashSummary {
        gate_contract: FROZEN_INPUT_HASHES[0].1.into(),
        fixture_a: FROZEN_INPUT_HASHES[1].1.into(),
        fixture_b: FROZEN_INPUT_HASHES[2].1.into(),
        fixture_c_analysis: FROZEN_INPUT_HASHES[3].1.into(),
        reference: FROZEN_INPUT_HASHES[4].1.into(),
    }
}

fn publication_context(
    scratch: &ScratchPaths,
    attempt_token: Option<&str>,
    observed_container_ids: BTreeSet<ContainerId>,
) -> PublicationContext {
    PublicationContext {
        attempt_token: attempt_token.map(str::to_owned),
        observed_container_ids,
        approved_scratch_paths: [
            scratch.raw.to_string_lossy().into_owned(),
            scratch.compact_evidence.to_string_lossy().into_owned(),
            scratch.receipts.to_string_lossy().into_owned(),
        ],
    }
}

fn no_label_docker_evidence() -> DockerEvidenceSummary {
    DockerEvidenceSummary {
        receipts_valid: false,
        attempt_count: 0,
        completion_count: 0,
        cidfile_count: 0,
        owned_container_count: 0,
        cleanup_required: false,
        all_recorded_ids_absent: true,
        label_set_empty: true,
    }
}

fn render_validate_and_publish<R: Runtime>(
    runtime: &R,
    initial: &InitialPreflight,
    a: &SyntheticResult,
    b: &SyntheticResult,
    c: &FixtureCResult,
    c_failure_class: FixtureCFailureClass,
    docker: &DockerEvidenceSummary,
    publication: &PublicationContext,
) -> Result<RunCompletion, GateRunError> {
    // The final source identity check intentionally precedes rendering.  A
    // changed source may not produce new evidence, even an INVALID record.
    runtime.verify_source_identity(initial)?;

    let hashes = frozen_hash_summary();
    let a_report =
        render_synthetic_report(&initial.commit, initial.ngspice.report_fields(), &hashes, a);
    let b_report =
        render_synthetic_report(&initial.commit, initial.ngspice.report_fields(), &hashes, b);
    let c_report = render_fixture_c_report_with_failure_class(c, c_failure_class);
    let c_state = FixtureState {
        completeness: c.completeness,
        verdict: c.verdict,
    };
    let a_state = fixture_state_from_synthetic(a);
    let b_state = fixture_state_from_synthetic(b);
    let decision = decide(a_state, b_state, c_state);
    let decision_report = render_decision_report_with_failure_class(
        &initial.commit,
        &initial.run_label,
        a_state,
        b_state,
        c_state,
        [&a_report, &b_report, &c_report],
        docker,
        decision,
        c_failure_class,
    );
    let reports = ReportSet {
        a: a_report,
        b: b_report,
        c: c_report,
        decision: decision_report,
    };
    let portability = PortabilityContext {
        attempt_token: publication.attempt_token.as_deref(),
        observed_container_ids: &publication.observed_container_ids,
        approved_scratch_paths: [
            &publication.approved_scratch_paths[0],
            &publication.approved_scratch_paths[1],
            &publication.approved_scratch_paths[2],
        ],
    };
    runtime.validate_portability(&reports, &portability)?;
    runtime.check_report_targets_vacant(&initial.targets)?;
    let published = runtime.publish(&initial.targets, &reports)?;
    Ok(RunCompletion {
        decision,
        published,
    })
}

/// Publish only a bounded pre-C INVALID record. With no derived ownership
/// label, Docker ownership and cleanup are vacuously proven. With a derived
/// label but no spawned child, a fresh exact-label query must prove an empty
/// set; a nonempty or uncertain observation is not authority to clean it.
fn publish_not_started_invalid<R: Runtime>(
    runtime: &R,
    initial: &InitialPreflight,
    state: CLaunchState,
    a: &SyntheticAttempt,
    attempted_b: Option<&SyntheticAttempt>,
    inputs: Option<&FixtureCInputs>,
    c_failure_class: FixtureCFailureClass,
) -> Result<RunCompletion, GateRunError> {
    if state != CLaunchState::NotStarted {
        return Err(GateRunError::Process(
            "pre-C invalid publication requires a NotStarted fixture-C host state".into(),
        ));
    }

    let unattempted_b;
    let b = match attempted_b {
        Some(b) => b,
        None => {
            unattempted_b = unattempted_synthetic_attempt(SyntheticFixture::B);
            &unattempted_b
        }
    };
    require_synthetic_groups_reaped(a, b)?;
    let c = invalid_fixture_c("fixture-C was not started");

    let (docker, publication) = match inputs {
        Some(inputs) => {
            require_no_preexisting_ownership(runtime, inputs)?;
            let docker = no_label_docker_evidence();
            let publication = publication_context(
                &inputs.scratch,
                Some(&inputs.attempt_token),
                BTreeSet::new(),
            );
            (docker, publication)
        }
        None => {
            let scratch = scratch_paths_for_label(&initial.run_label)?;
            (
                no_label_docker_evidence(),
                publication_context(&scratch, None, BTreeSet::new()),
            )
        }
    };
    render_validate_and_publish(
        runtime,
        initial,
        &a.result,
        &b.result,
        &c,
        c_failure_class,
        &docker,
        &publication,
    )
}

fn run_week_one_gate_with_interruption<R: Runtime>(
    runtime: &R,
    request: RunRequest,
    interrupted: &AtomicBool,
) -> Result<RunCompletion, GateRunError> {
    let initial = runtime.initial_preflight(&request)?;
    let mut c_launch_state = CLaunchState::NotStarted;

    // An interruption before A has no attempted fixture whose host group can
    // be proven reaped, so it cannot safely publish even an INVALID record.
    if interrupted.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(GateRunError::Process(
            "week-one gate interrupted before fixture A".into(),
        ));
    }

    let a = run_synthetic_fixture(runtime, &initial, SyntheticFixture::A, interrupted)?;
    require_synthetic_group_reaped(&a)?;
    if interrupted.load(std::sync::atomic::Ordering::SeqCst) {
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            None,
            None,
            FixtureCFailureClass::NotStartedPreflight,
        );
    }
    let b = run_synthetic_fixture(runtime, &initial, SyntheticFixture::B, interrupted)?;
    require_synthetic_group_reaped(&b)?;
    runtime.verify_source_identity(&initial)?;
    if interrupted.load(std::sync::atomic::Ordering::SeqCst) {
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            Some(&b),
            None,
            FixtureCFailureClass::NotStartedPreflight,
        );
    }

    let mut inputs = match fixture_c_preflight(runtime, &initial) {
        Ok(inputs) => inputs,
        Err(_) => {
            return publish_not_started_invalid(
                runtime,
                &initial,
                c_launch_state,
                &a,
                Some(&b),
                None,
                FixtureCFailureClass::NotStartedPreflight,
            );
        }
    };
    // A derived label must be trusted before this runner can describe any
    // result as owned.  Query failures, a different owner, or existing
    // ownership fail closed and never enter the publication helper.
    require_no_preexisting_ownership(runtime, &inputs)?;
    if interrupted.load(std::sync::atomic::Ordering::SeqCst) {
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            Some(&b),
            Some(&inputs),
            FixtureCFailureClass::NotStartedPreflight,
        );
    }
    if prepare_fixture_c_attempt_directories(&initial, &inputs).is_err() {
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            Some(&b),
            Some(&inputs),
            FixtureCFailureClass::NotStartedPreflight,
        );
    }
    if interrupted.load(std::sync::atomic::Ordering::SeqCst) {
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            Some(&b),
            Some(&inputs),
            FixtureCFailureClass::NotStartedPreflight,
        );
    }
    let launch = match fixture_c_launch_request(&initial, &mut inputs) {
        Ok(launch) => launch,
        Err(_) => {
            return publish_not_started_invalid(
                runtime,
                &initial,
                c_launch_state,
                &a,
                Some(&b),
                Some(&inputs),
                FixtureCFailureClass::NotStartedPreflight,
            );
        }
    };
    if interrupted.load(std::sync::atomic::Ordering::SeqCst) {
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            Some(&b),
            Some(&inputs),
            FixtureCFailureClass::NotStartedPreflight,
        );
    }

    let mut host_spawned = false;
    let launch_outcome = {
        let mut before_spawn = || {
            host_spawned = true;
            c_launch_state = CLaunchState::Started;
        };
        runtime.launch_fixture_c(launch, interrupted, &mut before_spawn)
    };
    if let FixtureCLaunchOutcome::NotStarted { cause, .. } = &launch_outcome {
        if host_spawned || c_launch_state != CLaunchState::NotStarted {
            return Err(GateRunError::Process(
                "fixture-C runtime reported NotStarted after recording an OS spawn".into(),
            ));
        }
        let failure_class = match cause {
            FixtureCPreSpawnCause::CargoIdentity => FixtureCFailureClass::NotStartedCargoIdentity,
            FixtureCPreSpawnCause::Preflight => FixtureCFailureClass::NotStartedPreflight,
        };
        return publish_not_started_invalid(
            runtime,
            &initial,
            c_launch_state,
            &a,
            Some(&b),
            Some(&inputs),
            failure_class,
        );
    }
    if !host_spawned || c_launch_state != CLaunchState::Started {
        return Err(GateRunError::Process(
            "fixture-C runtime returned a Started outcome without recording OS spawn".into(),
        ));
    }

    let receipts_directory = initial.root.join(&inputs.scratch.receipts);
    let receipt_collection = collect_docker_receipts(&receipts_directory);
    let cleanup = clean_owned_containers_with_control(
        &inputs.ownership_value,
        &receipt_collection.valid_cidfile_ids,
        |control| runtime.docker_control(&inputs.docker, control),
    )?;
    // Cleanup proof is the final C lifecycle transition.  An interruption
    // remains a typed INVALID result only after this transition succeeds.
    if c_launch_state != CLaunchState::Started {
        return Err(GateRunError::Process(
            "fixture-C cleanup ran without a started host launch".into(),
        ));
    }
    if launch_outcome.host_reap() != HostProcessReap::Proven {
        // Receipt collection and union Docker cleanup above are still
        // mandatory after every Started call.  They cannot, however, prove
        // that an errored host process group is fully reaped.
        return Err(GateRunError::Process(
            "fixture-C host process reaping is unproven after launch failure".into(),
        ));
    }
    c_launch_state = CLaunchState::Cleaned;
    if c_launch_state != CLaunchState::Cleaned {
        return Err(GateRunError::Process(
            "fixture-C host launch did not reach the cleaned state".into(),
        ));
    }
    require_synthetic_groups_reaped(&a, &b)?;
    let child = launch_outcome.into_process_result();

    let c_was_interrupted = interrupted.load(std::sync::atomic::Ordering::SeqCst);
    let mut c_failure_class = match &child {
        Err(_) => FixtureCFailureClass::ChildEvidenceInvalid,
        Ok(output) if output.timed_out && output.required_sigkill => {
            FixtureCFailureClass::ChildTimeoutForced
        }
        Ok(output) if output.timed_out => FixtureCFailureClass::ChildTimeout,
        Ok(output) if (output.interrupted || c_was_interrupted) && output.required_sigkill => {
            FixtureCFailureClass::ChildInterruptedForced
        }
        Ok(output) if output.interrupted || c_was_interrupted => {
            FixtureCFailureClass::ChildInterrupted
        }
        Ok(output) if output.required_sigkill => FixtureCFailureClass::ChildForcedTermination,
        Ok(_) => FixtureCFailureClass::None,
    };
    let (mut c, child_succeeded) = if c_was_interrupted {
        (
            invalid_fixture_c("fixture-C host execution was interrupted after cleanup"),
            false,
        )
    } else {
        match child {
            Ok(output)
                if !output.timed_out && !output.interrupted && !output.required_sigkill => {
                let child_succeeded = output.success;
                let c = match fs::read_to_string(initial.root.join(&inputs.scratch.compact_evidence)) {
                    Ok(text) => parse_fixture_c_evidence(&text, &initial.commit, child_succeeded),
                    Err(error) => invalid_fixture_c(format!(
                        "fixture-C compact evidence is unavailable after child exit: {error}"
                    )),
                };
                (c, child_succeeded)
            }
            Ok(output) => (
                invalid_fixture_c(format!(
                    "fixture-C child did not complete normally (success={}, timed_out={}, interrupted={}, required_sigkill={})",
                    output.success, output.timed_out, output.interrupted, output.required_sigkill
                )),
                false,
            ),
            Err(error) => (
                invalid_fixture_c(format!("fixture-C child process is unavailable: {error}")),
                false,
            ),
        }
    };
    let expectation = if c.scalar_phases_complete {
        ReceiptExpectation::CompleteScalarComparison
    } else {
        ReceiptExpectation::EarlyExit
    };
    let receipt_outcome =
        classify_docker_receipts(&receipts_directory, expectation, child_succeeded);
    if !receipt_outcome.valid {
        c = invalid_fixture_c(format!(
            "fixture-C Docker receipts are invalid: {}",
            receipt_outcome.diagnostics.join("; ")
        ));
        if c_failure_class == FixtureCFailureClass::None {
            c_failure_class = FixtureCFailureClass::ChildEvidenceInvalid;
        }
    }
    if c_failure_class == FixtureCFailureClass::None
        && c.completeness == Completeness::Invalid
        && c.verdict == FixtureVerdict::Invalid
    {
        c_failure_class = if c.portable_report.is_empty() {
            FixtureCFailureClass::ChildEvidenceInvalid
        } else {
            FixtureCFailureClass::ChildReportedInvalid
        };
    }
    let docker = DockerEvidenceSummary {
        receipts_valid: receipt_outcome.valid,
        attempt_count: receipt_outcome.attempt_count,
        completion_count: receipt_outcome.completion_count,
        cidfile_count: receipt_outcome.cidfile_count,
        owned_container_count: cleanup.proof.owned_container_count,
        cleanup_required: cleanup.proof.cleanup_required,
        all_recorded_ids_absent: cleanup.proof.all_recorded_ids_absent,
        label_set_empty: cleanup.proof.label_set_empty,
    };
    let mut observed = receipt_collection.valid_cidfile_ids;
    observed.extend(cleanup.observed_container_ids);
    let publication = publication_context(&inputs.scratch, Some(&inputs.attempt_token), observed);
    render_validate_and_publish(
        runtime,
        &initial,
        &a.result,
        &b.result,
        &c,
        c_failure_class,
        &docker,
        &publication,
    )
}

#[cfg_attr(not(test), allow(dead_code))]
fn run_week_one_gate_with_runtime<R: Runtime>(
    runtime: &R,
    request: RunRequest,
) -> Result<RunCompletion, GateRunError> {
    let interrupted = AtomicBool::new(false);
    run_week_one_gate_with_interruption(runtime, request, &interrupted)
}

fn run_week_one_gate(request: RunRequest) -> Result<RunCompletion, GateRunError> {
    let interrupted = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    {
        for signal in INTERRUPTION_SIGNALS {
            signal_hook::flag::register(signal, Arc::clone(&interrupted)).map_err(|error| {
                GateRunError::Process(format!("could not install interruption handler: {error}"))
            })?;
        }
    }
    run_week_one_gate_with_interruption(&SystemRuntime, request, &interrupted)
}

fn cli_result_lines(
    result: Result<RunCompletion, GateRunError>,
) -> (GateDecision, Option<&'static str>, Option<&'static str>) {
    match result {
        Ok(RunCompletion {
            decision: GateDecision::Go,
            ..
        }) => (
            GateDecision::Go,
            Some("PowerScope week-one gate decision: GO"),
            None,
        ),
        Ok(RunCompletion {
            decision: GateDecision::Kill,
            ..
        }) => (
            GateDecision::Kill,
            Some("PowerScope week-one gate decision: KILL"),
            None,
        ),
        Ok(RunCompletion {
            decision: GateDecision::Invalid,
            ..
        })
        | Err(_) => (
            GateDecision::Invalid,
            None,
            Some("PowerScope week-one gate: INVALID"),
        ),
    }
}

fn main() {
    let arguments = skip_program_name(env::args_os());
    let (decision, stdout, stderr) =
        cli_result_lines(parse_cli(&arguments).and_then(run_week_one_gate));
    if let Some(stdout) = stdout {
        println!("{stdout}");
    }
    if let Some(stderr) = stderr {
        eprintln!("{stderr}");
    }
    process::exit(exit_code(decision));
}

#[cfg(test)]
use droop::{
    gate::{FixtureComparison, ReferenceMetric},
    week_one_gate::reproduce_frozen_reference,
};

#[cfg(test)]
fn assert_exact_source_reproduction_before_reference_conversion(
    fresh: &[NgspiceMetric],
    frozen: &[FrozenAbMetric],
) {
    reproduce_frozen_reference(fresh, frozen)
        .expect("fresh minimum-volts and peak-seconds values reproduce frozen decimals");
    assert_eq!(fresh.len(), frozen.len());
    for (fresh, frozen) in fresh.iter().zip(frozen) {
        assert_eq!(fresh.node, frozen.node);
        assert_eq!(fresh.minimum_volts, frozen.minimum_volts);
        assert_eq!(fresh.peak_seconds, frozen.peak_seconds);
    }
}

#[cfg(test)]
fn assert_reference_metrics_are_converted_from_fresh(
    fresh: &[NgspiceMetric],
    comparison: &FixtureComparison,
) {
    let expected = fresh
        .iter()
        .map(|metric| {
            ReferenceMetric::new(
                metric.node.clone(),
                metric.minimum_volts,
                1.8 - metric.minimum_volts,
                metric.peak_seconds * 1e12,
            )
        })
        .collect::<Vec<_>>();
    let actual = comparison
        .rows
        .iter()
        .map(|row| row.reference.clone())
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
}

#[cfg(test)]
#[test]
#[ignore = "requires Homebrew ngspice 47, native arm64, built with KLU"]
fn live_day5_ab_reproduces_all_frozen_rows_and_comparisons() {
    let request = RunRequest {
        run_label: "live-ab-check".into(),
        output_prefix: PathBuf::from("docs/benchmarks/results/live-ab-check-unused"),
    };
    let preflight = initial_preflight(&request).expect("pinned live preflight passes");
    let interrupted = AtomicBool::new(false);
    let runtime = SystemRuntime;
    let a = run_synthetic_fixture(&runtime, &preflight, SyntheticFixture::A, &interrupted)
        .expect("live fixture A completes");
    let b = run_synthetic_fixture(&runtime, &preflight, SyntheticFixture::B, &interrupted)
        .expect("live fixture B completes");
    let a_comparison = a.result.comparison.as_ref().expect("A comparison exists");
    let b_comparison = b.result.comparison.as_ref().expect("B comparison exists");

    assert_eq!((a.fresh.len(), b.fresh.len()), (1, 100));
    assert_eq!(
        (
            a.fresh.len(),
            a_comparison.rows.len(),
            a_comparison.gated_count(),
        ),
        (1, 1, 1)
    );
    assert_eq!(
        (
            b.fresh.len(),
            b_comparison.rows.len(),
            b_comparison.gated_count(),
        ),
        (100, 100, 49)
    );
    assert!(a_comparison.passes(), "A comparison passes every gated row");
    assert!(b_comparison.passes(), "B comparison passes every gated row");

    let frozen_text = fs::read_to_string(preflight.root.join("fixtures/gate-reference.txt"))
        .expect("frozen gate reference is readable");
    let frozen = parse_frozen_ab_references(&frozen_text)
        .expect("frozen A/B decimal source values are valid");
    assert_exact_source_reproduction_before_reference_conversion(&a.fresh, &frozen.a);
    assert_exact_source_reproduction_before_reference_conversion(&b.fresh, &frozen.b);
    assert_eq!(
        a.reproduced_decimal_fields + b.reproduced_decimal_fields,
        202
    );
    assert_eq!(
        a.result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Pass
    );
    assert_eq!(
        b.result.fresh_frozen_reproduction,
        FreshFrozenReproduction::Pass
    );

    assert_reference_metrics_are_converted_from_fresh(&a.fresh, a_comparison);
    assert_reference_metrics_are_converted_from_fresh(&b.fresh, b_comparison);
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        collections::VecDeque,
        ffi::OsString,
        fs,
        io::{self, Cursor, Read},
        path::{Path, PathBuf},
        process::Command,
        sync::{
            atomic::{AtomicBool, AtomicU64, Ordering},
            Arc,
        },
        time::{SystemTime, UNIX_EPOCH},
    };

    #[cfg(unix)]
    use std::os::unix::fs::{symlink, PermissionsExt};

    use droop::week_one_gate::{
        parse_frozen_ab_references, publish_report_set, validate_portable_reports, Completeness,
        DockerControl, FixtureCFailureClass, FixtureCLaunchMetadata, FixtureCLaunchRequest,
        FixtureVerdict, FreshFrozenReproduction, GateDecision, GateRunError, PortabilityContext,
        ProcessOutput, ReportSet, SyntheticFixture, SyntheticResult, NGSPICE_TIMEOUT,
    };

    use super::{
        exit_code, fixture_c_child_path, fixture_c_launch_outcome, initial_preflight_with_context,
        parse_cli, resolve_fixture_c_inputs, run_week_one_gate_with_interruption,
        run_week_one_gate_with_runtime, skip_program_name, verify_source_identity,
        FixtureCExecutionOutcome, FixtureCLaunchOutcome, FixtureCPreSpawnCause, HostProcessReap,
        PreflightContext, Runtime,
    };

    static PREFLIGHT_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    const VALID_NGSPICE_47_BANNER: &str = "******\n** ngspice-47 : Circuit level simulation program\n** Compiled with KLU Direct Linear Solver\n** The U. C. Berkeley CAD Group\n******";

    struct PreflightTestRepository {
        base: PathBuf,
        root: PathBuf,
        bin: PathBuf,
        formula_prefix: PathBuf,
    }

    impl Drop for PreflightTestRepository {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    impl PreflightTestRepository {
        fn new(ignore_scratch: bool) -> Self {
            let sequence = PREFLIGHT_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("the test clock is after the Unix epoch")
                .as_nanos();
            let base = std::env::temp_dir().join(format!(
                "powerscope-week-one-gate-preflight-{}-{nanos}-{sequence}",
                std::process::id(),
            ));
            let root = base.join("workspace");
            let bin = base.join("fake-bin");
            let formula_prefix = base.join("homebrew/ngspice-47");
            fs::create_dir_all(&root).expect("temporary workspace is created");
            fs::create_dir_all(&bin).expect("temporary fake-bin directory is created");
            fs::create_dir_all(formula_prefix.join("bin"))
                .expect("temporary formula directory is created");

            write_test_file(
                &root,
                "docs/superpowers/specs/2026-08-20-gate-contract.md",
                include_bytes!("../../docs/superpowers/specs/2026-08-20-gate-contract.md"),
            );
            write_test_file(
                &root,
                "fixtures/a_single_node.cir",
                include_bytes!("../../fixtures/a_single_node.cir"),
            );
            write_test_file(
                &root,
                "fixtures/b_mesh10x10.cir",
                include_bytes!("../../fixtures/b_mesh10x10.cir"),
            );
            write_test_file(
                &root,
                "fixtures/c_cpu/analyze.tcl",
                include_bytes!("../../fixtures/c_cpu/analyze.tcl"),
            );
            write_test_file(
                &root,
                "fixtures/gate-reference.txt",
                include_bytes!("../../fixtures/gate-reference.txt"),
            );
            write_test_file(&root, "docs/benchmarks/results/.gitkeep", b"");
            write_test_file(
                &root,
                ".gitignore",
                if ignore_scratch { b"/scratch\n" } else { b"" },
            );
            initialize_test_repository(&root);

            let repository = Self {
                base,
                root,
                bin,
                formula_prefix,
            };
            repository.install_valid_fake_tools();
            repository
        }

        fn install_valid_fake_tools(&self) {
            let formula_ngspice = self.formula_prefix.join("bin/ngspice");
            write_test_executable(
                &formula_ngspice,
                &fake_ngspice_script(VALID_NGSPICE_47_BANNER),
            );
            write_test_executable(
                &self.bin.join("git"),
                "#!/bin/sh\nexec /usr/bin/git \"$@\"\n",
            );
            write_test_executable(
                &self.bin.join("brew"),
                &format!(
                    "#!/bin/sh\ncase \"$1:$2:$3\" in\n  list:--versions:ngspice) printf '%s\\n' 'ngspice 47' ;;\n  --prefix:ngspice:) printf '%s\\n' {} ;;\n  *) exit 64 ;;\nesac\n",
                    shell_quote(&self.formula_prefix.display().to_string()),
                ),
            );
            write_test_executable(
                &self.bin.join("which"),
                &format!(
                    "#!/bin/sh\nprintf '%s\\n' {}\n",
                    shell_quote(&formula_ngspice.display().to_string()),
                ),
            );
            write_test_executable(
                &self.bin.join("file"),
                "#!/bin/sh\nprintf '%s\\n' 'Mach-O 64-bit executable arm64'\n",
            );
            write_test_executable(&self.bin.join("cargo"), "#!/bin/sh\nexit 0\n");
            write_test_executable(&self.bin.join("docker"), "#!/bin/sh\nexit 0\n");
        }

        fn context(&self) -> PreflightContext {
            PreflightContext {
                root: self.root.clone(),
                path: self.bin.clone().into_os_string(),
                cargo: None,
            }
        }

        fn request(&self) -> super::RunRequest {
            super::RunRequest {
                run_label: "safe-label_1.0".into(),
                output_prefix: PathBuf::from("docs/benchmarks/results/day5-safe"),
            }
        }

        fn initial(&self) -> super::InitialPreflight {
            initial_preflight_with_context(&self.request(), &self.context())
                .expect("the isolated repository passes all initial preflight checks")
        }

        fn commit_all(&self, message: &str) {
            run_test_git(&self.root, &["add", "--all"]);
            run_test_git(&self.root, &["commit", "-q", "-m", message]);
        }

        fn install_fixture_c_inventory(&self) {
            let source_root = Path::new(env!("CARGO_MANIFEST_DIR"));
            for relative in [
                "src/week_one_gate.rs",
                "src/bin/week_one_gate.rs",
                "tests/fixture_c_openroad.rs",
                "tools/openroad",
                "tools/day5/docker",
            ] {
                let source = source_root.join(relative);
                let destination = self.root.join(relative);
                fs::create_dir_all(
                    destination
                        .parent()
                        .expect("fixture-C inventory file has a parent"),
                )
                .expect("fixture-C inventory parent is created");
                fs::copy(&source, &destination).expect("fixture-C inventory source is copied");
                #[cfg(unix)]
                {
                    let mut permissions = fs::metadata(&source)
                        .expect("fixture-C inventory source metadata is readable")
                        .permissions();
                    if relative == "tools/day5/docker" {
                        permissions.set_mode(0o755);
                    }
                    fs::set_permissions(&destination, permissions)
                        .expect("fixture-C inventory permissions are copied");
                }
            }
            self.commit_all("add fixture-C launch inventory");
        }
    }

    fn shell_quote(value: &str) -> String {
        format!("'{}'", value.replace('\'', "'\\\"'\\\"'"))
    }

    fn fake_ngspice_script(banner: &str) -> String {
        let mut script = String::from("#!/bin/sh\n");
        for line in banner.lines() {
            script.push_str(&format!("printf '%s\\n' {}\n", shell_quote(line)));
        }
        script
    }

    fn write_test_file(root: &Path, relative: &str, bytes: &[u8]) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("test file has a parent"))
            .expect("test file parent is created");
        fs::write(path, bytes).expect("test file is written");
    }

    #[cfg(unix)]
    fn write_test_executable(path: &Path, text: &str) {
        fs::write(path, text).expect("fake executable is written");
        let mut permissions = fs::metadata(path)
            .expect("fake executable metadata is readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("fake executable is marked executable");
    }

    #[cfg(not(unix))]
    fn write_test_executable(path: &Path, text: &str) {
        fs::write(path, text).expect("fake executable is written");
    }

    fn run_test_git(root: &Path, arguments: &[&str]) {
        let output = Command::new("/usr/bin/git")
            .args(arguments)
            .current_dir(root)
            .output()
            .expect("test git command starts");
        assert!(
            output.status.success(),
            "test git command {:?} failed: {}",
            arguments,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn initialize_test_repository(root: &Path) {
        run_test_git(root, &["init", "-q"]);
        run_test_git(
            root,
            &["config", "user.email", "droop-test@example.invalid"],
        );
        run_test_git(root, &["config", "user.name", "Droop test"]);
        run_test_git(root, &["add", "--all"]);
        run_test_git(root, &["commit", "-q", "-m", "initial frozen source"]);
    }

    fn normal_process_output(stdout: impl Into<Vec<u8>>) -> ProcessOutput {
        ProcessOutput {
            success: true,
            stdout: stdout.into(),
            stderr: Vec::new(),
            timed_out: false,
            interrupted: false,
            required_sigkill: false,
        }
    }

    fn synthetic_stdout_from_frozen(fixture: SyntheticFixture) -> String {
        let references =
            parse_frozen_ab_references(include_str!("../../fixtures/gate-reference.txt"))
                .expect("the checked-in frozen A/B reference parses");
        let rows = match fixture {
            SyntheticFixture::A => references.a,
            SyntheticFixture::B => references.b,
        };
        rows.iter()
            .map(|row| {
                let measurement = match fixture {
                    SyntheticFixture::A => "vmin".to_owned(),
                    SyntheticFixture::B => format!(
                        "vmin_{}",
                        row.node
                            .strip_prefix('n')
                            .expect("fixture-B frozen nodes begin with n")
                    ),
                };
                format!(
                    "{measurement} = {} at= {}",
                    row.minimum_token, row.peak_token
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn complete_synthetic_result(
        fixture: SyntheticFixture,
        verdict: FixtureVerdict,
    ) -> SyntheticResult {
        SyntheticResult {
            fixture,
            completeness: Completeness::Complete,
            verdict,
            comparison: None,
            fresh_frozen_reproduction: FreshFrozenReproduction::Pass,
            reference_mismatches: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn replace_first(text: &str, before: &str, after: &str) -> String {
        let (prefix, suffix) = text
            .split_once(before)
            .expect("the reviewed fixture-C report contains the expected text");
        format!("{prefix}{after}{suffix}")
    }

    fn fixture_c_pass_report(commit: &str, raw: &str, compact: &str) -> String {
        let report = include_str!(
            "../../docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt"
        )
        .replace("03645e52a7a0fe91194df4e7dda515890ecb378b", commit);
        replace_first(
            &report,
            "POWERSCOPE_FIXTURE_C_RAW_DIR=scratch/fixture-c/final-1 POWERSCOPE_FIXTURE_C_EVIDENCE=docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt",
            &format!(
                "POWERSCOPE_FIXTURE_C_RAW_DIR={raw} POWERSCOPE_FIXTURE_C_EVIDENCE={compact}"
            ),
        )
    }

    fn fixture_c_failure_report(commit: &str, raw: &str, compact: &str) -> String {
        let report = fixture_c_pass_report(commit, raw, compact);
        let report = replace_first(&report, "# status=PASS", "# status=FAIL");
        let report = replace_first(&report, "# phase_gate=PASS", "# phase_gate=FAIL");
        let report = replace_first(&report, "# binding_gate=PASS\n", "# binding_gate=FAIL\n");
        let detailed = report
            .lines()
            .find(|line| {
                line.starts_with("# binding_gate=PASS ")
                    && line.contains("reference_drop_V=1.200000000e-3")
            })
            .expect("the approved fixture-C report has its detailed binding row");
        replace_first(
            &report,
            detailed,
            "# binding_gate=FAIL reference_drop_V=1.200000000e-3 powerscope_drop_V=1.170000000e-3 absolute_error_V=3.000000000e-5 percentage_error=2.500000000e0 tolerance_V=2.400000000e-5",
        )
    }

    fn fixture_c_producer_early_failure_report(commit: &str, raw: &str, compact: &str) -> String {
        format!(
            "# PowerScope fixture-C static cross-check\n\
# status=FAIL\n\
# failure_phase=container_identity\n\
# failure_code=CONTAINER_IDENTITY_EXTERNAL_OR_IO_FAILURE\n\
# failure_reason=could not inspect container identity\n\
# run_suffix=day5-safe-label_1.0\n\
# measured_commit_sha={commit}\n\
# exact_command=POWERSCOPE_FIXTURE_C_RAW_DIR={raw} POWERSCOPE_FIXTURE_C_EVIDENCE={compact} cargo test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture\n\
# input_hashes_gate_reference={}\n\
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
# faer_continuing_role=faer remains the existing MNA and transient solver dependency regardless of the fixture-C backend decision.\n",
            super::FROZEN_INPUT_HASHES[4].1,
        )
    }

    const ORCHESTRATION_RECEIPT_SLOTS: [(&str, &str, Option<&str>); 4] = [
        ("image-inspect", "image-inspect-v1", None),
        (
            "input-hash-run",
            "input-hash-run-v1",
            Some("1111111111111111111111111111111111111111111111111111111111111111"),
        ),
        (
            "openroad-version-run",
            "openroad-version-run-v1",
            Some("2222222222222222222222222222222222222222222222222222222222222222"),
        ),
        (
            "openroad-export-run",
            "openroad-export-run-v1",
            Some("3333333333333333333333333333333333333333333333333333333333333333"),
        ),
    ];

    fn write_orchestration_receipt(
        receipts: &Path,
        slot: usize,
        completed: bool,
        create_cidfile: bool,
    ) {
        let (kind, signature, id) = ORCHESTRATION_RECEIPT_SLOTS[slot - 1];
        let receipt_type = if completed { "completion" } else { "attempt" };
        let status = if completed { "SUCCESS" } else { "FORWARDED" };
        let cidfile = id
            .map(|_| format!("slot-{slot}-{kind}/container-id"))
            .unwrap_or_else(|| "-".into());
        fs::write(
            receipts.join(format!("{receipt_type}-{slot}-{kind}.receipt")),
            format!(
                "powerscope-day5-docker-receipt-v1\ntype={receipt_type}\nkind={kind}\nslot={slot}\nsignature={signature}\ncidfile={cidfile}\nstatus={status}\n"
            ),
        )
        .expect("the fake fixture-C receipt is written");
        if create_cidfile {
            let path = receipts.join(&cidfile);
            fs::create_dir_all(path.parent().expect("cidfile has a slot parent"))
                .expect("the fake fixture-C cidfile namespace is created");
            fs::write(
                path,
                format!("{}\n", id.expect("run slot has a fake container ID")),
            )
            .expect("the fake fixture-C cidfile is written");
        }
    }

    fn write_complete_orchestration_receipts(receipts: &Path) {
        for slot in 1..=ORCHESTRATION_RECEIPT_SLOTS.len() {
            write_orchestration_receipt(
                receipts,
                slot,
                false,
                ORCHESTRATION_RECEIPT_SLOTS[slot - 1].2.is_some(),
            );
            write_orchestration_receipt(receipts, slot, true, false);
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FixtureCMode {
        Pass,
        Fail,
        ProducerEarlyFail,
        MalformedEvidence,
        InconsistentEvidence,
        StatusInconsistentEvidence,
        EarlyExit,
        MalformedReceipts,
        TimeoutForced,
        Timeout,
        InterruptedForced,
        Interrupted,
        Forced,
        RunnerInterruptedForced,
        LaunchErrorProven,
        LaunchErrorUnproven,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ReceiptPrelaunchHazard {
        None,
        OccupiedLeaf,
        UnsafePermissions,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CargoLaunchMutation {
        Removal,
        Retarget,
        NonExecutable,
        ExecutableMetadataOnly,
        RecreateSameTargetSymlink,
    }

    impl CargoLaunchMutation {
        const ALL: [Self; 5] = [
            Self::Removal,
            Self::Retarget,
            Self::NonExecutable,
            Self::ExecutableMetadataOnly,
            Self::RecreateSameTargetSymlink,
        ];
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PreSpawnFailureMode {
        Interruption,
        SpawnFailure,
        RequestValidation,
    }

    impl PreSpawnFailureMode {
        const ALL: [Self; 3] = [
            Self::Interruption,
            Self::SpawnFailure,
            Self::RequestValidation,
        ];
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum PostFailureLabelObservation {
        Empty,
        QueryFailure,
        NonemptyMatch,
        Malformed,
        Abnormal,
    }

    struct OrchestrationRuntime {
        initial: RefCell<Option<super::InitialPreflight>>,
        root: PathBuf,
        commit: String,
        ngspice: PathBuf,
        original_path: OsString,
        calls: RefCell<Vec<String>>,
        synthetic_outputs: RefCell<VecDeque<Result<ProcessOutput, GateRunError>>>,
        synthetic_results: RefCell<VecDeque<SyntheticResult>>,
        random_values: RefCell<VecDeque<Result<Vec<u8>, GateRunError>>>,
        source_results: RefCell<VecDeque<Result<(), GateRunError>>>,
        fixture_c_mode: FixtureCMode,
        preexisting_ownership: bool,
        prelaunch_label_query_failure: bool,
        receipt_prelaunch_hazard: ReceiptPrelaunchHazard,
        cargo_launch_mutation: Option<CargoLaunchMutation>,
        pre_spawn_failure: Option<PreSpawnFailureMode>,
        post_failure_label_observation: PostFailureLabelObservation,
        cargo_path: PathBuf,
        cleanup_unprovable: bool,
        label_queries: Cell<usize>,
        process_count: Cell<usize>,
        interrupt_after_process: Option<usize>,
        interrupt_during_fixture_c: bool,
        launches: RefCell<Vec<FixtureCLaunchMetadata>>,
        labels: RefCell<Vec<String>>,
        portability_failure: Option<GateRunError>,
        target_failure: Option<GateRunError>,
        publication_failure: Option<GateRunError>,
        published_reports: RefCell<Vec<ReportSet>>,
    }

    impl OrchestrationRuntime {
        fn new(repository: &PreflightTestRepository) -> Self {
            repository.install_fixture_c_inventory();
            let initial = repository.initial();
            Self {
                root: initial.root.clone(),
                commit: initial.commit.clone(),
                ngspice: initial.ngspice.executable.clone(),
                original_path: initial.original_path.clone(),
                initial: RefCell::new(Some(initial)),
                calls: RefCell::new(Vec::new()),
                synthetic_outputs: RefCell::new(VecDeque::from([
                    Ok(normal_process_output(synthetic_stdout_from_frozen(
                        SyntheticFixture::A,
                    ))),
                    Ok(normal_process_output(synthetic_stdout_from_frozen(
                        SyntheticFixture::B,
                    ))),
                ])),
                synthetic_results: RefCell::new(VecDeque::from([
                    complete_synthetic_result(SyntheticFixture::A, FixtureVerdict::Pass),
                    complete_synthetic_result(SyntheticFixture::B, FixtureVerdict::Pass),
                ])),
                random_values: RefCell::new(VecDeque::from([Ok((0_u8..16).collect::<Vec<_>>())])),
                source_results: RefCell::new(VecDeque::from([Ok(()), Ok(())])),
                fixture_c_mode: FixtureCMode::Pass,
                preexisting_ownership: false,
                prelaunch_label_query_failure: false,
                receipt_prelaunch_hazard: ReceiptPrelaunchHazard::None,
                cargo_launch_mutation: None,
                pre_spawn_failure: None,
                post_failure_label_observation: PostFailureLabelObservation::Empty,
                cargo_path: repository.bin.join("cargo"),
                cleanup_unprovable: false,
                label_queries: Cell::new(0),
                process_count: Cell::new(0),
                interrupt_after_process: None,
                interrupt_during_fixture_c: false,
                launches: RefCell::new(Vec::new()),
                labels: RefCell::new(Vec::new()),
                portability_failure: None,
                target_failure: None,
                publication_failure: None,
                published_reports: RefCell::new(Vec::new()),
            }
        }

        fn scratch_paths(&self) -> (PathBuf, PathBuf, PathBuf) {
            let base = self.root.join("scratch/fixture-c/day5-safe-label_1.0");
            (
                PathBuf::from(format!("{}-raw", base.display())),
                PathBuf::from(format!("{}-c.txt", base.display())),
                PathBuf::from(format!("{}-docker", base.display())),
            )
        }

        fn relative_fixture_c_paths(&self) -> (String, String) {
            let (raw, compact, _) = self.scratch_paths();
            (
                raw.strip_prefix(&self.root)
                    .expect("fake raw path remains workspace-relative")
                    .to_string_lossy()
                    .into_owned(),
                compact
                    .strip_prefix(&self.root)
                    .expect("fake compact path remains workspace-relative")
                    .to_string_lossy()
                    .into_owned(),
            )
        }

        fn run(
            &self,
            repository: &PreflightTestRepository,
        ) -> Result<super::RunCompletion, GateRunError> {
            run_week_one_gate_with_runtime(self, repository.request())
        }

        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }

        #[cfg(unix)]
        fn configure_cargo_launch_mutation(
            &mut self,
            mutation: CargoLaunchMutation,
            child_marker: &Path,
        ) {
            let child_script = format!(
                "#!/bin/sh\nprintf 'child\\n' >> {}\n",
                shell_quote(&child_marker.display().to_string())
            );
            let target_one = self.root.join("cargo-mutation-target-one");
            let target_two = self.root.join("cargo-mutation-target-two");
            match mutation {
                CargoLaunchMutation::Retarget | CargoLaunchMutation::RecreateSameTargetSymlink => {
                    write_test_executable(&target_one, &child_script);
                    write_test_executable(&target_two, &child_script);
                    fs::remove_file(&self.cargo_path)
                        .expect("ordinary fake Cargo is removed before symlink snapshotting");
                    symlink(&target_one, &self.cargo_path)
                        .expect("initial fake Cargo symlink is installed");
                }
                CargoLaunchMutation::Removal
                | CargoLaunchMutation::NonExecutable
                | CargoLaunchMutation::ExecutableMetadataOnly => {
                    write_test_executable(&self.cargo_path, &child_script);
                }
            }
            self.cargo_launch_mutation = Some(mutation);
        }

        #[cfg(unix)]
        fn configure_pre_spawn_failure(&mut self, mode: PreSpawnFailureMode, child_marker: &Path) {
            let marker = shell_quote(&child_marker.display().to_string());
            let script = if mode == PreSpawnFailureMode::SpawnFailure {
                format!("#!/powerscope-missing-interpreter\nprintf 'child\\n' >> {marker}\n")
            } else {
                format!("#!/bin/sh\nprintf 'child\\n' >> {marker}\n")
            };
            write_test_executable(&self.cargo_path, &script);
            self.pre_spawn_failure = Some(mode);
        }
    }

    impl Runtime for OrchestrationRuntime {
        fn initial_preflight(
            &self,
            _request: &super::RunRequest,
        ) -> Result<super::InitialPreflight, GateRunError> {
            self.calls.borrow_mut().push("initial-preflight".into());
            self.initial
                .borrow_mut()
                .take()
                .ok_or_else(|| GateRunError::Preflight("fake initial preflight was reused".into()))
        }

        fn verify_source_identity(
            &self,
            _initial: &super::InitialPreflight,
        ) -> Result<(), GateRunError> {
            let check = self.source_results.borrow().len();
            self.calls
                .borrow_mut()
                .push(format!("source-identity-{check}"));
            self.source_results
                .borrow_mut()
                .pop_front()
                .unwrap_or(Ok(()))
        }

        fn run_process(
            &self,
            command: &Path,
            arguments: &[OsString],
            cwd: &Path,
            environment: &[(OsString, OsString)],
            timeout: std::time::Duration,
            interrupted: &std::sync::atomic::AtomicBool,
        ) -> Result<ProcessOutput, GateRunError> {
            let index = self.process_count.get();
            self.process_count.set(index + 1);
            let (fixture, netlist) = match index {
                0 => (SyntheticFixture::A, "fixtures/a_single_node.cir"),
                1 => (SyntheticFixture::B, "fixtures/b_mesh10x10.cir"),
                _ => panic!("the gate may only launch the reviewed A and B ngspice children"),
            };
            assert_eq!(command, self.ngspice);
            assert_eq!(arguments, &[OsString::from("-b"), OsString::from(netlist)]);
            assert_eq!(cwd, self.root);
            assert_eq!(
                environment,
                &[(OsString::from("PATH"), self.original_path.clone())]
            );
            assert_eq!(timeout, NGSPICE_TIMEOUT);
            self.calls
                .borrow_mut()
                .push(format!("synthetic-{fixture:?}"));
            if self.interrupt_after_process == Some(index + 1) {
                interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            self.synthetic_outputs
                .borrow_mut()
                .pop_front()
                .expect("the fake runtime has an A/B process result")
        }

        fn evaluate_synthetic(
            &self,
            fixture: SyntheticFixture,
            _netlist: &str,
            fresh: &[droop::week_one_gate::NgspiceMetric],
            frozen: &[droop::week_one_gate::FrozenAbMetric],
        ) -> SyntheticResult {
            let expected_rows = match fixture {
                SyntheticFixture::A => 1,
                SyntheticFixture::B => 100,
            };
            assert_eq!(fresh.len(), expected_rows);
            assert_eq!(frozen.len(), expected_rows);
            self.calls
                .borrow_mut()
                .push(format!("synthetic-compare-{fixture:?}"));
            let result = self
                .synthetic_results
                .borrow_mut()
                .pop_front()
                .expect("the fake runtime has an A/B comparison result");
            assert_eq!(result.fixture, fixture);
            result
        }

        fn random_bytes(&self, length: usize) -> Result<Vec<u8>, GateRunError> {
            assert_eq!(length, 16);
            self.calls.borrow_mut().push("random-16".into());
            self.random_values
                .borrow_mut()
                .pop_front()
                .expect("the fake runtime has one random result")
        }

        fn docker_control(
            &self,
            _docker: &droop::week_one_gate::ResolvedDocker,
            control: DockerControl<'_>,
        ) -> Result<ProcessOutput, GateRunError> {
            match control {
                DockerControl::ListByLabel(label) => {
                    let query = self.label_queries.get() + 1;
                    self.label_queries.set(query);
                    self.labels.borrow_mut().push(label.to_owned());
                    self.calls
                        .borrow_mut()
                        .push(format!("docker-list-label-{query}"));
                    if self.prelaunch_label_query_failure && query == 1 {
                        return Err(GateRunError::Evidence(
                            "planned first ownership query failure".into(),
                        ));
                    }
                    if self.preexisting_ownership && query == 1 {
                        return Ok(normal_process_output(
                            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
                        ));
                    }
                    if (self.cargo_launch_mutation.is_some() || self.pre_spawn_failure.is_some())
                        && query == 2
                    {
                        match self.post_failure_label_observation {
                            PostFailureLabelObservation::Empty => {}
                            PostFailureLabelObservation::QueryFailure => {
                                return Err(GateRunError::Evidence(
                                    "planned post-failure ownership query failure".into(),
                                ));
                            }
                            PostFailureLabelObservation::NonemptyMatch => {
                                return Ok(normal_process_output(
                                    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
                                ));
                            }
                            PostFailureLabelObservation::Malformed => {
                                return Ok(normal_process_output("not-a-container-id\n"));
                            }
                            PostFailureLabelObservation::Abnormal => {
                                return Ok(ProcessOutput {
                                    success: true,
                                    stdout: Vec::new(),
                                    stderr: Vec::new(),
                                    timed_out: true,
                                    interrupted: false,
                                    required_sigkill: false,
                                });
                            }
                        }
                    }
                    if query == 1 {
                        let (_, _, receipts) = self.scratch_paths();
                        match self.receipt_prelaunch_hazard {
                            ReceiptPrelaunchHazard::None => {}
                            ReceiptPrelaunchHazard::OccupiedLeaf => {
                                fs::create_dir_all(
                                    receipts.parent().expect("receipt leaf has a parent"),
                                )
                                .expect("the fake scratch parent is created");
                                fs::write(&receipts, b"occupied receipt leaf\n")
                                    .expect("the fake occupied receipt leaf is written");
                            }
                            ReceiptPrelaunchHazard::UnsafePermissions => {
                                fs::create_dir_all(&receipts)
                                    .expect("the fake unsafe receipt directory is created");
                                #[cfg(unix)]
                                {
                                    let mut permissions = fs::metadata(&receipts)
                                        .expect("the fake unsafe receipt directory is readable")
                                        .permissions();
                                    permissions.set_mode(0o755);
                                    fs::set_permissions(&receipts, permissions)
                                        .expect("the fake unsafe receipt directory is widened");
                                }
                            }
                        }
                    }
                    if self.cleanup_unprovable && query >= 2 {
                        return Err(GateRunError::Evidence(
                            "planned cleanup label query failure".into(),
                        ));
                    }
                    Ok(normal_process_output(Vec::new()))
                }
                DockerControl::InspectOwnership(_) => {
                    self.calls
                        .borrow_mut()
                        .push("docker-inspect-ownership".into());
                    Ok(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: b"not found".to_vec(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                DockerControl::InspectAbsent(_) => {
                    self.calls.borrow_mut().push("docker-inspect-absent".into());
                    Ok(normal_process_output(Vec::new()))
                }
                DockerControl::Stop(_) => {
                    self.calls.borrow_mut().push("docker-stop".into());
                    Ok(normal_process_output(Vec::new()))
                }
                DockerControl::Kill(_) => {
                    self.calls.borrow_mut().push("docker-kill".into());
                    Ok(normal_process_output(Vec::new()))
                }
                DockerControl::Remove(_) => {
                    self.calls.borrow_mut().push("docker-remove".into());
                    Ok(normal_process_output(Vec::new()))
                }
            }
        }

        fn launch_fixture_c(
            &self,
            request: FixtureCLaunchRequest,
            interrupted: &std::sync::atomic::AtomicBool,
            before_spawn: &mut dyn FnMut(),
        ) -> FixtureCLaunchOutcome {
            if let Some(mode) = self.pre_spawn_failure {
                self.calls
                    .borrow_mut()
                    .push(format!("fixture-c-pre-spawn-{mode:?}"));
                if mode == PreSpawnFailureMode::RequestValidation {
                    return fixture_c_launch_outcome(FixtureCExecutionOutcome::NotStarted {
                        cause: FixtureCPreSpawnCause::Preflight,
                        error: GateRunError::Preflight(
                            "planned fixed-request validation failure".into(),
                        ),
                    });
                }
                if mode == PreSpawnFailureMode::Interruption {
                    interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                return fixture_c_launch_outcome(request.execute_system(interrupted, before_spawn));
            }
            if let Some(mutation) = self.cargo_launch_mutation {
                self.calls
                    .borrow_mut()
                    .push("fixture-c-launch-boundary".into());
                #[cfg(unix)]
                match mutation {
                    CargoLaunchMutation::Removal => {
                        fs::remove_file(&self.cargo_path)
                            .expect("fake Cargo is removed at the launch boundary");
                    }
                    CargoLaunchMutation::Retarget => {
                        fs::remove_file(&self.cargo_path)
                            .expect("fake Cargo symlink is removed for retargeting");
                        symlink(
                            self.root.join("cargo-mutation-target-two"),
                            &self.cargo_path,
                        )
                        .expect("fake Cargo symlink is retargeted");
                    }
                    CargoLaunchMutation::NonExecutable => {
                        let mut permissions = fs::metadata(&self.cargo_path)
                            .expect("fake Cargo metadata is readable at the launch boundary")
                            .permissions();
                        permissions.set_mode(0o644);
                        fs::set_permissions(&self.cargo_path, permissions)
                            .expect("fake Cargo becomes non-executable at the launch boundary");
                    }
                    CargoLaunchMutation::ExecutableMetadataOnly => {
                        let mut permissions = fs::metadata(&self.cargo_path)
                            .expect("fake Cargo metadata is readable at the launch boundary")
                            .permissions();
                        permissions.set_mode(0o700);
                        fs::set_permissions(&self.cargo_path, permissions)
                            .expect("fake Cargo metadata changes at the launch boundary");
                    }
                    CargoLaunchMutation::RecreateSameTargetSymlink => {
                        fs::remove_file(&self.cargo_path)
                            .expect("fake Cargo symlink is deleted at the launch boundary");
                        symlink(
                            self.root.join("cargo-mutation-target-one"),
                            &self.cargo_path,
                        )
                        .expect("fake Cargo symlink is recreated with its original target");
                    }
                }
                return fixture_c_launch_outcome(request.execute_system(interrupted, before_spawn));
            }
            let metadata = request.metadata();
            assert_eq!(
                metadata.cargo_arguments,
                [
                    "test",
                    "--release",
                    "--test",
                    "fixture_c_openroad",
                    "fixture_c_static_gate",
                    "--",
                    "--ignored",
                    "--exact",
                    "--nocapture",
                ]
                .into_iter()
                .map(OsString::from)
                .collect::<Vec<_>>(),
            );
            assert_eq!(
                metadata.environment_names,
                [
                    "POWERSCOPE_FIXTURE_C_RAW_DIR",
                    "POWERSCOPE_FIXTURE_C_EVIDENCE",
                    "POWERSCOPE_DAY5_DOCKER_LABEL",
                    "POWERSCOPE_DAY5_DOCKER_RECEIPTS",
                    "POWERSCOPE_REAL_DOCKER",
                    "PATH",
                ]
                .into_iter()
                .map(OsString::from)
                .collect::<Vec<_>>(),
            );
            assert_eq!(metadata.timeout, std::time::Duration::from_secs(45 * 60));
            let (raw, compact, receipts) = self.scratch_paths();
            assert!(receipts.is_dir(), "receipt directory exists at C launch");
            #[cfg(unix)]
            assert_eq!(
                fs::metadata(&receipts)
                    .expect("receipt metadata is readable")
                    .permissions()
                    .mode()
                    & 0o777,
                0o700,
                "receipt directory is private at C launch"
            );
            assert!(
                !raw.exists(),
                "raw fixture-C leaf remains absent at C launch"
            );
            assert!(
                !compact.exists(),
                "compact evidence does not exist before the fixture-C child starts"
            );
            self.launches.borrow_mut().push(metadata);
            self.calls.borrow_mut().push("fixture-c-launch".into());
            before_spawn();
            if self.interrupt_during_fixture_c {
                interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            let (raw_relative, compact_relative) = self.relative_fixture_c_paths();
            match self.fixture_c_mode {
                FixtureCMode::Pass => {
                    fs::write(
                        &compact,
                        fixture_c_pass_report(&self.commit, &raw_relative, &compact_relative),
                    )
                    .expect("the fake fixture-C PASS report is written");
                    write_complete_orchestration_receipts(&receipts);
                    FixtureCLaunchOutcome::Completed(normal_process_output(Vec::new()))
                }
                FixtureCMode::Fail => {
                    fs::write(
                        &compact,
                        fixture_c_failure_report(&self.commit, &raw_relative, &compact_relative),
                    )
                    .expect("the fake fixture-C FAIL report is written");
                    write_complete_orchestration_receipts(&receipts);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::ProducerEarlyFail => {
                    fs::write(
                        &compact,
                        fixture_c_producer_early_failure_report(
                            &self.commit,
                            &raw_relative,
                            &compact_relative,
                        ),
                    )
                    .expect("the fake producer-shaped early FAIL report is written");
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::MalformedEvidence => {
                    fs::write(&compact, b"malformed fixture-C evidence\n")
                        .expect("the malformed fake fixture-C report is written");
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::InconsistentEvidence => {
                    let malformed = fixture_c_producer_early_failure_report(
                        &self.commit,
                        &raw_relative,
                        &compact_relative,
                    )
                    .replace(super::FROZEN_INPUT_HASHES[4].1, &"0".repeat(64));
                    fs::write(&compact, malformed)
                        .expect("the inconsistent fake fixture-C report is written");
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::StatusInconsistentEvidence => {
                    fs::write(
                        &compact,
                        fixture_c_producer_early_failure_report(
                            &self.commit,
                            &raw_relative,
                            &compact_relative,
                        ),
                    )
                    .expect("the status-inconsistent fake fixture-C report is written");
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(normal_process_output(Vec::new()))
                }
                FixtureCMode::EarlyExit => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::MalformedReceipts => {
                    fs::write(
                        &compact,
                        fixture_c_pass_report(&self.commit, &raw_relative, &compact_relative),
                    )
                    .expect("the fake fixture-C PASS report is written");
                    fs::write(
                        receipts.join("attempt-1-image-inspect.receipt"),
                        b"malformed\n",
                    )
                    .expect("the malformed fake receipt is written");
                    FixtureCLaunchOutcome::Completed(normal_process_output(Vec::new()))
                }
                FixtureCMode::TimeoutForced => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: true,
                        interrupted: false,
                        required_sigkill: true,
                    })
                }
                FixtureCMode::Timeout => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: true,
                        interrupted: false,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::InterruptedForced => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: true,
                        required_sigkill: true,
                    })
                }
                FixtureCMode::Interrupted => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: true,
                        required_sigkill: false,
                    })
                }
                FixtureCMode::Forced => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: true,
                    })
                }
                FixtureCMode::RunnerInterruptedForced => {
                    write_orchestration_receipt(&receipts, 1, false, false);
                    interrupted.store(true, std::sync::atomic::Ordering::SeqCst);
                    FixtureCLaunchOutcome::Completed(ProcessOutput {
                        success: false,
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        timed_out: false,
                        interrupted: false,
                        required_sigkill: true,
                    })
                }
                FixtureCMode::LaunchErrorProven => FixtureCLaunchOutcome::Failed {
                    error: GateRunError::Process("planned fixture-C host launch failure".into()),
                    host_reap: HostProcessReap::Proven,
                },
                FixtureCMode::LaunchErrorUnproven => FixtureCLaunchOutcome::Failed {
                    error: GateRunError::Process(
                        "planned escaped fixture-C descendant failure".into(),
                    ),
                    host_reap: HostProcessReap::Unproven,
                },
            }
        }

        fn check_report_targets_vacant(
            &self,
            _targets: &droop::week_one_gate::ReportTargets,
        ) -> Result<(), GateRunError> {
            self.calls.borrow_mut().push("target-vacancy".into());
            match &self.target_failure {
                Some(error) => Err(error.clone()),
                None => Ok(()),
            }
        }

        fn validate_portability(
            &self,
            reports: &ReportSet,
            context: &PortabilityContext<'_>,
        ) -> Result<(), GateRunError> {
            self.calls.borrow_mut().push("portability".into());
            match &self.portability_failure {
                Some(error) => Err(error.clone()),
                None => validate_portable_reports(reports, context),
            }
        }

        fn publish(
            &self,
            targets: &droop::week_one_gate::ReportTargets,
            reports: &ReportSet,
        ) -> Result<Vec<PathBuf>, GateRunError> {
            self.calls.borrow_mut().push("publish".into());
            if let Some(error) = &self.publication_failure {
                return Err(error.clone());
            }
            let published = publish_report_set(targets, reports)?;
            self.published_reports.borrow_mut().push(reports.clone());
            Ok(published)
        }
    }

    struct FailingRandom;

    impl Read for FailingRandom {
        fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("test random source failed"))
        }
    }

    #[test]
    fn preflight_initial_accepts_a_clean_frozen_workspace_with_injected_tools() {
        let repository = PreflightTestRepository::new(true);
        let context = repository.context();
        let initial = initial_preflight_with_context(&repository.request(), &context)
            .expect("a clean checked-in workspace with the pinned fake tools is accepted");
        let root = fs::canonicalize(&repository.root).expect("workspace canonicalizes");

        assert_eq!(initial.root, root);
        assert_eq!(initial.run_label, "safe-label_1.0");
        assert_eq!(initial.original_path, context.path);
        assert_eq!(
            initial.targets.a,
            initial.root.join("docs/benchmarks/results/day5-safe-a.txt")
        );
        assert_eq!(
            initial.ngspice.executable,
            fs::canonicalize(repository.formula_prefix.join("bin/ngspice"))
                .expect("fake formula executable canonicalizes")
        );
        assert_eq!(initial.ngspice.package_manager, "homebrew");
        assert_eq!(initial.ngspice.version, "47");
        assert_eq!(initial.ngspice.architecture, "arm64");
        assert_eq!(initial.ngspice.direct_solver, "KLU");
        assert_eq!(
            fixture_c_child_path(&initial),
            OsString::from(format!(
                "{}:{}",
                initial.root.join("tools/day5").display(),
                repository.bin.display()
            ))
        );
    }

    #[cfg(unix)]
    #[test]
    fn cargo_identity_launches_ordinary_and_rustup_shaped_children_at_the_exact_boundary() {
        for symlinked in [false, true] {
            let repository = PreflightTestRepository::new(true);
            let initial = repository.initial();
            let cargo = repository.bin.join("cargo");
            let rustup_proxy = repository.bin.join("fake-rustup");
            let marker = repository.root.join("cargo-child-marker");
            let expected_cwd = shell_quote(&initial.root.display().to_string());
            let expected_marker = shell_quote(&marker.display().to_string());
            let expected_label = "safe-label_1.0.00000000000000000000000000000000";
            let expected_receipts = shell_quote(
                &initial
                    .root
                    .join("scratch/fixture-c/day5-safe-label_1.0-docker")
                    .display()
                    .to_string(),
            );
            let expected_docker = shell_quote(
                &fs::canonicalize(repository.bin.join("docker"))
                    .expect("fake Docker executable canonicalizes")
                    .display()
                    .to_string(),
            );
            let script = format!(
                "#!/bin/sh\ntest \"${{0##*/}}\" = cargo || exit 91\ntest \"$PWD\" = {expected_cwd} || exit 92\ntest \"$#\" = 9 || exit 93\ntest \"$1:$2:$3:$4:$5:$6:$7:$8:$9\" = 'test:--release:--test:fixture_c_openroad:fixture_c_static_gate:--:--ignored:--exact:--nocapture' || exit 94\ntest \"${{POWERSCOPE_FIXTURE_C_RAW_DIR-}}\" = scratch/fixture-c/day5-safe-label_1.0-raw || exit 95\ntest \"${{POWERSCOPE_FIXTURE_C_EVIDENCE-}}\" = scratch/fixture-c/day5-safe-label_1.0-c.txt || exit 96\ntest \"${{POWERSCOPE_DAY5_DOCKER_LABEL-}}\" = '{expected_label}' || exit 97\ntest \"${{POWERSCOPE_DAY5_DOCKER_RECEIPTS-}}\" = {expected_receipts} || exit 98\ntest \"${{POWERSCOPE_REAL_DOCKER-}}\" = {expected_docker} || exit 99\ntest \"${{PATH-}}\" = '{}' || exit 100\ntest \"$(/usr/bin/env | /usr/bin/grep -E '^(POWERSCOPE_|POWERSCOPE_DAY5_)' | /usr/bin/wc -l | /usr/bin/tr -d ' ')\" = 5 || exit 101\nprintf 'child\\n' >> {expected_marker}\n",
                fixture_c_child_path(&initial).to_string_lossy(),
            );
            if symlinked {
                write_test_executable(&rustup_proxy, &script);
                fs::remove_file(&cargo).expect("the default fake Cargo executable is removed");
                symlink(&rustup_proxy, &cargo)
                    .expect("the name-preserving cargo symlink is installed");
            } else {
                write_test_executable(&cargo, &script);
            }

            let mut random = Cursor::new([0_u8; 16]);
            let mut inputs = resolve_fixture_c_inputs(&initial, &mut random)
                .expect("fixture-C inputs resolve through the selected Cargo path");
            super::prepare_fixture_c_attempt_directories(&initial, &inputs)
                .expect("fixture-C receipt directory is prepared");
            let request = super::fixture_c_launch_request(&initial, &mut inputs)
                .expect("the resolved Cargo identity builds the fixed launch request");
            let spawned = Arc::new(AtomicBool::new(false));
            let spawned_at_boundary = Arc::clone(&spawned);
            let output = match request.execute_system(&AtomicBool::new(false), move || {
                spawned_at_boundary.store(true, Ordering::SeqCst)
            }) {
                FixtureCExecutionOutcome::Started(Ok(output)) => output,
                outcome => panic!(
                    "the fixed child starts through its name-preserving Cargo path: {outcome:?}"
                ),
            };

            assert!(
                output.success,
                "selected Cargo child succeeds (symlinked={symlinked}): stdout={:?}, stderr={:?}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            );
            assert_eq!(
                fs::read_to_string(marker).expect("one Cargo child records its launch"),
                "child\n"
            );
            assert!(
                spawned.load(Ordering::SeqCst),
                "the state callback runs only after the fixture-C child starts"
            );
        }
    }

    #[test]
    fn cargo_path_candidate_filename_is_platform_specific() {
        let expected = if cfg!(windows) {
            std::ffi::OsStr::new("cargo.exe")
        } else {
            std::ffi::OsStr::new("cargo")
        };
        assert_eq!(super::platform_cargo_filename(), expected);
    }

    #[cfg(unix)]
    #[test]
    fn cargo_selection_matrix_is_fail_closed_without_process_environment_mutation() {
        let repository = PreflightTestRepository::new(true);
        assert_eq!(
            super::platform_cargo_filename(),
            std::ffi::OsStr::new("cargo")
        );

        let selected = repository.base.join("selected/cargo");
        let alternate = repository.base.join("alternate/cargo");
        fs::create_dir_all(selected.parent().expect("selected Cargo has a parent"))
            .expect("selected Cargo parent is created");
        fs::create_dir_all(alternate.parent().expect("alternate Cargo has a parent"))
            .expect("alternate Cargo parent is created");
        write_test_executable(&selected, "#!/bin/sh\nexit 0\n");
        write_test_executable(&alternate, "#!/bin/sh\nexit 0\n");
        let mut initial = repository.initial();
        initial.cargo = Some(selected.clone().into_os_string());
        initial.original_path = std::env::join_paths([
            alternate.parent().expect("alternate Cargo has a parent"),
            repository.bin.as_path(),
        ])
        .expect("absolute test PATH joins");
        let cargo = super::ResolvedCargo::resolve(&initial)
            .expect("captured Cargo takes precedence over PATH");
        assert_eq!(cargo.launch_path, selected);

        let wrong_name = repository.base.join("wrong-name/not-cargo");
        fs::create_dir_all(wrong_name.parent().expect("wrong-name Cargo has a parent"))
            .expect("wrong-name Cargo parent is created");
        write_test_executable(&wrong_name, "#!/bin/sh\nexit 0\n");
        let nonexec = repository.base.join("nonexec/cargo");
        fs::create_dir_all(nonexec.parent().expect("nonexec Cargo has a parent"))
            .expect("nonexec Cargo parent is created");
        fs::write(&nonexec, b"#!/bin/sh\nexit 0\n").expect("nonexec Cargo is written");
        for (name, value) in [
            ("present empty", OsString::new()),
            ("relative", OsString::from("cargo")),
            ("wrong name", wrong_name.into_os_string()),
            ("nonexecutable", nonexec.into_os_string()),
        ] {
            initial.cargo = Some(value);
            assert!(
                super::ResolvedCargo::resolve(&initial).is_err(),
                "{name} CARGO must fail without falling back to the valid PATH Cargo"
            );
        }

        let invalid_first = repository.base.join("invalid-first");
        fs::create_dir_all(&invalid_first).expect("invalid PATH directory is created");
        fs::write(invalid_first.join("cargo"), b"not executable\n")
            .expect("first PATH Cargo candidate is created");
        initial.cargo = None;
        initial.original_path =
            std::env::join_paths([invalid_first.as_path(), repository.bin.as_path()])
                .expect("absolute candidate PATH joins");
        assert!(
            super::ResolvedCargo::resolve(&initial).is_err(),
            "the first existing absolute PATH Cargo candidate is never skipped"
        );

        initial.original_path =
            std::env::join_paths([Path::new("relative"), repository.bin.as_path()])
                .expect("relative test PATH joins");
        assert!(
            super::ResolvedCargo::resolve(&initial).is_err(),
            "an absent CARGO rejects a relative PATH entry before considering later entries"
        );

        initial.original_path = repository.bin.clone().into_os_string();
        let ordinary = super::ResolvedCargo::resolve(&initial)
            .expect("an ordinary absolute PATH Cargo is selected");
        assert_eq!(ordinary.launch_path, repository.bin.join("cargo"));

        let symlink_target = repository.base.join("rustup-proxy");
        write_test_executable(&symlink_target, "#!/bin/sh\nexit 0\n");
        fs::remove_file(repository.bin.join("cargo")).expect("ordinary PATH Cargo is removed");
        symlink(&symlink_target, repository.bin.join("cargo"))
            .expect("rustup-shaped PATH Cargo is installed");
        let symlinked = super::ResolvedCargo::resolve(&initial)
            .expect("a rustup-shaped absolute PATH Cargo is selected");
        assert_eq!(symlinked.launch_path, repository.bin.join("cargo"));
        assert_eq!(
            symlinked.snapshot.canonical_target,
            fs::canonicalize(symlink_target).expect("rustup target canonicalizes")
        );
    }

    #[cfg(unix)]
    #[test]
    fn cargo_launch_recheck_rejects_the_full_mutation_matrix_before_the_child_starts() {
        #[derive(Debug, Clone, Copy)]
        enum Mutation {
            Removal,
            Retarget,
            NonExecutable,
            ExecutableMetadataOnly,
            RecreateSameTargetSymlink,
        }

        for mutation in [
            Mutation::Removal,
            Mutation::Retarget,
            Mutation::NonExecutable,
            Mutation::ExecutableMetadataOnly,
            Mutation::RecreateSameTargetSymlink,
        ] {
            let repository = PreflightTestRepository::new(true);
            let initial = repository.initial();
            let launch = repository.bin.join("cargo");
            let target_one = repository.base.join("cargo-target-one");
            let target_two = repository.base.join("cargo-target-two");
            let marker = repository.root.join("cargo-mutation-child-marker");
            let child_script = format!(
                "#!/bin/sh\nprintf 'child\\n' >> {}\n",
                shell_quote(&marker.display().to_string())
            );
            if matches!(
                mutation,
                Mutation::Retarget | Mutation::RecreateSameTargetSymlink
            ) {
                write_test_executable(&target_one, &child_script);
                write_test_executable(&target_two, &child_script);
                fs::remove_file(&launch).expect("ordinary fake Cargo is removed");
                symlink(&target_one, &launch).expect("initial Cargo symlink is installed");
            } else {
                write_test_executable(&launch, &child_script);
            }

            let mut random = Cursor::new([0_u8; 16]);
            let mut inputs = resolve_fixture_c_inputs(&initial, &mut random)
                .expect("fixture-C inputs snapshot the selected Cargo");
            super::prepare_fixture_c_attempt_directories(&initial, &inputs)
                .expect("fixture-C receipt directory is prepared");
            let request = super::fixture_c_launch_request(&initial, &mut inputs)
                .expect("the fixed launch request captures Cargo identity");

            match mutation {
                Mutation::Removal => {
                    fs::remove_file(&launch).expect("Cargo is removed after request creation");
                }
                Mutation::Retarget => {
                    fs::remove_file(&launch).expect("Cargo symlink is removed for retargeting");
                    symlink(&target_two, &launch).expect("Cargo symlink is retargeted");
                }
                Mutation::NonExecutable => {
                    let mut permissions = fs::metadata(&launch)
                        .expect("Cargo metadata is readable")
                        .permissions();
                    permissions.set_mode(0o644);
                    fs::set_permissions(&launch, permissions).expect("Cargo is made nonexecutable");
                }
                Mutation::ExecutableMetadataOnly => {
                    let mut permissions = fs::metadata(&launch)
                        .expect("Cargo metadata is readable")
                        .permissions();
                    permissions.set_mode(0o700);
                    fs::set_permissions(&launch, permissions)
                        .expect("Cargo keeps execute permission but changes metadata");
                }
                Mutation::RecreateSameTargetSymlink => {
                    fs::remove_file(&launch).expect("Cargo symlink is deleted");
                    symlink(&target_one, &launch)
                        .expect("Cargo symlink is recreated with the same target");
                }
            }

            let started = Arc::new(AtomicBool::new(false));
            let started_at_boundary = Arc::clone(&started);
            assert!(
                matches!(
                    request.execute_system(&AtomicBool::new(false), move || {
                        started_at_boundary.store(true, Ordering::SeqCst)
                    }),
                    FixtureCExecutionOutcome::NotStarted {
                        cause: FixtureCPreSpawnCause::CargoIdentity,
                        ..
                    }
                ),
                "{mutation:?} must be rejected by the final launch-boundary recheck"
            );
            assert!(
                !started.load(Ordering::SeqCst),
                "{mutation:?} must leave the launch state NotStarted"
            );
            assert!(
                !marker.exists(),
                "{mutation:?} must not execute the selected Cargo child"
            );
        }
    }

    #[test]
    #[ignore = "Step 10 runs this read-only real-machine probe before final-3"]
    fn real_machine_name_preserving_cargo_version_probe() {
        let path = std::env::var_os("PATH").expect("the real-machine PATH is set");
        let launch_path = match std::env::var_os("CARGO") {
            Some(cargo) => PathBuf::from(cargo),
            None => std::env::split_paths(&path)
                .find_map(|directory| {
                    let candidate = directory.join(super::platform_cargo_filename());
                    candidate.exists().then_some(candidate)
                })
                .expect("the real-machine PATH contains cargo"),
        };
        let snapshot = super::capture_cargo_identity(&launch_path)
            .expect("the name-preserving real Cargo identity is valid");
        let cargo = super::ResolvedCargo {
            launch_path,
            snapshot,
        };
        let current = super::capture_cargo_identity(&cargo.launch_path)
            .expect("Cargo identity remains stable for probe");
        assert_eq!(current, cargo.snapshot);
        let output = Command::new(&cargo.launch_path)
            .arg("--version")
            .current_dir(std::env::current_dir().expect("current directory is readable"))
            .output()
            .expect("the read-only Cargo version probe starts");
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).starts_with("cargo "));
    }

    #[test]
    fn preflight_initial_rejects_empty_and_unsafe_run_labels() {
        let repository = PreflightTestRepository::new(true);
        for label in [
            "",
            "contains space",
            "slash/value",
            "../escape",
            "semi;colon",
        ] {
            let mut request = repository.request();
            request.run_label = label.to_owned();
            assert!(
                initial_preflight_with_context(&request, &repository.context()).is_err(),
                "run label `{label}` must be rejected"
            );
        }
    }

    #[test]
    fn preflight_initial_rejects_relative_and_absolute_output_escapes() {
        let repository = PreflightTestRepository::new(true);
        let mut relative = repository.request();
        relative.output_prefix = PathBuf::from("../outside/day5-safe");
        assert!(initial_preflight_with_context(&relative, &repository.context()).is_err());

        let mut absolute = repository.request();
        absolute.output_prefix = repository.base.join("outside/day5-safe");
        assert!(initial_preflight_with_context(&absolute, &repository.context()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn preflight_initial_rejects_a_symlinked_output_parent_that_escapes_results() {
        let repository = PreflightTestRepository::new(true);
        let outside = repository.base.join("outside-results");
        fs::create_dir(&outside).expect("outside test directory is created");
        symlink(
            &outside,
            repository.root.join("docs/benchmarks/results/alias"),
        )
        .expect("escaping output alias is created");
        let mut request = repository.request();
        request.output_prefix = PathBuf::from("docs/benchmarks/results/alias/day5-safe");

        assert!(initial_preflight_with_context(&request, &repository.context()).is_err());
    }

    #[test]
    fn preflight_initial_rejects_an_occupied_output_leaf() {
        let repository = PreflightTestRepository::new(true);
        fs::write(
            repository
                .root
                .join("docs/benchmarks/results/day5-safe-a.txt"),
            b"existing evidence\n",
        )
        .expect("occupied output leaf is written");

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn preflight_initial_rejects_a_symlink_output_leaf_without_following_it() {
        let repository = PreflightTestRepository::new(true);
        let target = repository.base.join("outside-evidence.txt");
        symlink(
            &target,
            repository
                .root
                .join("docs/benchmarks/results/day5-safe-c.txt"),
        )
        .expect("output symlink leaf is created");

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err()
        );
        assert!(fs::symlink_metadata(
            repository
                .root
                .join("docs/benchmarks/results/day5-safe-c.txt")
        )
        .expect("symlink leaf remains inspectable")
        .file_type()
        .is_symlink());
    }

    #[test]
    fn preflight_initial_rejects_dirty_tracked_and_untracked_sources() {
        let tracked = PreflightTestRepository::new(true);
        fs::write(
            tracked.root.join("fixtures/a_single_node.cir"),
            b"tracked mutation\n",
        )
        .expect("tracked source is mutated");
        assert!(initial_preflight_with_context(&tracked.request(), &tracked.context()).is_err());

        let untracked = PreflightTestRepository::new(true);
        fs::write(
            untracked.root.join("untracked.txt"),
            b"untracked mutation\n",
        )
        .expect("untracked source is written");
        assert!(
            initial_preflight_with_context(&untracked.request(), &untracked.context()).is_err()
        );
    }

    #[test]
    fn preflight_initial_rejects_a_dirty_source_before_starting_identity_probes() {
        let repository = PreflightTestRepository::new(true);
        let marker = repository.base.join("identity-probe-ran");
        write_test_executable(
            &repository.bin.join("brew"),
            &format!(
                "#!/bin/sh\n: > {}\ncase \"$1:$2:$3\" in\n  list:--versions:ngspice) printf '%s\\n' 'ngspice 47' ;;\n  --prefix:ngspice:) printf '%s\\n' {} ;;\n  *) exit 64 ;;\nesac\n",
                shell_quote(&marker.display().to_string()),
                shell_quote(&repository.formula_prefix.display().to_string()),
            ),
        );
        fs::write(repository.root.join("untracked.txt"), b"dirty source\n")
            .expect("untracked source is written");

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err()
        );
        assert!(
            !marker.exists(),
            "a dirty source must stop preflight before identity tooling runs"
        );
    }

    #[test]
    fn preflight_source_identity_rejects_a_changed_head_and_a_later_dirty_tree() {
        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        run_test_git(
            &repository.root,
            &["commit", "--allow-empty", "-q", "-m", "new head"],
        );
        assert!(verify_source_identity(&initial).is_err());

        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        fs::write(
            repository.root.join("later-untracked.txt"),
            b"dirty after preflight\n",
        )
        .expect("later untracked source is written");
        assert!(verify_source_identity(&initial).is_err());
    }

    #[test]
    fn preflight_initial_rejects_each_changed_frozen_input_hash() {
        for (index, path) in [
            "docs/superpowers/specs/2026-08-20-gate-contract.md",
            "fixtures/a_single_node.cir",
            "fixtures/b_mesh10x10.cir",
            "fixtures/c_cpu/analyze.tcl",
            "fixtures/gate-reference.txt",
        ]
        .into_iter()
        .enumerate()
        {
            let repository = PreflightTestRepository::new(true);
            fs::write(
                repository.root.join(path),
                format!("changed frozen input {index}\n"),
            )
            .expect("changed frozen input is written");
            repository.commit_all("change frozen input for preflight test");

            assert!(
                initial_preflight_with_context(&repository.request(), &repository.context())
                    .is_err(),
                "the changed frozen input `{path}` must be rejected"
            );
        }
    }

    #[test]
    fn preflight_initial_rejects_an_ngspice_non_arm64_binary() {
        let repository = PreflightTestRepository::new(true);
        write_test_executable(
            &repository.bin.join("file"),
            "#!/bin/sh\nprintf '%s\\n' 'Mach-O 64-bit executable x86_64'\n",
        );

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err()
        );
    }

    #[test]
    fn preflight_initial_rejects_ngspice_version_lookalikes() {
        for version in ["ngspice-470", "ngspice 470", "ngspice-47x"] {
            let repository = PreflightTestRepository::new(true);
            let banner = format!(
                "******\n** {version} : Circuit level simulation program\n** Compiled with KLU Direct Linear Solver\n******"
            );
            write_test_executable(
                &repository.formula_prefix.join("bin/ngspice"),
                &fake_ngspice_script(&banner),
            );

            assert!(
                initial_preflight_with_context(&repository.request(), &repository.context())
                    .is_err(),
                "version lookalike `{version}` must not satisfy the pinned version"
            );
        }
    }

    #[test]
    fn preflight_initial_rejects_an_ngspice_path_outside_the_formula_prefix() {
        let repository = PreflightTestRepository::new(true);
        let other_ngspice = repository.base.join("other-prefix/bin/ngspice");
        fs::create_dir_all(other_ngspice.parent().unwrap()).unwrap();
        write_test_executable(
            &other_ngspice,
            &fake_ngspice_script(VALID_NGSPICE_47_BANNER),
        );
        write_test_executable(
            &repository.bin.join("which"),
            &format!(
                "#!/bin/sh\nprintf '%s\\n' {}\n",
                shell_quote(&other_ngspice.display().to_string())
            ),
        );

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err()
        );
    }

    #[test]
    fn preflight_initial_rejects_an_ngspice_banner_without_klu() {
        let repository = PreflightTestRepository::new(true);
        let banner = VALID_NGSPICE_47_BANNER.replace(
            "Compiled with KLU Direct Linear Solver",
            "Compiled without a direct linear solver",
        );
        write_test_executable(
            &repository.formula_prefix.join("bin/ngspice"),
            &fake_ngspice_script(&banner),
        );

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err()
        );
    }

    #[test]
    fn preflight_initial_rechecks_the_source_after_identity_probes() {
        let repository = PreflightTestRepository::new(true);
        let mut script = fake_ngspice_script(VALID_NGSPICE_47_BANNER);
        script.push_str(
            "printf 'mutated by identity probe\\n' > \"$PWD/fixtures/a_single_node.cir\"\n",
        );
        write_test_executable(&repository.formula_prefix.join("bin/ngspice"), &script);

        assert!(
            initial_preflight_with_context(&repository.request(), &repository.context()).is_err(),
            "preflight must reject a source altered by an identity probe"
        );
    }

    #[test]
    fn preflight_initial_probes_from_the_injected_root_and_path() {
        let repository = PreflightTestRepository::new(true);
        let log = repository.base.join("git-probe.log");
        write_test_executable(
            &repository.bin.join("git"),
            &format!(
                "#!/bin/sh\nprintf '%s|%s\\n' \"$PWD\" \"$PATH\" >> {}\nexec /usr/bin/git \"$@\"\n",
                shell_quote(&log.display().to_string()),
            ),
        );

        let context = repository.context();
        let initial = initial_preflight_with_context(&repository.request(), &context)
            .expect("the injected probes finish their clean preflight");
        assert_eq!(initial.root, fs::canonicalize(&repository.root).unwrap());
        let records = fs::read_to_string(&log)
            .expect("the injected git executable recorded every preflight probe");
        assert!(records.lines().all(|line| {
            line == format!(
                "{}|{}",
                initial.root.display(),
                context.path.to_string_lossy()
            )
        }));
    }

    #[test]
    fn preflight_fixture_c_resolves_safe_inputs_from_the_captured_path_and_exact_randomness() {
        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        let mut random = Cursor::new((0_u8..16).collect::<Vec<_>>());
        let inputs = resolve_fixture_c_inputs(&initial, &mut random)
            .expect("safe fixture-C inputs resolve after initial preflight");

        assert_eq!(
            inputs.scratch.raw,
            PathBuf::from("scratch/fixture-c/day5-safe-label_1.0-raw")
        );
        assert_eq!(
            inputs.scratch.compact_evidence,
            PathBuf::from("scratch/fixture-c/day5-safe-label_1.0-c.txt")
        );
        assert_eq!(
            inputs.scratch.receipts,
            PathBuf::from("scratch/fixture-c/day5-safe-label_1.0-docker")
        );
        assert_eq!(
            inputs
                .cargo
                .as_ref()
                .expect("the one-use Cargo capability is present")
                .launch_path,
            repository.bin.join("cargo")
        );
        let _opaque_docker = &inputs.docker;
        assert_eq!(inputs.attempt_token, "000102030405060708090a0b0c0d0e0f");
        assert_eq!(
            inputs.ownership_value,
            "safe-label_1.0.000102030405060708090a0b0c0d0e0f"
        );
    }

    #[cfg(unix)]
    #[test]
    fn preflight_fixture_c_rejects_unsafe_scratch_aliases() {
        let repository = PreflightTestRepository::new(true);
        let outside = repository.base.join("outside-scratch");
        fs::create_dir(&outside).expect("outside scratch directory is created");
        fs::create_dir_all(repository.root.join("scratch")).expect("scratch parent is created");
        symlink(&outside, repository.root.join("scratch/fixture-c"))
            .expect("unsafe scratch alias is created");
        let initial = repository.initial();
        let mut random = Cursor::new(vec![0; 16]);

        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn preflight_fixture_c_rejects_in_workspace_scratch_aliases_and_anchors_receipt_creation() {
        for (alias_parent, destination) in [
            ("scratch/fixture-c", ".git"),
            ("scratch/fixture-c", "fixtures"),
            ("scratch", ".git"),
            ("scratch", "fixtures"),
        ] {
            let repository = PreflightTestRepository::new(true);
            let alias = repository.root.join(alias_parent);
            fs::create_dir_all(alias.parent().expect("scratch alias has a parent"))
                .expect("scratch alias parent is created");
            symlink(repository.root.join(destination), &alias)
                .expect("in-workspace scratch alias is created");
            let initial = repository.initial();
            let mut random = Cursor::new(vec![0; 16]);

            assert!(
                resolve_fixture_c_inputs(&initial, &mut random).is_err(),
                "scratch alias `{alias_parent}` to `{destination}` must be rejected"
            );
        }

        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        let mut random = Cursor::new(vec![0; 16]);
        let inputs = resolve_fixture_c_inputs(&initial, &mut random)
            .expect("a missing scratch root can be anchored from the workspace descriptor");
        symlink(
            repository.root.join(".git"),
            repository.root.join("scratch"),
        )
        .expect("missing scratch root is swapped for a git alias after validation");
        assert!(
            inputs.scratch.create_receipt_directory().is_err(),
            "a no-follow anchored create rejects a parent that became a symlink"
        );
        assert!(
            !repository.root.join(".git/fixture-c").exists(),
            "a missing-parent race cannot create inside the git directory"
        );

        let repository = PreflightTestRepository::new(true);
        let fixed_scratch = repository.root.join("scratch/fixture-c");
        fs::create_dir_all(&fixed_scratch).expect("fixed scratch directory is created");
        let initial = repository.initial();
        let mut random = Cursor::new(vec![0; 16]);
        let inputs = resolve_fixture_c_inputs(&initial, &mut random)
            .expect("a real fixed scratch directory is accepted");

        let preserved = repository.root.join("scratch/fixture-c-before-swap");
        fs::rename(&fixed_scratch, &preserved).expect("validated scratch directory is moved");
        symlink(repository.root.join(".git"), &fixed_scratch)
            .expect("validated scratch path is swapped for a git alias");

        inputs
            .scratch
            .create_receipt_directory()
            .expect("anchored receipt creation remains in the validated directory");

        assert!(
            preserved.join("day5-safe-label_1.0-docker").is_dir(),
            "the anchored directory receives the receipt after the lexical parent changes"
        );
        assert!(
            !repository
                .root
                .join(".git/day5-safe-label_1.0-docker")
                .exists(),
            "a parent swap cannot redirect a receipt create into the git directory"
        );

        let repository = PreflightTestRepository::new(true);
        let fixed_scratch = repository.root.join("scratch/fixture-c");
        fs::create_dir_all(&fixed_scratch).expect("fixed scratch directory is created");
        let initial = repository.initial();
        let mut random = Cursor::new(vec![0; 16]);
        let inputs = resolve_fixture_c_inputs(&initial, &mut random)
            .expect("a real fixed scratch directory is accepted");

        let preserved = repository.root.join("scratch/fixture-c-before-source-swap");
        fs::rename(&fixed_scratch, &preserved).expect("validated scratch directory is moved");
        symlink(repository.root.join("fixtures"), &fixed_scratch)
            .expect("validated scratch path is swapped for a source alias");

        inputs
            .scratch
            .create_receipt_directory()
            .expect("anchored receipt creation remains outside source after a parent swap");

        assert!(
            preserved.join("day5-safe-label_1.0-docker").is_dir(),
            "the anchored directory receives the receipt after a source-parent change"
        );
        assert!(
            !repository
                .root
                .join("fixtures/day5-safe-label_1.0-docker")
                .exists(),
            "a parent swap cannot redirect a receipt create into tracked source"
        );
    }

    #[cfg(unix)]
    #[test]
    fn preflight_fixture_c_rejects_relative_non_executable_and_shim_docker_paths() {
        let repository = PreflightTestRepository::new(true);
        let mut initial = repository.initial();
        initial.original_path = OsString::from("relative-fake-bin");
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());

        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        let docker = repository.bin.join("docker");
        let mut permissions = fs::metadata(&docker).unwrap().permissions();
        permissions.set_mode(0o644);
        fs::set_permissions(&docker, permissions).unwrap();
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());

        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        let shim = repository.root.join("tools/day5/docker");
        fs::create_dir_all(shim.parent().unwrap()).unwrap();
        write_test_executable(&shim, "#!/bin/sh\nexit 0\n");
        fs::remove_file(repository.bin.join("docker")).unwrap();
        symlink(&shim, repository.bin.join("docker")).unwrap();
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn preflight_fixture_c_rejects_existing_outside_unignored_and_symlink_receipt_paths() {
        let existing = PreflightTestRepository::new(true);
        fs::create_dir_all(
            existing
                .root
                .join("scratch/fixture-c/day5-safe-label_1.0-docker"),
        )
        .unwrap();
        let initial = existing.initial();
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());

        let outside = PreflightTestRepository::new(true);
        let external = outside.base.join("external-receipts");
        fs::create_dir(&external).unwrap();
        fs::create_dir_all(outside.root.join("scratch")).unwrap();
        symlink(&external, outside.root.join("scratch/fixture-c")).unwrap();
        let initial = outside.initial();
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());

        let unignored = PreflightTestRepository::new(false);
        let initial = unignored.initial();
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());

        let symlinked = PreflightTestRepository::new(true);
        let external = symlinked.base.join("symlink-receipts");
        fs::create_dir(&external).unwrap();
        fs::create_dir_all(symlinked.root.join("scratch/fixture-c")).unwrap();
        symlink(
            &external,
            symlinked
                .root
                .join("scratch/fixture-c/day5-safe-label_1.0-docker"),
        )
        .unwrap();
        let initial = symlinked.initial();
        let mut random = Cursor::new(vec![0; 16]);
        assert!(resolve_fixture_c_inputs(&initial, &mut random).is_err());
    }

    #[test]
    fn preflight_fixture_c_rejects_failing_and_short_randomness() {
        let repository = PreflightTestRepository::new(true);
        let initial = repository.initial();
        let mut failing = FailingRandom;
        assert!(resolve_fixture_c_inputs(&initial, &mut failing).is_err());

        let mut short = Cursor::new(vec![0; 15]);
        assert!(resolve_fixture_c_inputs(&initial, &mut short).is_err());
    }

    #[test]
    fn cli_accepts_exact_two_paired_flags() {
        let request = parse_cli(&[
            OsString::from("--run-label"),
            OsString::from("gate-attempt"),
            OsString::from("--output-prefix"),
            OsString::from("docs/benchmarks/results/2026-08-25-week-one-gate"),
        ])
        .expect("the two required paired flags are accepted");

        assert_eq!(request.run_label, "gate-attempt");
        assert_eq!(
            request.output_prefix,
            PathBuf::from("docs/benchmarks/results/2026-08-25-week-one-gate")
        );
    }

    #[test]
    fn cli_rejects_missing_values_and_required_flags() {
        assert!(parse_cli(&[OsString::from("--run-label")]).is_err());
        assert!(parse_cli(&[
            OsString::from("--run-label"),
            OsString::from("gate-attempt"),
        ])
        .is_err());
    }

    #[test]
    fn cli_rejects_duplicate_flags() {
        assert!(parse_cli(&[
            OsString::from("--run-label"),
            OsString::from("first"),
            OsString::from("--run-label"),
            OsString::from("second"),
            OsString::from("--output-prefix"),
            OsString::from("results/gate"),
        ])
        .is_err());
    }

    #[test]
    fn cli_rejects_unknown_flags() {
        assert!(parse_cli(&[
            OsString::from("--unknown"),
            OsString::from("value"),
            OsString::from("--run-label"),
            OsString::from("gate-attempt"),
            OsString::from("--output-prefix"),
            OsString::from("results/gate"),
        ])
        .is_err());
    }

    #[test]
    fn cli_skips_the_program_name_from_os_arguments() {
        let request = parse_cli(&skip_program_name([
            OsString::from("week_one_gate"),
            OsString::from("--run-label"),
            OsString::from("gate-attempt"),
            OsString::from("--output-prefix"),
            OsString::from("results/gate"),
        ]))
        .expect("arguments after the program name are parsed");

        assert_eq!(request.run_label, "gate-attempt");
        assert_eq!(request.output_prefix, PathBuf::from("results/gate"));
    }

    #[cfg(unix)]
    #[test]
    fn cli_rejects_non_utf8_flags_and_run_labels_but_keeps_output_prefix_os_safe() {
        use std::os::unix::ffi::OsStringExt;

        assert!(parse_cli(&[
            OsString::from_vec(b"--run-label\xff".to_vec()),
            OsString::from("gate-attempt"),
            OsString::from("--output-prefix"),
            OsString::from("results/gate"),
        ])
        .is_err());
        assert!(parse_cli(&[
            OsString::from("--run-label"),
            OsString::from_vec(b"gate-\xffattempt".to_vec()),
            OsString::from("--output-prefix"),
            OsString::from("results/gate"),
        ])
        .is_err());

        let non_utf8_prefix = OsString::from_vec(b"results/gate-\xff".to_vec());
        let request = parse_cli(&[
            OsString::from("--run-label"),
            OsString::from("gate-attempt"),
            OsString::from("--output-prefix"),
            non_utf8_prefix.clone(),
        ])
        .expect("the output path remains OsString-safe");
        assert_eq!(request.output_prefix.into_os_string(), non_utf8_prefix);
    }

    #[test]
    fn cli_maps_go_kill_and_invalid_to_stable_exit_codes() {
        assert_eq!(exit_code(GateDecision::Go), 0);
        assert_eq!(exit_code(GateDecision::Kill), 2);
        assert_eq!(exit_code(GateDecision::Invalid), 1);
    }

    #[cfg(unix)]
    #[test]
    fn interruption_registration_pins_the_complete_exact_signal_set() {
        assert_eq!(
            super::INTERRUPTION_SIGNALS,
            [
                signal_hook::consts::SIGINT,
                signal_hook::consts::SIGTERM,
                signal_hook::consts::SIGHUP,
            ]
        );
    }

    #[test]
    fn orchestration_preflight_failure_stops_before_any_later_runtime_operation() {
        struct FakeRuntime {
            calls: std::cell::RefCell<Vec<&'static str>>,
        }

        impl Runtime for FakeRuntime {
            fn initial_preflight(
                &self,
                _request: &super::RunRequest,
            ) -> Result<super::InitialPreflight, droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("initial-preflight");
                Err(droop::week_one_gate::GateRunError::Preflight(
                    "planned preflight failure".into(),
                ))
            }

            fn verify_source_identity(
                &self,
                _initial: &super::InitialPreflight,
            ) -> Result<(), droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("source-identity");
                Ok(())
            }

            fn run_process(
                &self,
                _command: &Path,
                _arguments: &[OsString],
                _cwd: &Path,
                _environment: &[(OsString, OsString)],
                _timeout: std::time::Duration,
                _interrupted: &std::sync::atomic::AtomicBool,
            ) -> Result<ProcessOutput, droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("process");
                unreachable!("preflight failure must stop before any child")
            }

            fn random_bytes(
                &self,
                _length: usize,
            ) -> Result<Vec<u8>, droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("random");
                unreachable!("preflight failure must stop before random input")
            }

            fn docker_control(
                &self,
                _docker: &droop::week_one_gate::ResolvedDocker,
                _control: DockerControl<'_>,
            ) -> Result<ProcessOutput, droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("docker-control");
                unreachable!("preflight failure must stop before Docker")
            }

            fn launch_fixture_c(
                &self,
                _request: FixtureCLaunchRequest,
                _interrupted: &std::sync::atomic::AtomicBool,
                _before_spawn: &mut dyn FnMut(),
            ) -> FixtureCLaunchOutcome {
                self.calls.borrow_mut().push("fixture-c");
                unreachable!("preflight failure must stop before fixture C")
            }

            fn check_report_targets_vacant(
                &self,
                _targets: &droop::week_one_gate::ReportTargets,
            ) -> Result<(), droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("target-vacancy");
                unreachable!("preflight failure must stop before publication")
            }

            fn validate_portability(
                &self,
                _reports: &ReportSet,
                _context: &PortabilityContext<'_>,
            ) -> Result<(), droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("portability");
                unreachable!("preflight failure must stop before publication")
            }

            fn publish(
                &self,
                _targets: &droop::week_one_gate::ReportTargets,
                _reports: &ReportSet,
            ) -> Result<Vec<PathBuf>, droop::week_one_gate::GateRunError> {
                self.calls.borrow_mut().push("publish");
                unreachable!("preflight failure must stop before publication")
            }
        }

        let runtime = FakeRuntime {
            calls: std::cell::RefCell::new(Vec::new()),
        };
        let result = run_week_one_gate_with_runtime(
            &runtime,
            super::RunRequest {
                run_label: "safe-label".into(),
                output_prefix: PathBuf::from("docs/benchmarks/results/day5-safe"),
            },
        );

        assert!(matches!(
            result,
            Err(droop::week_one_gate::GateRunError::Preflight(_))
        ));
        assert_eq!(runtime.calls.borrow().as_slice(), ["initial-preflight"]);
    }

    #[test]
    fn orchestration_fixed_fixture_c_launch_metadata_is_exact_and_opaque() {
        let repository = PreflightTestRepository::new(true);
        let docker = droop::week_one_gate::ResolvedDocker::resolve(
            &fs::canonicalize(repository.bin.join("docker"))
                .expect("the fake Docker executable canonicalizes"),
        )
        .expect("the fake Docker executable resolves into an opaque capability");
        let request = FixtureCLaunchRequest::new(
            fs::canonicalize(repository.bin.join("cargo"))
                .expect("the fake Cargo executable canonicalizes"),
            |_| Ok(()),
            docker,
            fs::canonicalize(&repository.root).expect("the workspace canonicalizes"),
            repository.root.join("scratch/fixture-c/raw"),
            repository.root.join("scratch/fixture-c/evidence.txt"),
            "safe-label.000102030405060708090a0b0c0d0e0f".into(),
            repository.root.join("scratch/fixture-c/receipts"),
            OsString::from("/safe/tools/day5:/safe/path"),
        )
        .expect("the reviewed fixed launch request is accepted");

        assert_eq!(
            request.metadata(),
            FixtureCLaunchMetadata {
                cargo_arguments: [
                    "test",
                    "--release",
                    "--test",
                    "fixture_c_openroad",
                    "fixture_c_static_gate",
                    "--",
                    "--ignored",
                    "--exact",
                    "--nocapture",
                ]
                .into_iter()
                .map(OsString::from)
                .collect(),
                environment_names: [
                    "POWERSCOPE_FIXTURE_C_RAW_DIR",
                    "POWERSCOPE_FIXTURE_C_EVIDENCE",
                    "POWERSCOPE_DAY5_DOCKER_LABEL",
                    "POWERSCOPE_DAY5_DOCKER_RECEIPTS",
                    "POWERSCOPE_REAL_DOCKER",
                    "PATH",
                ]
                .into_iter()
                .map(OsString::from)
                .collect(),
                timeout: std::time::Duration::from_secs(45 * 60),
            }
        );
    }

    #[test]
    fn orchestration_go_runs_a_b_c_cleanup_and_publication_in_reviewed_order() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);

        let completion = runtime
            .run(&repository)
            .expect("the fully passing fake attempt completes");

        assert_eq!(completion.decision, GateDecision::Go);
        assert_eq!(completion.published.len(), 4);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
        assert_eq!(
            runtime.calls(),
            [
                "initial-preflight",
                "synthetic-A",
                "synthetic-compare-A",
                "synthetic-B",
                "synthetic-compare-B",
                "source-identity-2",
                "random-16",
                "docker-list-label-1",
                "fixture-c-launch",
                "docker-list-label-2",
                "docker-inspect-ownership",
                "docker-inspect-absent",
                "docker-inspect-ownership",
                "docker-inspect-absent",
                "docker-inspect-ownership",
                "docker-inspect-absent",
                "docker-list-label-3",
                "docker-inspect-absent",
                "docker-inspect-absent",
                "docker-inspect-absent",
                "source-identity-1",
                "portability",
                "target-vacancy",
                "publish",
            ]
        );
        let labels = runtime.labels.borrow();
        assert_eq!(labels.len(), 3);
        assert!(labels.iter().all(|label| {
            label == "org.powerscope.day5.run=safe-label_1.0.000102030405060708090a0b0c0d0e0f"
        }));
    }

    #[test]
    fn orchestration_a_kill_still_runs_b_c_cleanup_and_publishes_kill() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([
            complete_synthetic_result(SyntheticFixture::A, FixtureVerdict::Fail),
            complete_synthetic_result(SyntheticFixture::B, FixtureVerdict::Pass),
        ]);

        let completion = runtime
            .run(&repository)
            .expect("an A gate failure remains a complete attempt");

        assert_eq!(completion.decision, GateDecision::Kill);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
        assert!(runtime.calls().ends_with(&[
            "source-identity-1".into(),
            "portability".into(),
            "target-vacancy".into(),
            "publish".into(),
        ]));
    }

    #[test]
    fn orchestration_b_kill_still_runs_c_cleanup_and_publishes_kill() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([
            complete_synthetic_result(SyntheticFixture::A, FixtureVerdict::Pass),
            complete_synthetic_result(SyntheticFixture::B, FixtureVerdict::Fail),
        ]);

        let completion = runtime
            .run(&repository)
            .expect("a B gate failure remains a complete attempt");

        assert_eq!(completion.decision, GateDecision::Kill);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
    }

    #[test]
    fn orchestration_c_kill_has_complete_receipts_and_publishes_kill() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::Fail;

        let completion = runtime
            .run(&repository)
            .expect("a valid fixture-C scalar failure remains a complete attempt");

        assert_eq!(completion.decision, GateDecision::Kill);
        assert_eq!(runtime.launches.borrow().len(), 1);
        let decision = String::from_utf8(runtime.published_reports.borrow()[0].decision.clone())
            .expect("the decision report is UTF-8");
        assert!(decision.contains("# docker_attempt_count=4\n"));
        assert!(decision.contains("# docker_completion_count=4\n"));
        assert!(decision.contains("# docker_cidfile_count=3\n"));
    }

    #[test]
    fn orchestration_multiple_kills_have_one_complete_c_attempt_and_kill_decision() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::Fail;
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([
            complete_synthetic_result(SyntheticFixture::A, FixtureVerdict::Fail),
            complete_synthetic_result(SyntheticFixture::B, FixtureVerdict::Fail),
        ]);

        let completion = runtime
            .run(&repository)
            .expect("multiple gate failures still finish the safe attempt");

        assert_eq!(completion.decision, GateDecision::Kill);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
    }

    #[test]
    fn orchestration_a_invalid_parse_still_runs_b_c_cleanup_and_publishes_invalid() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.synthetic_outputs.borrow_mut() = VecDeque::from([
            Ok(normal_process_output(
                "ngspice printed no reviewed measurements\n",
            )),
            Ok(normal_process_output(synthetic_stdout_from_frozen(
                SyntheticFixture::B,
            ))),
        ]);
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([complete_synthetic_result(
            SyntheticFixture::B,
            FixtureVerdict::Pass,
        )]);

        let completion = runtime
            .run(&repository)
            .expect("an A parse failure remains a safe diagnostic attempt");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
        assert!(runtime.calls().contains(&"synthetic-B".into()));
        assert!(runtime.calls().contains(&"fixture-c-launch".into()));
    }

    #[test]
    fn orchestration_a_unproven_process_group_stops_before_b_c_or_publication() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.synthetic_outputs.borrow_mut() = VecDeque::from([
            Err(GateRunError::Process("planned A process failure".into())),
            Ok(normal_process_output(synthetic_stdout_from_frozen(
                SyntheticFixture::B,
            ))),
        ]);
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([complete_synthetic_result(
            SyntheticFixture::B,
            FixtureVerdict::Pass,
        )]);

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Process(_))));
        assert_eq!(
            runtime.process_count.get(),
            1,
            "B never starts after A is unreaped"
        );
        assert_eq!(runtime.launches.borrow().len(), 0);
        assert!(!runtime.calls().contains(&"fixture-c-launch".into()));
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_b_unproven_process_group_stops_before_c_or_publication() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.synthetic_outputs.borrow_mut() = VecDeque::from([
            Ok(normal_process_output(synthetic_stdout_from_frozen(
                SyntheticFixture::A,
            ))),
            Err(GateRunError::Process("planned B process failure".into())),
        ]);
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([complete_synthetic_result(
            SyntheticFixture::A,
            FixtureVerdict::Pass,
        )]);

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Process(_))));
        assert_eq!(runtime.launches.borrow().len(), 0);
        assert!(runtime.published_reports.borrow().is_empty());
        assert!(!runtime.calls().contains(&"fixture-c-launch".into()));
    }

    #[test]
    fn orchestration_numerical_invalid_with_a_proven_reap_still_runs_c_and_publishes() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.synthetic_results.borrow_mut() = VecDeque::from([
            complete_synthetic_result(SyntheticFixture::A, FixtureVerdict::Pass),
            SyntheticResult {
                fixture: SyntheticFixture::B,
                completeness: Completeness::Invalid,
                verdict: FixtureVerdict::Invalid,
                comparison: None,
                fresh_frozen_reproduction: FreshFrozenReproduction::Pass,
                reference_mismatches: Vec::new(),
                diagnostics: vec!["planned local numerical comparison failure".into()],
            },
        ]);

        let completion = runtime
            .run(&repository)
            .expect("a numerical INVALID with a proven host reap remains a safe full attempt");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
        assert!(runtime.calls().contains(&"fixture-c-launch".into()));
    }

    #[test]
    fn orchestration_early_c_invalid_accepts_only_a_strict_receipt_prefix_after_cleanup() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::EarlyExit;

        let completion = runtime
            .run(&repository)
            .expect("a normal early C exit produces portable invalid diagnostics");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert_eq!(runtime.launches.borrow().len(), 1);
        let decision = String::from_utf8(runtime.published_reports.borrow()[0].decision.clone())
            .expect("the decision report is UTF-8");
        assert!(decision.contains("# docker_receipts_valid=true\n"));
        assert!(decision.contains("# docker_attempt_count=1\n"));
        assert!(decision.contains("# docker_completion_count=0\n"));
        assert!(runtime.calls().contains(&"docker-list-label-2".into()));
    }

    #[test]
    fn orchestration_malformed_receipts_are_classified_only_after_cleanup() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::MalformedReceipts;

        let completion = runtime
            .run(&repository)
            .expect("malformed receipts remain an invalid but publishable attempt after cleanup");

        assert_eq!(completion.decision, GateDecision::Invalid);
        let calls = runtime.calls();
        let launch = calls
            .iter()
            .position(|call| call == "fixture-c-launch")
            .expect("fixture C launched");
        let cleanup = calls
            .iter()
            .position(|call| call == "docker-list-label-2")
            .expect("union cleanup began after the launch");
        assert!(
            cleanup > launch,
            "cleanup precedes receipt classification/publication"
        );
        assert_eq!(runtime.published_reports.borrow().len(), 1);
    }

    #[test]
    fn orchestration_c_timeout_reaps_then_cleans_and_publishes_invalid_diagnostics() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::Timeout;

        let completion = runtime
            .run(&repository)
            .expect("a fixture-C timeout remains a completed cleanup attempt");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert!(runtime.calls().contains(&"docker-list-label-2".into()));
        assert_eq!(runtime.published_reports.borrow().len(), 1);
    }

    #[test]
    fn orchestration_fixture_c_failure_classification_and_precedence_matrix_is_exact() {
        for (mode, expected_decision, expected_class) in [
            (
                FixtureCMode::TimeoutForced,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildTimeoutForced,
            ),
            (
                FixtureCMode::Timeout,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildTimeout,
            ),
            (
                FixtureCMode::InterruptedForced,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildInterruptedForced,
            ),
            (
                FixtureCMode::RunnerInterruptedForced,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildInterruptedForced,
            ),
            (
                FixtureCMode::Interrupted,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildInterrupted,
            ),
            (
                FixtureCMode::Forced,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildForcedTermination,
            ),
            (
                FixtureCMode::Pass,
                GateDecision::Go,
                FixtureCFailureClass::None,
            ),
            (
                FixtureCMode::Fail,
                GateDecision::Kill,
                FixtureCFailureClass::None,
            ),
            (
                FixtureCMode::ProducerEarlyFail,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildReportedInvalid,
            ),
            (
                FixtureCMode::MalformedEvidence,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildEvidenceInvalid,
            ),
            (
                FixtureCMode::InconsistentEvidence,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildEvidenceInvalid,
            ),
            (
                FixtureCMode::StatusInconsistentEvidence,
                GateDecision::Invalid,
                FixtureCFailureClass::ChildEvidenceInvalid,
            ),
        ] {
            let repository = PreflightTestRepository::new(true);
            let mut runtime = OrchestrationRuntime::new(&repository);
            runtime.fixture_c_mode = mode;

            let completion = runtime
                .run(&repository)
                .unwrap_or_else(|error| panic!("{mode:?} must publish after cleanup: {error}"));

            assert_eq!(completion.decision, expected_decision, "{mode:?}");
            assert_eq!(runtime.launches.borrow().len(), 1, "{mode:?}");
            let reports = runtime.published_reports.borrow();
            assert_eq!(reports.len(), 1, "{mode:?}");
            let decision =
                String::from_utf8(reports[0].decision.clone()).expect("decision report is UTF-8");
            assert!(
                decision.contains(&format!(
                    "# fixture_c_failure_class={}\n",
                    expected_class.as_str()
                )),
                "{mode:?} has the exact published class"
            );
            if mode == FixtureCMode::ProducerEarlyFail {
                let (raw, compact) = runtime.relative_fixture_c_paths();
                assert_eq!(
                    reports[0].c,
                    fixture_c_producer_early_failure_report(&runtime.commit, &raw, &compact,)
                        .into_bytes(),
                    "producer-shaped early evidence remains byte-for-byte portable"
                );
            } else if !matches!(mode, FixtureCMode::Pass | FixtureCMode::Fail) {
                let c = String::from_utf8(reports[0].c.clone()).expect("C report is UTF-8");
                assert!(
                    c.contains(&format!("# failure_code={}\n", expected_class.as_str())),
                    "{mode:?} has the exact fixture-C wrapper class"
                );
            }
        }
    }

    #[test]
    fn orchestration_second_source_failure_stops_before_c_and_publishes_nothing() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.source_results.borrow_mut() = VecDeque::from([Err(GateRunError::Preflight(
            "planned second source check failure".into(),
        ))]);

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Preflight(_))));
        assert_eq!(runtime.launches.borrow().len(), 0);
        assert!(runtime.published_reports.borrow().is_empty());
        assert_eq!(
            runtime.calls().last().map(String::as_str),
            Some("source-identity-1"),
            "no random, Docker, or child command follows an untrusted source check"
        );
    }

    #[test]
    fn orchestration_final_source_failure_after_cleanup_publishes_nothing() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        *runtime.source_results.borrow_mut() = VecDeque::from([
            Ok(()),
            Err(GateRunError::Preflight(
                "planned final source check failure".into(),
            )),
        ]);

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Preflight(_))));
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert!(runtime.calls().contains(&"docker-list-label-3".into()));
        assert!(runtime.published_reports.borrow().is_empty());
        assert_eq!(
            runtime.calls().last().map(String::as_str),
            Some("source-identity-1"),
            "nothing after final source identity may publish evidence"
        );
    }

    #[test]
    fn orchestration_unprovable_cleanup_stops_before_final_identity_and_publication() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.cleanup_unprovable = true;

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Evidence(_))));
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert!(runtime.calls().contains(&"docker-list-label-2".into()));
        assert!(!runtime
            .calls()
            .iter()
            .any(|call| call.starts_with("source-identity-1")));
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_portability_failure_stops_before_target_check_and_publication() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.portability_failure = Some(GateRunError::Evidence(
            "planned portability rejection".into(),
        ));

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Evidence(_))));
        assert_eq!(
            runtime.calls().last().map(String::as_str),
            Some("portability")
        );
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_occupied_target_stops_before_publication() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.target_failure = Some(GateRunError::Publication("planned occupied target".into()));

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Publication(_))));
        assert_eq!(
            runtime.calls().last().map(String::as_str),
            Some("target-vacancy")
        );
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_partial_publication_failure_returns_invalid_without_following_work() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.publication_failure = Some(GateRunError::Publication(
            "planned partial publication failure".into(),
        ));

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Publication(_))));
        assert_eq!(runtime.calls().last().map(String::as_str), Some("publish"));
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_no_label_random_failures_publish_safe_invalid_without_c_launch() {
        for random in [
            Err(GateRunError::Preflight(
                "planned random source failure".into(),
            )),
            Ok(vec![0_u8; 15]),
        ] {
            let repository = PreflightTestRepository::new(true);
            let runtime = OrchestrationRuntime::new(&repository);
            *runtime.random_values.borrow_mut() = VecDeque::from([random]);

            let completion = runtime
                .run(&repository)
                .expect("a no-label random failure can publish a safe INVALID record");

            assert_eq!(completion.decision, GateDecision::Invalid);
            assert_eq!(runtime.launches.borrow().len(), 0);
            assert_eq!(runtime.published_reports.borrow().len(), 1);
            assert!(runtime.labels.borrow().is_empty());
            assert_eq!(
                runtime.calls().last().map(String::as_str),
                Some("publish"),
                "a bad random result must stop C before any Docker work and publish last"
            );
        }
    }

    #[test]
    fn orchestration_preexisting_label_match_stops_before_receipts_launch_or_publication() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.preexisting_ownership = true;

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Preflight(_))));
        assert_eq!(runtime.launches.borrow().len(), 0);
        assert!(runtime.published_reports.borrow().is_empty());
        assert_eq!(runtime.labels.borrow().len(), 1);
        let (_, _, receipts) = runtime.scratch_paths();
        assert!(!receipts.exists());
    }

    #[cfg(unix)]
    #[test]
    fn orchestration_post_label_cargo_identity_failure_publishes_only_after_exact_absence() {
        for mutation in CargoLaunchMutation::ALL {
            let repository = PreflightTestRepository::new(true);
            let mut runtime = OrchestrationRuntime::new(&repository);
            let marker = repository
                .root
                .join(format!("post-label-cargo-child-marker-{mutation:?}"));
            runtime.configure_cargo_launch_mutation(mutation, &marker);

            let completion = runtime.run(&repository).expect(
                "an exact empty post-failure label set permits bounded INVALID publication",
            );

            assert_eq!(completion.decision, GateDecision::Invalid);
            assert!(runtime.launches.borrow().is_empty());
            assert!(!marker.exists(), "{mutation:?} never starts Cargo");
            assert_eq!(runtime.label_queries.get(), 2);
            assert_eq!(runtime.labels.borrow().len(), 2);
            assert!(runtime.labels.borrow().iter().all(|label| {
                label == "org.powerscope.day5.run=safe-label_1.0.000102030405060708090a0b0c0d0e0f"
            }));
            let (_, _, receipts) = runtime.scratch_paths();
            assert_eq!(
                fs::read_dir(&receipts)
                    .expect("the private receipt directory remains readable")
                    .count(),
                0,
                "{mutation:?} has zero fixture-child receipts"
            );
            let calls = runtime.calls();
            assert!(!calls.iter().any(|call| {
                matches!(
                    call.as_str(),
                    "fixture-c-launch"
                        | "docker-inspect-ownership"
                        | "docker-inspect-absent"
                        | "docker-stop"
                        | "docker-kill"
                        | "docker-remove"
                )
            }));
            let absence = calls
                .iter()
                .position(|call| call == "docker-list-label-2")
                .expect("the post-failure exact-label absence is queried");
            let final_source = calls
                .iter()
                .position(|call| call == "source-identity-1")
                .expect("final source identity is checked");
            let portability = calls
                .iter()
                .position(|call| call == "portability")
                .expect("portability is checked");
            let target = calls
                .iter()
                .position(|call| call == "target-vacancy")
                .expect("target vacancy is checked");
            let publish = calls
                .iter()
                .position(|call| call == "publish")
                .expect("the bounded reports are published");
            assert!(absence < final_source && final_source < portability);
            assert!(portability < target && target < publish);

            let reports = runtime.published_reports.borrow();
            assert_eq!(reports.len(), 1);
            let c = String::from_utf8(reports[0].c.clone()).expect("C report is UTF-8");
            let decision =
                String::from_utf8(reports[0].decision.clone()).expect("decision report is UTF-8");
            assert!(c.contains("# failure_code=NOT_STARTED_CARGO_IDENTITY\n"));
            assert!(decision.contains("# fixture_c_failure_class=NOT_STARTED_CARGO_IDENTITY\n"));
            assert!(decision.contains("# docker_receipts_valid=false\n"));
            assert!(decision.contains("# docker_attempt_count=0\n"));
            assert!(decision.contains("# docker_completion_count=0\n"));
            assert!(decision.contains("# docker_cidfile_count=0\n"));
            assert!(decision.contains("# docker_owned_container_count=0\n"));
            assert!(decision.contains("# docker_cleanup_required=false\n"));
            assert!(decision.contains("# docker_all_recorded_ids_absent=true\n"));
            assert!(decision.contains("# docker_label_set_empty=true\n"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn orchestration_non_identity_pre_spawn_failures_publish_not_started_preflight() {
        for mode in PreSpawnFailureMode::ALL {
            let repository = PreflightTestRepository::new(true);
            let mut runtime = OrchestrationRuntime::new(&repository);
            let marker = repository
                .root
                .join(format!("pre-spawn-child-marker-{mode:?}"));
            runtime.configure_pre_spawn_failure(mode, &marker);

            let completion = runtime.run(&repository).expect(
                "a non-identity pre-spawn failure with exact absence is safely publishable",
            );

            assert_eq!(completion.decision, GateDecision::Invalid);
            assert!(runtime.launches.borrow().is_empty());
            assert!(!marker.exists(), "{mode:?} never starts the Cargo child");
            assert_eq!(runtime.label_queries.get(), 2);
            assert_eq!(runtime.labels.borrow().len(), 2);
            let (_, _, receipts) = runtime.scratch_paths();
            assert_eq!(
                fs::read_dir(receipts)
                    .expect("the private receipt directory remains readable")
                    .count(),
                0,
                "{mode:?} has zero fixture-child receipts"
            );
            assert!(!runtime.calls().iter().any(|call| {
                matches!(
                    call.as_str(),
                    "fixture-c-launch"
                        | "docker-inspect-ownership"
                        | "docker-inspect-absent"
                        | "docker-stop"
                        | "docker-kill"
                        | "docker-remove"
                )
            }));

            let reports = runtime.published_reports.borrow();
            assert_eq!(reports.len(), 1);
            let c = String::from_utf8(reports[0].c.clone()).expect("C report is UTF-8");
            let decision =
                String::from_utf8(reports[0].decision.clone()).expect("decision report is UTF-8");
            assert!(c.contains("# failure_code=NOT_STARTED_PREFLIGHT\n"));
            assert!(!c.contains("# failure_code=NOT_STARTED_CARGO_IDENTITY\n"));
            assert!(decision.contains("# fixture_c_failure_class=NOT_STARTED_PREFLIGHT\n"));
            assert!(decision.contains("# docker_attempt_count=0\n"));
            assert!(decision.contains("# docker_completion_count=0\n"));
            assert!(decision.contains("# docker_cidfile_count=0\n"));
            assert!(decision.contains("# docker_owned_container_count=0\n"));
            assert!(decision.contains("# docker_cleanup_required=false\n"));
            assert!(decision.contains("# docker_all_recorded_ids_absent=true\n"));
            assert!(decision.contains("# docker_label_set_empty=true\n"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn orchestration_non_identity_pre_spawn_uncertainty_never_publishes_or_cleans() {
        for mode in PreSpawnFailureMode::ALL {
            for observation in [
                PostFailureLabelObservation::QueryFailure,
                PostFailureLabelObservation::NonemptyMatch,
                PostFailureLabelObservation::Malformed,
                PostFailureLabelObservation::Abnormal,
            ] {
                let repository = PreflightTestRepository::new(true);
                let mut runtime = OrchestrationRuntime::new(&repository);
                let marker = repository
                    .root
                    .join(format!("pre-spawn-child-marker-{mode:?}-{observation:?}"));
                runtime.configure_pre_spawn_failure(mode, &marker);
                runtime.post_failure_label_observation = observation;

                assert!(
                    runtime.run(&repository).is_err(),
                    "{mode:?} with {observation:?} must fail closed"
                );
                assert!(runtime.launches.borrow().is_empty());
                assert!(runtime.published_reports.borrow().is_empty());
                assert!(
                    !marker.exists(),
                    "{mode:?} with {observation:?} never starts Cargo"
                );
                assert_eq!(runtime.label_queries.get(), 2);
                assert_eq!(runtime.labels.borrow().len(), 2);
                let (_, _, receipts) = runtime.scratch_paths();
                assert_eq!(
                    fs::read_dir(receipts)
                        .expect("the private receipt directory remains readable")
                        .count(),
                    0,
                    "{mode:?} with {observation:?} has zero fixture-child receipts"
                );
                assert!(!runtime.calls().iter().any(|call| {
                    matches!(
                        call.as_str(),
                        "fixture-c-launch"
                            | "docker-inspect-ownership"
                            | "docker-inspect-absent"
                            | "docker-stop"
                            | "docker-kill"
                            | "docker-remove"
                            | "portability"
                            | "target-vacancy"
                            | "publish"
                    )
                }));
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn orchestration_uncertain_post_label_observation_never_publishes_or_cleans() {
        for mutation in CargoLaunchMutation::ALL {
            for observation in [
                PostFailureLabelObservation::QueryFailure,
                PostFailureLabelObservation::NonemptyMatch,
                PostFailureLabelObservation::Malformed,
                PostFailureLabelObservation::Abnormal,
            ] {
                let repository = PreflightTestRepository::new(true);
                let mut runtime = OrchestrationRuntime::new(&repository);
                let marker = repository.root.join(format!(
                    "post-label-cargo-child-marker-{mutation:?}-{observation:?}"
                ));
                runtime.configure_cargo_launch_mutation(mutation, &marker);
                runtime.post_failure_label_observation = observation;

                assert!(
                    runtime.run(&repository).is_err(),
                    "{mutation:?} with {observation:?} must fail closed"
                );
                assert!(runtime.launches.borrow().is_empty());
                assert!(runtime.published_reports.borrow().is_empty());
                assert!(
                    !marker.exists(),
                    "{mutation:?} with {observation:?} must not start Cargo"
                );
                assert_eq!(runtime.label_queries.get(), 2);
                assert_eq!(runtime.labels.borrow().len(), 2);
                assert!(runtime.labels.borrow().iter().all(|label| {
                    label
                        == "org.powerscope.day5.run=safe-label_1.0.000102030405060708090a0b0c0d0e0f"
                }));
                let (_, _, receipts) = runtime.scratch_paths();
                assert_eq!(
                    fs::read_dir(receipts)
                        .expect("the private receipt directory remains readable")
                        .count(),
                    0,
                    "{mutation:?} with {observation:?} has zero fixture-child receipts"
                );
                let calls = runtime.calls();
                assert!(calls.contains(&"docker-list-label-2".into()));
                assert!(!calls.iter().any(|call| {
                    matches!(
                        call.as_str(),
                        "fixture-c-launch"
                            | "docker-inspect-ownership"
                            | "docker-inspect-absent"
                            | "docker-stop"
                            | "docker-kill"
                            | "docker-remove"
                            | "portability"
                            | "target-vacancy"
                            | "publish"
                    )
                }));
            }
        }
    }

    #[test]
    fn orchestration_receipt_creation_hazards_publish_safe_invalid_after_exact_absence() {
        for hazard in [
            ReceiptPrelaunchHazard::OccupiedLeaf,
            ReceiptPrelaunchHazard::UnsafePermissions,
        ] {
            let repository = PreflightTestRepository::new(true);
            let mut runtime = OrchestrationRuntime::new(&repository);
            runtime.receipt_prelaunch_hazard = hazard;

            let completion = runtime
                .run(&repository)
                .expect("a post-query receipt preparation failure is safely publishable");

            assert_eq!(completion.decision, GateDecision::Invalid);
            assert_eq!(runtime.launches.borrow().len(), 0);
            assert_eq!(runtime.published_reports.borrow().len(), 1);
            assert_eq!(runtime.labels.borrow().len(), 2);
            assert!(runtime.calls().contains(&"docker-list-label-2".into()));
            assert!(!runtime.calls().iter().any(|call| {
                matches!(
                    call.as_str(),
                    "docker-inspect-ownership"
                        | "docker-inspect-absent"
                        | "docker-stop"
                        | "docker-kill"
                        | "docker-remove"
                )
            }));
        }
    }

    #[test]
    fn orchestration_fixture_c_tool_and_shim_failures_publish_safe_invalid_before_label() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        fs::remove_file(repository.bin.join("cargo"))
            .expect("the fake Cargo executable is removed after A/B preflight");

        let completion = runtime
            .run(&repository)
            .expect("a Cargo resolution failure has no derived ownership label");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert!(runtime.labels.borrow().is_empty());
        assert!(runtime.launches.borrow().is_empty());
        assert_eq!(runtime.published_reports.borrow().len(), 1);

        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        fs::remove_file(repository.bin.join("docker"))
            .expect("the fake Docker executable is removed after A/B preflight");

        let completion = runtime
            .run(&repository)
            .expect("a Cargo or Docker resolution failure has no derived ownership label");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert!(runtime.labels.borrow().is_empty());
        assert!(runtime.launches.borrow().is_empty());
        assert_eq!(runtime.published_reports.borrow().len(), 1);

        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        fs::remove_file(repository.root.join("tools/day5/docker"))
            .expect("the reviewed shim is removed after initial preflight");

        let completion = runtime
            .run(&repository)
            .expect("a shim inventory failure has no derived ownership label");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert!(runtime.labels.borrow().is_empty());
        assert!(runtime.launches.borrow().is_empty());
        assert_eq!(runtime.published_reports.borrow().len(), 1);
    }

    #[test]
    fn orchestration_not_started_interruptions_preserve_attempted_results_and_publish_invalid() {
        for (after_process, forbidden) in [(1, "synthetic-B"), (2, "fixture-c-launch")] {
            let repository = PreflightTestRepository::new(true);
            let mut runtime = OrchestrationRuntime::new(&repository);
            runtime.interrupt_after_process = Some(after_process);

            let completion = runtime
                .run(&repository)
                .expect("a fully reaped NotStarted interruption is safely publishable");

            assert_eq!(completion.decision, GateDecision::Invalid);
            assert!(
                !runtime.calls().iter().any(|call| call == forbidden),
                "the interruption after A/B prevents `{forbidden}`"
            );
            assert_eq!(runtime.launches.borrow().len(), 0);
            assert_eq!(runtime.published_reports.borrow().len(), 1);
            let reports = runtime.published_reports.borrow();
            let a = String::from_utf8(reports[0].a.clone()).expect("A report is UTF-8");
            let b = String::from_utf8(reports[0].b.clone()).expect("B report is UTF-8");
            let c = String::from_utf8(reports[0].c.clone()).expect("C report is UTF-8");
            assert!(a.contains("# completeness=COMPLETE\n"));
            assert!(a.contains("# verdict=PASS\n"));
            if after_process == 1 {
                assert!(b.contains("# completeness=INVALID\n"));
                assert!(b.contains("# fresh_frozen_reproduction=UNAVAILABLE\n"));
            } else {
                assert!(b.contains("# completeness=COMPLETE\n"));
                assert!(b.contains("# verdict=PASS\n"));
            }
            assert!(c.contains("# status=INVALID\n"));
            if after_process == 2 {
                assert!(
                    runtime.calls().contains(&"source-identity-2".into()),
                    "the post-B source identity check precedes the final C interruption check"
                );
            }
        }
    }

    #[test]
    fn orchestration_pre_a_interruption_never_starts_or_publishes() {
        let repository = PreflightTestRepository::new(true);
        let runtime = OrchestrationRuntime::new(&repository);
        let interrupted = AtomicBool::new(true);

        let result =
            run_week_one_gate_with_interruption(&runtime, repository.request(), &interrupted);

        assert!(matches!(result, Err(GateRunError::Process(_))));
        assert_eq!(runtime.calls(), ["initial-preflight"]);
        assert!(runtime.launches.borrow().is_empty());
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_started_interruption_publishes_only_after_cleanup_proof() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.interrupt_during_fixture_c = true;

        let completion = runtime
            .run(&repository)
            .expect("a reaped and cleaned Started interruption is safely publishable");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
        assert!(runtime.calls().contains(&"docker-list-label-2".into()));

        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.interrupt_during_fixture_c = true;
        runtime.cleanup_unprovable = true;

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Evidence(_))));
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_started_proven_empty_launch_failure_cleans_then_publishes_invalid() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::LaunchErrorProven;

        let completion = runtime
            .run(&repository)
            .expect("a fixed C launch-call failure is classified after cleanup");

        assert_eq!(completion.decision, GateDecision::Invalid);
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert_eq!(runtime.published_reports.borrow().len(), 1);
        let calls = runtime.calls();
        assert!(
            calls.iter().position(|call| call == "docker-list-label-2")
                > calls.iter().position(|call| call == "fixture-c-launch"),
            "the started launch failure enters union cleanup before publication"
        );
    }

    #[test]
    fn orchestration_started_unproven_launch_failure_cleans_but_never_publishes() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.fixture_c_mode = FixtureCMode::LaunchErrorUnproven;

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Process(_))));
        assert_eq!(runtime.launches.borrow().len(), 1);
        assert!(runtime.calls().contains(&"docker-list-label-2".into()));
        assert!(
            !runtime.calls().contains(&"source-identity-1".into()),
            "unproven C host reaping stops before final source identity"
        );
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn fixture_c_launch_outcome_marks_only_completed_processes_as_proven() {
        let completed = fixture_c_launch_outcome(FixtureCExecutionOutcome::Started(Ok(
            normal_process_output(Vec::new()),
        )));
        assert!(matches!(completed, FixtureCLaunchOutcome::Completed(_)));
        assert_eq!(completed.host_reap(), HostProcessReap::Proven);

        let escaped = fixture_c_launch_outcome(FixtureCExecutionOutcome::Started(Err(
            GateRunError::Process("escaped descendant retained a pipe".into()),
        )));
        assert!(matches!(
            escaped,
            FixtureCLaunchOutcome::Failed {
                host_reap: HostProcessReap::Unproven,
                ..
            }
        ));
        assert_eq!(escaped.host_reap(), HostProcessReap::Unproven);
    }

    #[test]
    fn orchestration_derived_label_query_failure_never_publishes() {
        let repository = PreflightTestRepository::new(true);
        let mut runtime = OrchestrationRuntime::new(&repository);
        runtime.prelaunch_label_query_failure = true;

        let result = runtime.run(&repository);

        assert!(matches!(result, Err(GateRunError::Evidence(_))));
        assert_eq!(runtime.labels.borrow().len(), 1);
        assert!(runtime.launches.borrow().is_empty());
        assert!(runtime.published_reports.borrow().is_empty());
    }

    #[test]
    fn orchestration_same_human_label_gets_distinct_tokens_and_never_queries_other_ownership() {
        let first_repository = PreflightTestRepository::new(true);
        let first = OrchestrationRuntime::new(&first_repository);
        first
            .run(&first_repository)
            .expect("the first fake attempt completes");
        let first_label = first.labels.borrow()[0].clone();

        let second_repository = PreflightTestRepository::new(true);
        let second = OrchestrationRuntime::new(&second_repository);
        *second.random_values.borrow_mut() = VecDeque::from([Ok(vec![0xa5; 16])]);
        second
            .run(&second_repository)
            .expect("the second fake attempt completes");
        let second_labels = second.labels.borrow().clone();

        assert_ne!(first_label, second_labels[0]);
        assert!(second_labels.iter().all(|label| label == &second_labels[0]));
        assert!(
            !second_labels.iter().any(|label| label == &first_label),
            "the second cleanup cannot enumerate the first attempt's ownership value"
        );
    }

    #[test]
    fn cli_final_lines_are_plain_and_never_include_private_error_details() {
        for (decision, expected_stdout) in [
            (GateDecision::Go, "PowerScope week-one gate decision: GO"),
            (
                GateDecision::Kill,
                "PowerScope week-one gate decision: KILL",
            ),
        ] {
            let (actual_decision, stdout, stderr) =
                super::cli_result_lines(Ok(super::RunCompletion {
                    decision,
                    published: Vec::new(),
                }));
            assert_eq!(actual_decision, decision);
            assert_eq!(stdout, Some(expected_stdout));
            assert_eq!(stderr, None);
        }

        let (decision, stdout, stderr) = super::cli_result_lines(Err(GateRunError::Preflight(
            "private /Users/example/path token=0123456789abcdef0123456789abcdef".into(),
        )));
        assert_eq!(decision, GateDecision::Invalid);
        assert_eq!(stdout, None);
        assert_eq!(stderr, Some("PowerScope week-one gate: INVALID"));

        let (decision, stdout, stderr) = super::cli_result_lines(Ok(super::RunCompletion {
            decision: GateDecision::Invalid,
            published: Vec::new(),
        }));
        assert_eq!(decision, GateDecision::Invalid);
        assert_eq!(stdout, None);
        assert_eq!(stderr, Some("PowerScope week-one gate: INVALID"));
    }
}
