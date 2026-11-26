use crate::{
    gate::{compare_fixture, FixtureComparison, ReferenceMetric},
    netlist::Element,
    parse::parse,
    transient::{TransientSolver, GATE_CONFIG},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::{fs::PermissionsExt, io::AsRawFd, process::CommandExt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    Complete,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureVerdict {
    Pass,
    Fail,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateDecision {
    Go,
    Kill,
    Invalid,
}

pub const A_EXPECTED_ROWS: usize = 1;
pub const A_EXPECTED_GATED: usize = 1;
pub const B_EXPECTED_ROWS: usize = 100;
pub const B_EXPECTED_GATED: usize = 49;
pub const NGSPICE_TIMEOUT: Duration = Duration::from_secs(5 * 60);
pub const FIXTURE_C_TIMEOUT: Duration = Duration::from_secs(45 * 60);
pub const PROCESS_GROUP_TERMINATION_GRACE: Duration = Duration::from_secs(5);
/// The bounded confirmation window after an attempted SIGKILL.
pub const PROCESS_GROUP_SIGKILL_CONFIRMATION_GRACE: Duration = Duration::from_secs(5);
/// The bounded time readers have to notice their stop flag after group cleanup.
pub const PROCESS_READER_STOP_GRACE: Duration = Duration::from_secs(1);
/// Maximum captured bytes per child output stream before the runner reports an
/// explicit process error instead of retaining unbounded hostile output.
pub const PROCESS_OUTPUT_CAPTURE_LIMIT: usize = 8 * 1024 * 1024;
/// Docker controls are short, local daemon calls. Ten seconds covers the
/// reviewed five-second `container stop` grace plus daemon scheduling margin,
/// without borrowing the gate's long fixture deadline.
pub const DOCKER_CONTROL_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NgspiceIdentity {
    pub executable: PathBuf,
    pub package_manager: &'static str,
    pub version: &'static str,
    pub architecture: &'static str,
    pub direct_solver: &'static str,
}

impl NgspiceIdentity {
    pub fn report_fields(&self) -> [(&'static str, &'static str); 4] {
        [
            ("package_manager", self.package_manager),
            ("version", self.version),
            ("architecture", self.architecture),
            ("direct_solver", self.direct_solver),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NgspiceMetric {
    pub node: String,
    pub minimum_volts: f64,
    pub peak_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntheticFixture {
    A,
    B,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrozenAbMetric {
    pub node: String,
    pub minimum_volts: f64,
    pub peak_seconds: f64,
    pub minimum_token: String,
    pub peak_token: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrozenAbReferences {
    pub a: Vec<FrozenAbMetric>,
    pub b: Vec<FrozenAbMetric>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceMismatch {
    pub node: String,
    pub fresh_minimum_volts: f64,
    pub frozen_minimum_volts: f64,
    pub fresh_peak_seconds: f64,
    pub frozen_peak_seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceReproductionFailure {
    pub mismatches: Vec<ReferenceMismatch>,
    pub structural_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreshFrozenReproduction {
    Pass,
    Fail,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticResult {
    pub fixture: SyntheticFixture,
    pub completeness: Completeness,
    pub verdict: FixtureVerdict,
    pub comparison: Option<FixtureComparison>,
    pub fresh_frozen_reproduction: FreshFrozenReproduction,
    pub reference_mismatches: Vec<ReferenceMismatch>,
    pub diagnostics: Vec<String>,
}

impl SyntheticResult {
    pub fn unavailable(fixture: SyntheticFixture, diagnostic: impl Into<String>) -> Self {
        Self {
            fixture,
            completeness: Completeness::Invalid,
            verdict: FixtureVerdict::Invalid,
            comparison: None,
            fresh_frozen_reproduction: FreshFrozenReproduction::Unavailable,
            reference_mismatches: Vec::new(),
            diagnostics: vec![diagnostic.into()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateRunError {
    InvalidRequest(String),
    Preflight(String),
    Process(String),
    Parse(String),
    Evidence(String),
    Publication(String),
}

impl fmt::Display for GateRunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest(message) => write!(formatter, "invalid request: {message}"),
            Self::Preflight(message) => write!(formatter, "preflight failed: {message}"),
            Self::Process(message) => write!(formatter, "process failed: {message}"),
            Self::Parse(message) => write!(formatter, "parse failed: {message}"),
            Self::Evidence(message) => write!(formatter, "evidence failed: {message}"),
            Self::Publication(message) => write!(formatter, "publication failed: {message}"),
        }
    }
}

impl std::error::Error for GateRunError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub timed_out: bool,
    pub interrupted: bool,
    pub required_sigkill: bool,
}

const DAY5_OWNERSHIP_LABEL_KEY: &str = "org.powerscope.day5.run";
const DAY5_OWNERSHIP_INSPECT_FORMAT: &str = "{{index .Config.Labels \"org.powerscope.day5.run\"}}";
const DAY5_REAL_DOCKER_ENV: &str = "POWERSCOPE_REAL_DOCKER";

/// The only Docker control forms permitted after fixture-C launches.  Each
/// variant expands to a complete fixed argument vector; values are validated
/// before they can reach a subprocess argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockerControl<'a> {
    ListByLabel(&'a str),
    InspectOwnership(&'a str),
    Stop(&'a str),
    Kill(&'a str),
    Remove(&'a str),
    InspectAbsent(&'a str),
}

impl DockerControl<'_> {
    fn arguments(self) -> Result<Vec<OsString>, GateRunError> {
        let fixed = |arguments: &[&str]| {
            arguments
                .iter()
                .map(OsString::from)
                .collect::<Vec<OsString>>()
        };
        match self {
            Self::ListByLabel(label) => {
                validate_full_ownership_label(label)?;
                Ok(fixed(&[
                    "container",
                    "ls",
                    "--all",
                    "--quiet",
                    "--filter",
                    &format!("label={label}"),
                ]))
            }
            Self::InspectOwnership(id) => {
                let id = ContainerId::parse(id)?;
                Ok(fixed(&[
                    "container",
                    "inspect",
                    "--format",
                    DAY5_OWNERSHIP_INSPECT_FORMAT,
                    id.as_str(),
                ]))
            }
            Self::Stop(id) => {
                let id = ContainerId::parse(id)?;
                Ok(fixed(&["container", "stop", "--time", "5", id.as_str()]))
            }
            Self::Kill(id) => {
                let id = ContainerId::parse(id)?;
                Ok(fixed(&["container", "kill", id.as_str()]))
            }
            Self::Remove(id) => {
                let id = ContainerId::parse(id)?;
                Ok(fixed(&["container", "rm", "--force", id.as_str()]))
            }
            Self::InspectAbsent(id) => {
                let id = ContainerId::parse(id)?;
                Ok(fixed(&[
                    "container",
                    "ls",
                    "--all",
                    "--quiet",
                    "--filter",
                    &format!("id={}", id.as_str()),
                ]))
            }
        }
    }
}

fn validate_ownership_value(value: &str) -> Result<(), GateRunError> {
    let (run_label, token) = value.rsplit_once('.').ok_or_else(|| {
        GateRunError::Evidence("Docker ownership value has no attempt token".into())
    })?;
    if run_label.is_empty()
        || !run_label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(GateRunError::Evidence(
            "Docker ownership value has an unsafe run label".into(),
        ));
    }
    if token.len() != 32
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(GateRunError::Evidence(
            "Docker ownership value has an invalid attempt token".into(),
        ));
    }
    Ok(())
}

fn validate_full_ownership_label(label: &str) -> Result<(), GateRunError> {
    let prefix = format!("{DAY5_OWNERSHIP_LABEL_KEY}=");
    let value = label
        .strip_prefix(&prefix)
        .ok_or_else(|| GateRunError::Evidence("Docker ownership label has the wrong key".into()))?;
    validate_ownership_value(value)
}

/// The Docker daemon is deliberately given a single captured, sanitized base
/// environment for every day-five boundary. Fixture C adds its six reviewed
/// entries on top of this same base; controls add no Docker-specific entries.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DockerDaemonEnvironment {
    base: Vec<(OsString, OsString)>,
}

impl DockerDaemonEnvironment {
    fn capture() -> Self {
        Self::from_inherited(std::env::vars_os())
    }

    fn from_inherited<I>(inherited: I) -> Self
    where
        I: IntoIterator<Item = (OsString, OsString)>,
    {
        let mut base = BTreeMap::new();
        for (name, value) in inherited {
            if !docker_daemon_excludes_inherited_environment(&name) && name != OsStr::new("LC_ALL")
            {
                base.insert(name, value);
            }
        }
        // Locale behavior is explicit and identical for Docker controls and
        // the fixed fixture-C shim, regardless of the parent process locale.
        base.insert(OsString::from("LC_ALL"), OsString::from("C"));
        Self {
            base: base.into_iter().collect(),
        }
    }
}

fn docker_daemon_excludes_inherited_environment(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with("DOCKER_") || name.starts_with("COMPOSE_") || name.starts_with("POWERSCOPE_")
}

mod resolved_docker {
    use super::*;

    /// An already resolved Docker executable. Its path stays private to this
    /// module, where the reviewed control boundary is its only process target.
    /// It cannot become a general process target or be serialized by Task 6.
    #[derive(Clone)]
    pub struct ResolvedDocker {
        executable: PathBuf,
        daemon_environment: DockerDaemonEnvironment,
    }

    impl ResolvedDocker {
        pub fn resolve(real_docker: &Path) -> Result<Self, GateRunError> {
            Self::resolve_with_daemon_environment(real_docker, DockerDaemonEnvironment::capture())
        }

        #[cfg(test)]
        pub(super) fn resolve_with_inherited_environment_for_test<I>(
            real_docker: &Path,
            inherited: I,
        ) -> Result<Self, GateRunError>
        where
            I: IntoIterator<Item = (OsString, OsString)>,
        {
            Self::resolve_with_daemon_environment(
                real_docker,
                DockerDaemonEnvironment::from_inherited(inherited),
            )
        }

        fn resolve_with_daemon_environment(
            real_docker: &Path,
            daemon_environment: DockerDaemonEnvironment,
        ) -> Result<Self, GateRunError> {
            if !real_docker.is_absolute() {
                return Err(GateRunError::Evidence(
                    "resolved Docker executable is not absolute".into(),
                ));
            }
            let resolved = fs::canonicalize(real_docker).map_err(|error| {
                GateRunError::Evidence(format!("could not resolve real Docker executable: {error}"))
            })?;
            let metadata = fs::metadata(&resolved).map_err(|error| {
                GateRunError::Evidence(format!("could not inspect real Docker executable: {error}"))
            })?;
            if !metadata.is_file() {
                return Err(GateRunError::Evidence(
                    "real Docker executable is not a regular file".into(),
                ));
            }
            #[cfg(unix)]
            if metadata.permissions().mode() & 0o111 == 0 {
                return Err(GateRunError::Evidence(
                    "real Docker executable is not executable".into(),
                ));
            }
            Ok(Self {
                executable: resolved,
                daemon_environment,
            })
        }
    }

    /// Run one reviewed Docker control command with the bounded process-group
    /// runner, no shell, and no dynamically assembled command string. This is
    /// the sole process spawn for the resolved real-Docker executable.
    pub fn run_docker_control(
        docker: &ResolvedDocker,
        control: DockerControl<'_>,
    ) -> Result<ProcessOutput, GateRunError> {
        let arguments = control.arguments()?;
        let uninterrupted = AtomicBool::new(false);
        let mut no_post_spawn_failure = || Ok(());
        let output = run_process_group_with_post_spawn_hook_with_environment_policy(
            &docker.executable,
            &arguments,
            Path::new("/"),
            &[],
            DOCKER_CONTROL_TIMEOUT,
            &uninterrupted,
            ProcessEnvironmentPolicy::SanitizedDockerDaemon(&docker.daemon_environment),
            &mut no_post_spawn_failure,
        )?;
        reject_abnormal_docker_control_completion(output)
    }

    const FIXTURE_C_CARGO_ARGUMENTS_WITH_OUTPUT: [&str; 9] = [
        "test",
        "--release",
        "--test",
        "fixture_c_openroad",
        "fixture_c_static_gate",
        "--",
        "--ignored",
        "--exact",
        "--nocapture",
    ];

    /// The safe, inspectable portion of the sole fixture-C child launch.
    /// It deliberately contains names, not environment values, so a fake
    /// runtime can assert the boundary without observing the real Docker path.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FixtureCLaunchMetadata {
        pub cargo_arguments: Vec<OsString>,
        pub environment_names: Vec<OsString>,
        pub timeout: Duration,
    }

    /// A one-use capability for the exact ignored fixture-C cargo test.  The
    /// real Docker executable remains private here and is only rendered into
    /// the shim environment at the moment this fixed request is executed.
    pub struct FixtureCLaunchRequest {
        cargo: PathBuf,
        cargo_recheck: Box<dyn FnOnce(&Path) -> Result<(), GateRunError>>,
        docker: ResolvedDocker,
        cwd: PathBuf,
        raw_directory: PathBuf,
        compact_evidence: PathBuf,
        ownership_value: String,
        receipts_directory: PathBuf,
        child_path: OsString,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FixtureCPreSpawnCause {
        CargoIdentity,
        Preflight,
    }

    #[derive(Debug)]
    pub enum FixtureCExecutionOutcome {
        NotStarted {
            cause: FixtureCPreSpawnCause,
            error: GateRunError,
        },
        Started(Result<ProcessOutput, GateRunError>),
    }

    fn fixture_c_workspace_relative_child_output(
        workspace: &Path,
        absolute_path: &Path,
        description: &str,
    ) -> Result<OsString, GateRunError> {
        let relative = absolute_path.strip_prefix(workspace).map_err(|_| {
            GateRunError::Preflight(format!("{description} is outside the fixture-C workspace"))
        })?;
        if relative.as_os_str().is_empty()
            || relative.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            return Err(GateRunError::Preflight(format!(
                "{description} is not a safe workspace-relative path"
            )));
        }
        let rendered = relative.to_str().ok_or_else(|| {
            GateRunError::Preflight(format!(
                "{description} is not valid UTF-8 for fixture-C evidence"
            ))
        })?;
        if rendered.chars().any(char::is_control) {
            return Err(GateRunError::Preflight(format!(
                "{description} contains a control character"
            )));
        }
        Ok(relative.as_os_str().to_os_string())
    }

    impl FixtureCLaunchRequest {
        #[allow(clippy::too_many_arguments)]
        pub fn new<F>(
            cargo: PathBuf,
            cargo_recheck: F,
            docker: ResolvedDocker,
            cwd: PathBuf,
            raw_directory: PathBuf,
            compact_evidence: PathBuf,
            ownership_value: String,
            receipts_directory: PathBuf,
            child_path: OsString,
        ) -> Result<Self, GateRunError>
        where
            F: FnOnce(&Path) -> Result<(), GateRunError> + 'static,
        {
            for (description, path) in [
                ("fixture-C cargo executable", &cargo),
                ("fixture-C workspace", &cwd),
                ("fixture-C raw directory", &raw_directory),
                ("fixture-C compact evidence", &compact_evidence),
                ("fixture-C receipt directory", &receipts_directory),
            ] {
                if !path.is_absolute() {
                    return Err(GateRunError::Preflight(format!(
                        "{description} is not absolute"
                    )));
                }
            }
            validate_ownership_value(&ownership_value)?;
            if child_path.is_empty() {
                return Err(GateRunError::Preflight(
                    "fixture-C child PATH is empty".into(),
                ));
            }
            Ok(Self {
                cargo,
                cargo_recheck: Box::new(cargo_recheck),
                docker,
                cwd,
                raw_directory,
                compact_evidence,
                ownership_value,
                receipts_directory,
                child_path,
            })
        }

        pub fn metadata(&self) -> FixtureCLaunchMetadata {
            FixtureCLaunchMetadata {
                cargo_arguments: FIXTURE_C_CARGO_ARGUMENTS_WITH_OUTPUT
                    .iter()
                    .map(OsString::from)
                    .collect(),
                environment_names: [
                    "POWERSCOPE_FIXTURE_C_RAW_DIR",
                    "POWERSCOPE_FIXTURE_C_EVIDENCE",
                    "POWERSCOPE_DAY5_DOCKER_LABEL",
                    "POWERSCOPE_DAY5_DOCKER_RECEIPTS",
                    DAY5_REAL_DOCKER_ENV,
                    "PATH",
                ]
                .into_iter()
                .map(OsString::from)
                .collect(),
                timeout: FIXTURE_C_TIMEOUT,
            }
        }

        /// Consume the opaque request at the only real fixture-C process
        /// boundary. There is no environment/path getter for callers.
        pub fn execute_system<F>(
            self,
            interrupted: &AtomicBool,
            mut before_spawn: F,
        ) -> FixtureCExecutionOutcome
        where
            F: FnMut(),
        {
            let Self {
                cargo,
                cargo_recheck,
                docker,
                cwd,
                raw_directory,
                compact_evidence,
                ownership_value,
                receipts_directory,
                child_path,
            } = self;
            let raw_child_output = match fixture_c_workspace_relative_child_output(
                &cwd,
                &raw_directory,
                "fixture-C raw directory",
            ) {
                Ok(output) => output,
                Err(error) => {
                    return FixtureCExecutionOutcome::NotStarted {
                        cause: FixtureCPreSpawnCause::Preflight,
                        error,
                    };
                }
            };
            let evidence_child_output = match fixture_c_workspace_relative_child_output(
                &cwd,
                &compact_evidence,
                "fixture-C compact evidence",
            ) {
                Ok(output) => output,
                Err(error) => {
                    return FixtureCExecutionOutcome::NotStarted {
                        cause: FixtureCPreSpawnCause::Preflight,
                        error,
                    };
                }
            };
            let ResolvedDocker {
                executable,
                daemon_environment,
            } = docker;
            let arguments = FIXTURE_C_CARGO_ARGUMENTS_WITH_OUTPUT
                .iter()
                .map(OsString::from)
                .collect::<Vec<_>>();
            let environment = [
                (
                    OsString::from("POWERSCOPE_FIXTURE_C_RAW_DIR"),
                    raw_child_output,
                ),
                (
                    OsString::from("POWERSCOPE_FIXTURE_C_EVIDENCE"),
                    evidence_child_output,
                ),
                (
                    OsString::from("POWERSCOPE_DAY5_DOCKER_LABEL"),
                    OsString::from(ownership_value),
                ),
                (
                    OsString::from("POWERSCOPE_DAY5_DOCKER_RECEIPTS"),
                    receipts_directory.into_os_string(),
                ),
                (
                    OsString::from(DAY5_REAL_DOCKER_ENV),
                    executable.into_os_string(),
                ),
                (OsString::from("PATH"), child_path),
            ];
            if let Err(error) = cargo_recheck(&cargo) {
                return FixtureCExecutionOutcome::NotStarted {
                    cause: FixtureCPreSpawnCause::CargoIdentity,
                    error,
                };
            }
            let mut started = false;
            let mut after_spawn = || {
                started = true;
                before_spawn();
                Ok(())
            };
            let result = run_fixture_c_process(
                &cargo,
                &arguments,
                &cwd,
                &environment,
                FIXTURE_C_TIMEOUT,
                interrupted,
                &daemon_environment,
                &mut after_spawn,
            );
            if started {
                FixtureCExecutionOutcome::Started(result)
            } else {
                let error = match result {
                    Ok(output) if output.interrupted => GateRunError::Process(
                        "fixture-C launch was interrupted before OS spawn".into(),
                    ),
                    Ok(_) => GateRunError::Process(
                        "fixture-C process runner returned before recording OS spawn".into(),
                    ),
                    Err(error) => error,
                };
                FixtureCExecutionOutcome::NotStarted {
                    cause: FixtureCPreSpawnCause::Preflight,
                    error,
                }
            }
        }
    }
}

pub use resolved_docker::{
    run_docker_control, FixtureCExecutionOutcome, FixtureCLaunchMetadata, FixtureCLaunchRequest,
    FixtureCPreSpawnCause, ResolvedDocker,
};

fn reject_abnormal_docker_control_completion(
    output: ProcessOutput,
) -> Result<ProcessOutput, GateRunError> {
    let mut abnormal = Vec::new();
    if output.timed_out {
        abnormal.push("timed out");
    }
    if output.interrupted {
        abnormal.push("was interrupted");
    }
    if output.required_sigkill {
        abnormal.push("required SIGKILL");
    }
    if abnormal.is_empty() {
        Ok(output)
    } else {
        Err(GateRunError::Process(format!(
            "Docker control command did not complete normally: {}",
            abnormal.join(", ")
        )))
    }
}

fn checked_source_text(root: &Path, relative: &str) -> Result<String, GateRunError> {
    fs::read_to_string(root.join(relative)).map_err(|error| {
        GateRunError::Evidence(format!(
            "could not read day-5 source inventory {relative}: {error}"
        ))
    })
}

fn skip_rust_lexeme(bytes: &[u8], index: usize) -> Option<usize> {
    match bytes.get(index..index + 2) {
        Some(b"//") => Some(
            bytes[index + 2..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |offset| index + 2 + offset + 1),
        ),
        Some(b"/*") => {
            let mut cursor = index + 2;
            let mut depth = 1_usize;
            while cursor + 1 < bytes.len() {
                match &bytes[cursor..cursor + 2] {
                    b"/*" => {
                        depth += 1;
                        cursor += 2;
                    }
                    b"*/" => {
                        depth -= 1;
                        cursor += 2;
                        if depth == 0 {
                            return Some(cursor);
                        }
                    }
                    _ => cursor += 1,
                }
            }
            Some(bytes.len())
        }
        _ => match bytes.get(index) {
            Some(b'"') => {
                let mut cursor = index + 1;
                while cursor < bytes.len() {
                    match bytes[cursor] {
                        b'\\' => cursor += 2,
                        b'"' => return Some(cursor + 1),
                        _ => cursor += 1,
                    }
                }
                Some(bytes.len())
            }
            Some(b'\'')
                if bytes.get(index + 1) == Some(&b'\\') || bytes.get(index + 2) == Some(&b'\'') =>
            {
                let mut cursor = index + 1;
                while cursor < bytes.len() {
                    match bytes[cursor] {
                        b'\\' => cursor += 2,
                        b'\'' => return Some(cursor + 1),
                        _ => cursor += 1,
                    }
                }
                Some(bytes.len())
            }
            Some(b'r') | Some(b'b')
                if bytes.get(index) == Some(&b'r')
                    || (bytes.get(index) == Some(&b'b') && bytes.get(index + 1) == Some(&b'r')) =>
            {
                let raw_start = if bytes[index] == b'b' {
                    index + 1
                } else {
                    index
                };
                let mut quote = raw_start + 1;
                while bytes.get(quote) == Some(&b'#') {
                    quote += 1;
                }
                if bytes.get(quote) != Some(&b'"') {
                    return None;
                }
                let hashes = quote - raw_start - 1;
                let mut cursor = quote + 1;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'"'
                        && bytes.get(cursor + 1..cursor + 1 + hashes)
                            == Some(&bytes[raw_start + 1..quote])
                    {
                        return Some(cursor + 1 + hashes);
                    }
                    cursor += 1;
                }
                Some(bytes.len())
            }
            _ => None,
        },
    }
}

fn matching_rust_delimiter(
    source: &str,
    open: usize,
    opening: u8,
    closing: u8,
    context: &str,
) -> Result<usize, GateRunError> {
    let bytes = source.as_bytes();
    if bytes.get(open) != Some(&opening) {
        return Err(GateRunError::Evidence(format!(
            "day-5 source inventory cannot parse `{context}`"
        )));
    }
    let mut cursor = open;
    let mut depth = 0_usize;
    while cursor < bytes.len() {
        if let Some(next) = skip_rust_lexeme(bytes, cursor) {
            cursor = next;
            continue;
        }
        match bytes[cursor] {
            byte if byte == opening => depth += 1,
            byte if byte == closing => {
                depth = depth.checked_sub(1).ok_or_else(|| {
                    GateRunError::Evidence(format!(
                        "day-5 source inventory has unmatched delimiters in `{context}`"
                    ))
                })?;
                if depth == 0 {
                    return Ok(cursor);
                }
            }
            _ => {}
        }
        cursor += 1;
    }
    Err(GateRunError::Evidence(format!(
        "day-5 source inventory has an unterminated `{context}` body"
    )))
}

fn next_code_token(source: &str, start: usize, token: &str) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut cursor = start;
    while cursor < bytes.len() {
        if let Some(next) = skip_rust_lexeme(bytes, cursor) {
            cursor = next;
            continue;
        }
        if source[cursor..].starts_with(token) {
            return Some(cursor);
        }
        cursor += 1;
    }
    None
}

fn skip_ascii_whitespace(source: &str, mut cursor: usize) -> usize {
    while source
        .as_bytes()
        .get(cursor)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        cursor += 1;
    }
    cursor
}

fn production_source_without_test_modules(source: &str) -> Result<String, GateRunError> {
    let mut production = String::with_capacity(source.len());
    let mut kept_from = 0_usize;
    let mut search_from = 0_usize;
    while let Some(attribute) = next_code_token(source, search_from, "#[cfg(test)]") {
        let mut cursor = skip_ascii_whitespace(source, attribute + "#[cfg(test)]".len());
        if !source[cursor..].starts_with("mod")
            || source
                .as_bytes()
                .get(cursor + 3)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            search_from = attribute + "#[cfg(test)]".len();
            continue;
        }
        cursor = skip_ascii_whitespace(source, cursor + 3);
        let module_start = cursor;
        while source
            .as_bytes()
            .get(cursor)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            cursor += 1;
        }
        if cursor == module_start {
            search_from = attribute + "#[cfg(test)]".len();
            continue;
        }
        cursor = skip_ascii_whitespace(source, cursor);
        if source.as_bytes().get(cursor) != Some(&b'{') {
            search_from = attribute + "#[cfg(test)]".len();
            continue;
        }
        let end = matching_rust_delimiter(source, cursor, b'{', b'}', "cfg(test) module")?;
        production.push_str(&source[kept_from..attribute]);
        kept_from = end + 1;
        search_from = kept_from;
    }
    production.push_str(&source[kept_from..]);
    Ok(production)
}

fn source_function_body<'a>(source: &'a str, signature: &str) -> Result<&'a str, GateRunError> {
    let start = source.find(signature).ok_or_else(|| {
        GateRunError::Evidence(format!("day-5 source inventory is missing `{signature}`"))
    })?;
    let open = source[start..].find('{').ok_or_else(|| {
        GateRunError::Evidence(format!("day-5 source inventory cannot parse `{signature}`"))
    })? + start;
    let end = matching_rust_delimiter(source, open, b'{', b'}', signature)?;
    Ok(&source[start..=end])
}

fn command_new_arguments<'a>(source: &'a str) -> Result<Vec<&'a str>, GateRunError> {
    let mut arguments = Vec::new();
    let mut cursor = 0_usize;
    while let Some(command) = next_code_token(source, cursor, "Command::new") {
        let open = skip_ascii_whitespace(source, command + "Command::new".len());
        if source.as_bytes().get(open) != Some(&b'(') {
            cursor = command + "Command::new".len();
            continue;
        }
        let close = matching_rust_delimiter(source, open, b'(', b')', "Command::new")?;
        arguments.push(source[open + 1..close].trim());
        cursor = close + 1;
    }
    Ok(arguments)
}

fn code_token_count(source: &str, token: &str) -> usize {
    let mut count = 0_usize;
    let mut cursor = 0_usize;
    while let Some(found) = next_code_token(source, cursor, token) {
        if is_exact_code_token(source, found, token) {
            count += 1;
        }
        cursor = found + token.len();
    }
    count
}

fn is_exact_code_token(source: &str, found: usize, token: &str) -> bool {
    let token_starts_identifier = token
        .as_bytes()
        .first()
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let token_ends_identifier = token
        .as_bytes()
        .last()
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let before_is_identifier = token_starts_identifier
        && found
            .checked_sub(1)
            .and_then(|index| source.as_bytes().get(index))
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let after_is_identifier = token_ends_identifier
        && source
            .as_bytes()
            .get(found + token.len())
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    !before_is_identifier && !after_is_identifier
}

fn code_function_call_count(source: &str, function: &str) -> usize {
    let mut count = 0_usize;
    let mut cursor = 0_usize;
    while let Some(found) = next_code_token(source, cursor, function) {
        cursor = found + function.len();
        if !is_exact_code_token(source, found, function) {
            continue;
        }
        let before = source[..found].trim_end();
        if before.ends_with("fn") {
            continue;
        }
        let open = skip_ascii_whitespace(source, cursor);
        if source.as_bytes().get(open) == Some(&b'(') {
            count += 1;
        }
    }
    count
}

fn require_exact_function_call_inventory(
    source: &str,
    relative: &str,
    function: &str,
    expected_references: usize,
    expected_calls: usize,
) -> Result<(), GateRunError> {
    if code_token_count(source, function) != expected_references
        || code_function_call_count(source, function) != expected_calls
    {
        return Err(GateRunError::Evidence(format!(
            "day-5 source inventory found an unreviewed `{function}` use in {relative}"
        )));
    }
    Ok(())
}

fn require_exact_command_new_inventory(
    source: &str,
    relative: &str,
    expected: &[&str],
) -> Result<(), GateRunError> {
    let actual = command_new_arguments(source)?;
    if actual != expected {
        return Err(GateRunError::Evidence(format!(
            "day-5 source inventory found an unreviewed process spawn in {relative}"
        )));
    }
    if next_code_token(source, 0, "std::process::Command::new").is_some()
        || next_code_token(source, 0, "Command as").is_some()
        || next_code_token(source, 0, "as Command").is_some()
    {
        return Err(GateRunError::Evidence(format!(
            "day-5 source inventory rejects qualified or aliased Command paths in {relative}"
        )));
    }
    Ok(())
}

fn require_exact_source_literal_count(
    source: &str,
    literal: &str,
    expected: usize,
    relative: &str,
) -> Result<(), GateRunError> {
    let quoted = format!("\"{literal}\"");
    if source.matches(&quoted).count() != expected {
        return Err(GateRunError::Evidence(format!(
            "day-5 source inventory found an unreviewed `{literal}` use in {relative}"
        )));
    }
    Ok(())
}

fn reject_unreviewed_docker_spawn_source(
    source: &str,
    relative: &str,
    allowed_argument: Option<&str>,
) -> Result<(), GateRunError> {
    let production = production_source_without_test_modules(source)?;
    for argument in command_new_arguments(&production)? {
        let lower = argument.to_ascii_lowercase();
        if relative.starts_with("src/")
            && matches!(
                argument,
                "\"/bin/sh\""
                    | "\"sh\""
                    | "\"/bin/bash\""
                    | "\"bash\""
                    | "\"/bin/zsh\""
                    | "\"zsh\""
            )
        {
            return Err(GateRunError::Evidence(format!(
                "day-5 source inventory found a shell-built Docker process path in {relative}"
            )));
        }
        if lower.contains("docker") && allowed_argument != Some(argument) {
            return Err(GateRunError::Evidence(format!(
                "day-5 source inventory found an unreviewed Docker spawn in {relative}"
            )));
        }
    }
    Ok(())
}

/// Verify the narrow, reviewed Docker child/control inventory before a
/// fixture-C launch.  It intentionally audits only the currently tracked
/// sources, not dynamically constructed future code.
pub fn verify_day5_shim_inventory(root: &Path) -> Result<(), GateRunError> {
    let root = fs::canonicalize(root).map_err(|error| {
        GateRunError::Evidence(format!("could not canonicalize inventory root: {error}"))
    })?;
    let fixture = checked_source_text(&root, "tests/fixture_c_openroad.rs")?;
    let docker_spawn = "Command::new(\"docker\")";
    if fixture.matches(docker_spawn).count() != 2
        || source_function_body(&fixture, "fn verify_container_digest")?
            .matches(docker_spawn)
            .count()
            != 1
        || source_function_body(&fixture, "fn verify_container_input_hashes")?
            .matches(docker_spawn)
            .count()
            != 1
    {
        return Err(GateRunError::Evidence(
            "fixture-C Docker spawn inventory is not exactly image inspect plus input hash".into(),
        ));
    }
    reject_unreviewed_docker_spawn_source(
        &fixture,
        "tests/fixture_c_openroad.rs",
        Some("\"docker\""),
    )?;

    let openroad = checked_source_text(&root, "tools/openroad")?;
    if openroad.matches("exec docker run").count() != 1
        || openroad.contains("docker-compose")
        || openroad.contains("docker compose")
        || openroad.contains("exec /")
    {
        return Err(GateRunError::Evidence(
            "OpenROAD Docker wrapper inventory is not the reviewed exec docker run form".into(),
        ));
    }

    let runner = checked_source_text(&root, "src/week_one_gate.rs")?;
    let binary = checked_source_text(&root, "src/bin/week_one_gate.rs")?;

    let test_probe = source_function_body(
        &binary,
        "fn real_machine_name_preserving_cargo_version_probe",
    )?;
    if binary
        .matches("fn real_machine_name_preserving_cargo_version_probe")
        .count()
        != 1
        || !binary.contains(
            "#[ignore = \"Step 10 runs this read-only real-machine probe before final-3\"]",
        )
        || code_token_count(test_probe, "Command::new") != 1
        || code_token_count(test_probe, ".arg(") != 1
        || code_token_count(test_probe, ".args(") != 0
        || !test_probe.contains(".arg(\"--version\")")
        || !test_probe.contains("&cargo.launch_path")
        || !test_probe.contains(".starts_with(\"cargo \")")
    {
        return Err(GateRunError::Evidence(
            "day-5 source inventory does not pin the one named test-only Cargo probe".into(),
        ));
    }

    let runner_production = production_source_without_test_modules(&runner)?;
    require_exact_command_new_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        &["command", "\"/bin/ps\""],
    )?;
    require_exact_function_call_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        "run_process_group",
        2,
        1,
    )?;
    require_exact_function_call_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        "run_process_group_with_post_spawn_hook",
        2,
        1,
    )?;
    require_exact_function_call_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        "run_process_group_with_post_spawn_hook_with_environment_policy",
        4,
        3,
    )?;
    require_exact_function_call_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        "run_process_group_unix",
        2,
        1,
    )?;
    require_exact_function_call_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        "run_fixture_c_process",
        2,
        1,
    )?;
    require_exact_function_call_inventory(
        &runner_production,
        "src/week_one_gate.rs",
        "execute_system",
        1,
        0,
    )?;
    require_exact_source_literal_count(
        &runner_production,
        DAY5_REAL_DOCKER_ENV,
        1,
        "src/week_one_gate.rs",
    )?;
    if code_token_count(&runner_production, "DAY5_REAL_DOCKER_ENV") != 5 {
        return Err(GateRunError::Evidence(
            "day-5 runner has an unreviewed real-Docker environment path".into(),
        ));
    }
    if code_token_count(&runner_production, "executable") != 6
        || code_token_count(&runner_production, ".executable") != 1
        || code_token_count(&runner_production, "append_shim_environment") != 0
    {
        return Err(GateRunError::Evidence(
            "day-5 runner exposes an unreviewed Docker path representation".into(),
        ));
    }
    let daemon_environment_filter = source_function_body(
        &runner_production,
        "fn docker_daemon_excludes_inherited_environment",
    )?;
    if !daemon_environment_filter.contains("name.starts_with(\"DOCKER_\")")
        || !daemon_environment_filter.contains("name.starts_with(\"COMPOSE_\")")
        || !daemon_environment_filter.contains("name.starts_with(\"POWERSCOPE_\")")
    {
        return Err(GateRunError::Evidence(
            "day-5 Docker daemon environment does not reject every reviewed inherited prefix"
                .into(),
        ));
    }
    let daemon_environment_builder = source_function_body(&runner_production, "fn from_inherited")?;
    if !daemon_environment_builder.contains("docker_daemon_excludes_inherited_environment")
        || !daemon_environment_builder.contains("OsStr::new(\"LC_ALL\")")
        || !daemon_environment_builder.contains("OsString::from(\"C\")")
    {
        return Err(GateRunError::Evidence(
            "day-5 Docker daemon environment does not retain the reviewed locale policy".into(),
        ));
    }
    let daemon_environment_capture = source_function_body(&runner_production, "fn capture")?;
    if code_token_count(daemon_environment_capture, "std::env::vars_os") != 1 {
        return Err(GateRunError::Evidence(
            "day-5 Docker daemon environment is not captured exactly once".into(),
        ));
    }

    let binary_production = production_source_without_test_modules(&binary)?;
    require_exact_command_new_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        &["&git", "executable"],
    )?;
    require_exact_source_literal_count(
        &binary_production,
        DAY5_REAL_DOCKER_ENV,
        0,
        "src/bin/week_one_gate.rs",
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "checked_probe",
        9,
        8,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "run_process_group",
        0,
        0,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "run_process_group_with_post_spawn_hook",
        0,
        0,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "FixtureCLaunchRequest::new",
        1,
        1,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "fixed_fixture_c_launch_request",
        2,
        1,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "fixture_c_launch_request",
        2,
        1,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "launch_fixture_c",
        3,
        1,
    )?;
    require_exact_function_call_inventory(
        &binary_production,
        "src/bin/week_one_gate.rs",
        "execute_system",
        1,
        1,
    )?;
    if code_token_count(&binary_production, "runtime.launch_fixture_c") != 1 {
        return Err(GateRunError::Evidence(
            "fixture-C runtime launch is not the one reviewed request handoff".into(),
        ));
    }
    if code_token_count(&binary_production, "append_shim_environment") != 0 {
        return Err(GateRunError::Evidence(
            "day-5 binary exposes an unreviewed Docker path representation".into(),
        ));
    }

    let fixture_docker = source_function_body(&binary_production, "fn resolve_fixture_c_docker")?;
    if code_token_count(fixture_docker, "resolve_executable_from_path") != 1
        || code_token_count(fixture_docker, "reject_docker_shim_alias") != 1
        || code_token_count(fixture_docker, "ResolvedDocker::resolve") != 1
        || code_token_count(fixture_docker, "checked_probe") != 0
        || code_token_count(fixture_docker, "run_process_group") != 0
        || code_token_count(fixture_docker, "Command::new") != 0
    {
        return Err(GateRunError::Evidence(
            "fixture-C Docker resolution retains an unreviewed raw executable path".into(),
        ));
    }
    let fixture_preflight = source_function_body(&binary_production, "fn fixture_c_preflight")?;
    let cargo_resolution = fixture_preflight
        .find("ResolvedCargo::resolve")
        .ok_or_else(|| GateRunError::Evidence("fixture-C Cargo resolution is absent".into()))?;
    let docker_resolution = fixture_preflight
        .find("resolve_fixture_c_docker")
        .ok_or_else(|| GateRunError::Evidence("fixture-C Docker resolution is absent".into()))?;
    let random = fixture_preflight
        .find("random_bytes")
        .ok_or_else(|| GateRunError::Evidence("fixture-C randomness is absent".into()))?;
    if code_token_count(fixture_preflight, "ResolvedCargo::resolve") != 1
        || code_token_count(fixture_preflight, "resolve_fixture_c_docker") != 1
        || code_token_count(fixture_preflight, "verify_day5_shim_inventory") != 1
        || !(cargo_resolution < random && docker_resolution < random)
    {
        return Err(GateRunError::Evidence(
            "fixture-C tool resolution does not precede random ownership derivation".into(),
        ));
    }

    let resolved_cargo = source_function_body(&binary_production, "struct ResolvedCargo")?;
    if !binary_production.contains("#[derive(Debug)]\nstruct ResolvedCargo")
        || code_token_count(resolved_cargo, "launch_path") != 1
        || code_token_count(resolved_cargo, "snapshot") != 1
    {
        return Err(GateRunError::Evidence(
            "fixture-C Cargo capability is not the reviewed opaque non-clone type".into(),
        ));
    }
    let fixed_cargo_launch =
        source_function_body(&binary_production, "fn fixed_fixture_c_launch_request")?;
    if !fixed_cargo_launch.contains("fn fixed_fixture_c_launch_request(\n        self,")
        || !fixed_cargo_launch.contains(
            "let Self {\n            launch_path,\n            snapshot,\n        } = self;",
        )
        || code_token_count(fixed_cargo_launch, "FixtureCLaunchRequest::new") != 1
        || code_token_count(fixed_cargo_launch, "capture_cargo_identity") != 1
        || code_token_count(fixed_cargo_launch, ".clone()") != 0
    {
        return Err(GateRunError::Evidence(
            "fixture-C Cargo capability is not consumed into one fixed request".into(),
        ));
    }
    let cargo_launch = source_function_body(&binary_production, "fn fixture_c_launch_request")?;
    if code_token_count(cargo_launch, ".cargo") != 1
        || code_token_count(cargo_launch, ".take()") != 1
        || code_token_count(cargo_launch, "cargo.fixed_fixture_c_launch_request") != 1
        || code_token_count(cargo_launch, "FixtureCLaunchRequest::new") != 0
        || code_token_count(cargo_launch, "Command::new") != 0
    {
        return Err(GateRunError::Evidence(
            "fixture-C Cargo launch is not the reviewed snapshot recheck boundary".into(),
        ));
    }

    let control = source_function_body(&runner_production, "pub fn run_docker_control")?;
    if code_function_call_count(
        control,
        "run_process_group_with_post_spawn_hook_with_environment_policy",
    ) != 1
        || !control.contains("&docker.executable")
        || !control.contains("control.arguments()?")
        || !control.contains("DOCKER_CONTROL_TIMEOUT")
        || !control.contains("ProcessEnvironmentPolicy::SanitizedDockerDaemon")
        || control.contains("std::env::vars_os")
        || control.contains(".arg(")
        || control.contains("Command::new")
        || control.contains("/bin/sh")
    {
        return Err(GateRunError::Evidence(
            "day-5 runner Docker controls do not use one typed direct spawn".into(),
        ));
    }
    let fixed_launch = source_function_body(&runner_production, "pub fn execute_system")?;
    if code_function_call_count(fixed_launch, "run_fixture_c_process") != 1
        || code_function_call_count(fixed_launch, "run_process_group") != 0
        || !fixed_launch.contains("FIXTURE_C_CARGO_ARGUMENTS_WITH_OUTPUT")
        || !fixed_launch.contains("DAY5_REAL_DOCKER_ENV")
        || !fixed_launch.contains("POWERSCOPE_FIXTURE_C_RAW_DIR")
        || !fixed_launch.contains("POWERSCOPE_FIXTURE_C_EVIDENCE")
        || !fixed_launch.contains("POWERSCOPE_DAY5_DOCKER_LABEL")
        || !fixed_launch.contains("POWERSCOPE_DAY5_DOCKER_RECEIPTS")
        || fixed_launch.contains("Command::new")
        || fixed_launch.contains("run_docker_control")
        || fixed_launch.contains(".arg(")
    {
        return Err(GateRunError::Evidence(
            "fixture-C fixed launch is not the one reviewed opaque request boundary".into(),
        ));
    }
    let fixture_process = source_function_body(
        &runner_production,
        &["fn run_fixture_c_", "process"].concat(),
    )?;
    if !fixture_process.contains("ProcessEnvironmentPolicy::SanitizedDockerDaemon")
        || code_function_call_count(
            fixture_process,
            "run_process_group_with_post_spawn_hook_with_environment_policy",
        ) != 1
        || fixture_process.contains("std::env::vars_os")
        || fixture_process.contains("Command::new")
    {
        return Err(GateRunError::Evidence(
            "fixture-C fixed launch does not share the reviewed Docker daemon environment".into(),
        ));
    }
    let synthetic = source_function_body(&runner_production, "pub fn run_synthetic_process")?;
    if !synthetic.contains("run_process_group(") {
        return Err(GateRunError::Evidence(
            "day-5 synthetic process boundary is not the reviewed non-Docker spawn".into(),
        ));
    }

    let day5 = root.join("tools/day5");
    let day5_metadata = fs::symlink_metadata(&day5).map_err(|error| {
        GateRunError::Evidence(format!("could not inspect tools/day5 inventory: {error}"))
    })?;
    if day5_metadata.file_type().is_symlink() || !day5_metadata.is_dir() {
        return Err(GateRunError::Evidence(
            "tools/day5 is not a real directory".into(),
        ));
    }
    let entries = fs::read_dir(&day5)
        .map_err(|error| GateRunError::Evidence(format!("could not read tools/day5: {error}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| {
            GateRunError::Evidence(format!("could not enumerate tools/day5: {error}"))
        })?;
    let [entry] = entries.as_slice() else {
        return Err(GateRunError::Evidence(
            "tools/day5 must contain exactly one Docker shim entry".into(),
        ));
    };
    if entry.file_name() != "docker" {
        return Err(GateRunError::Evidence(
            "tools/day5 only entry is not named docker".into(),
        ));
    }
    let metadata = fs::symlink_metadata(entry.path()).map_err(|error| {
        GateRunError::Evidence(format!("could not inspect day-5 Docker shim: {error}"))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(GateRunError::Evidence(
            "day-5 Docker shim is not a regular non-symlink file".into(),
        ));
    }
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o100 == 0 {
        return Err(GateRunError::Evidence(
            "day-5 Docker shim is not owner-executable".into(),
        ));
    }
    let shim_source = checked_source_text(&root, "tools/day5/docker")?;
    if [
        "exec docker",
        "docker-compose",
        "docker compose",
        "/usr/bin/docker",
        "/usr/local/bin/docker",
        "/opt/homebrew/bin/docker",
        "eval ",
        "sh -c",
        "bash -c",
    ]
    .iter()
    .any(|forbidden| shim_source.contains(forbidden))
    {
        return Err(GateRunError::Evidence(
            "day-5 Docker shim source has an unreviewed Docker or shell dispatch".into(),
        ));
    }
    Ok(())
}

fn process_error(message: impl Into<String>) -> GateRunError {
    GateRunError::Process(message.into())
}

#[derive(Debug, Clone, Copy)]
enum ProcessEnvironmentPolicy<'a> {
    Inherit,
    SanitizedDockerDaemon(&'a DockerDaemonEnvironment),
}

pub fn run_process_group(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
) -> Result<ProcessOutput, GateRunError> {
    let mut no_post_spawn_failure = || Ok(());
    run_process_group_with_post_spawn_hook(
        command,
        args,
        cwd,
        env,
        timeout,
        interrupted,
        &mut no_post_spawn_failure,
    )
}

fn interrupted_process_output() -> ProcessOutput {
    ProcessOutput {
        success: false,
        stdout: Vec::new(),
        stderr: Vec::new(),
        timed_out: false,
        interrupted: true,
        required_sigkill: false,
    }
}

/// The fixture-C request is the only child launcher that adds the six reviewed
/// fixture-C entries. It shares the resolved Docker capability's sanitized
/// daemon base environment with all Docker controls; keeping it private
/// prevents it from becoming a second general launcher.
fn run_fixture_c_process(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
    daemon_environment: &DockerDaemonEnvironment,
    after_spawn: &mut dyn FnMut() -> Result<(), GateRunError>,
) -> Result<ProcessOutput, GateRunError> {
    run_process_group_with_post_spawn_hook_with_environment_policy(
        command,
        args,
        cwd,
        env,
        timeout,
        interrupted,
        ProcessEnvironmentPolicy::SanitizedDockerDaemon(daemon_environment),
        after_spawn,
    )
}

/// The only non-Docker process entry used by the day-five binary. Its callers
/// have already pinned the executable and argument shape during preflight;
/// Docker remains confined to the separate typed control and fixture-C launch
/// capabilities above.
pub fn run_synthetic_process(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
) -> Result<ProcessOutput, GateRunError> {
    run_process_group(command, args, cwd, env, timeout, interrupted)
}

#[doc(hidden)]
pub fn run_process_group_with_post_spawn_hook(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
    after_spawn: &mut dyn FnMut() -> Result<(), GateRunError>,
) -> Result<ProcessOutput, GateRunError> {
    run_process_group_with_post_spawn_hook_with_environment_policy(
        command,
        args,
        cwd,
        env,
        timeout,
        interrupted,
        ProcessEnvironmentPolicy::Inherit,
        after_spawn,
    )
}

fn run_process_group_with_post_spawn_hook_with_environment_policy(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
    environment_policy: ProcessEnvironmentPolicy<'_>,
    after_spawn: &mut dyn FnMut() -> Result<(), GateRunError>,
) -> Result<ProcessOutput, GateRunError> {
    #[cfg(unix)]
    {
        run_process_group_unix(
            command,
            args,
            cwd,
            env,
            timeout,
            interrupted,
            environment_policy,
            after_spawn,
        )
    }
    #[cfg(not(unix))]
    {
        let _ = (
            command,
            args,
            cwd,
            env,
            timeout,
            interrupted,
            environment_policy,
            after_spawn,
        );
        Err(process_error(
            "process-group execution requires Unix process-group support",
        ))
    }
}

#[cfg(unix)]
const PROCESS_GROUP_POLL_INTERVAL: Duration = Duration::from_millis(10);
#[cfg(unix)]
const PROCESS_READER_POLL_INTERVAL: Duration = Duration::from_millis(5);
#[cfg(unix)]
const PROCESS_READER_EOF_GRACE: Duration = Duration::from_millis(100);
#[cfg(unix)]
const OWNED_LEADER_REAP_GRACE: Duration = Duration::from_secs(1);

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessGroupIdentity {
    leader_pid: i32,
    pgid: i32,
}

#[cfg(unix)]
impl ProcessGroupIdentity {
    fn new(leader_pid: i32) -> Self {
        Self {
            leader_pid,
            pgid: leader_pid,
        }
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProcessGroupMemberState {
    Live,
    Zombie,
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessGroupMember {
    pid: i32,
    state: ProcessGroupMemberState,
}

#[cfg(unix)]
impl ProcessGroupMember {
    #[cfg(test)]
    fn live(pid: i32) -> Self {
        Self {
            pid,
            state: ProcessGroupMemberState::Live,
        }
    }

    fn is_live(self) -> bool {
        self.state == ProcessGroupMemberState::Live
    }
}

/// Private operating-system seam for deterministic cleanup tests. Production
/// keeps the leader unreaped until every group signal and membership check is
/// finished; tests use the same control flow without relying on PID reuse.
#[cfg(unix)]
trait ProcessGroupControl {
    fn signal_group(&mut self, identity: ProcessGroupIdentity, signal: i32) -> io::Result<()>;
    fn group_members(
        &mut self,
        identity: ProcessGroupIdentity,
    ) -> Result<Vec<ProcessGroupMember>, GateRunError>;
    fn leader_is_retained(&self, identity: ProcessGroupIdentity) -> bool;
    fn now(&self) -> Instant;
    fn sleep(&mut self, duration: Duration);
}

#[cfg(unix)]
struct UnreapedLeader {
    child: Child,
    identity: ProcessGroupIdentity,
    exit_observed: bool,
    reaped: bool,
}

#[cfg(unix)]
impl UnreapedLeader {
    fn new(child: Child, leader_pid: i32) -> Self {
        Self {
            child,
            identity: ProcessGroupIdentity::new(leader_pid),
            exit_observed: false,
            reaped: false,
        }
    }

    fn is_retained(&self) -> bool {
        !self.reaped
    }

    /// Observe, but deliberately do not consume, the leader's wait status.
    /// Keeping it waitable prevents both the leader PID and its PGID from
    /// being reused while cleanup still owns the process group.
    fn observe_exit_unreaped(&mut self) -> Result<bool, GateRunError> {
        if self.exit_observed {
            return Ok(true);
        }
        // SAFETY: `waitid` observes only our direct child by PID. WNOWAIT
        // leaves the child waitable, and the zeroed siginfo is valid output
        // storage for the kernel call.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let result = unsafe {
            libc::waitid(
                libc::P_PID,
                self.identity.leader_pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        if result != 0 {
            return Err(process_error(format!(
                "could not observe process-group leader without reaping it: {}",
                io::Error::last_os_error()
            )));
        }
        if info.si_signo != 0 {
            self.exit_observed = true;
        }
        Ok(self.exit_observed)
    }

    fn reap_after_group_cleanup(&mut self) -> Result<ExitStatus, GateRunError> {
        if self.reaped {
            return Err(process_error("process-group leader was reaped twice"));
        }
        let _ = self.observe_exit_unreaped()?;
        let status = self
            .child
            .try_wait()
            .map_err(|error| process_error(format!("could not reap process-group leader: {error}")))?
            .ok_or_else(|| {
                process_error(
                    "process-group leader remained running after bounded group cleanup; refusing a blocking wait",
                )
            })?;
        self.reaped = true;
        Ok(status)
    }

    /// If group cleanup fails closed, this is the only numeric PID operation
    /// still allowed: `Child` owns the direct leader, which remains unreaped
    /// and therefore cannot have been recycled into an unrelated process.
    fn terminate_owned_leader_bounded(&mut self) -> Result<ExitStatus, GateRunError> {
        if self.reaped {
            return Err(process_error(
                "process-group leader was reaped before owned cleanup",
            ));
        }
        if !self.observe_exit_unreaped()? {
            match self.child.kill() {
                Ok(()) => {}
                Err(error) if error.raw_os_error() == Some(libc::ESRCH) => {}
                Err(error) => {
                    return Err(process_error(format!(
                        "could not terminate owned process-group leader: {error}"
                    )));
                }
            }
        }

        let deadline = Instant::now() + OWNED_LEADER_REAP_GRACE;
        loop {
            match self.child.try_wait().map_err(|error| {
                process_error(format!(
                    "could not reap owned process-group leader: {error}"
                ))
            })? {
                Some(status) => {
                    self.reaped = true;
                    return Ok(status);
                }
                None if Instant::now() >= deadline => {
                    return Err(process_error(
                        "owned process-group leader did not exit within the bounded reap grace",
                    ));
                }
                None => thread::sleep(PROCESS_GROUP_POLL_INTERVAL),
            }
        }
    }
}

#[cfg(unix)]
struct UnixProcessGroupControl<'a> {
    leader: &'a UnreapedLeader,
}

#[cfg(unix)]
impl ProcessGroupControl for UnixProcessGroupControl<'_> {
    fn signal_group(&mut self, identity: ProcessGroupIdentity, signal: i32) -> io::Result<()> {
        // SAFETY: the negative ID targets only the isolated group created by
        // CommandExt::process_group(0), never the gate runner's own group.
        let result = unsafe { libc::kill(-identity.pgid, signal) };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    fn group_members(
        &mut self,
        identity: ProcessGroupIdentity,
    ) -> Result<Vec<ProcessGroupMember>, GateRunError> {
        process_group_members(identity.pgid)
    }

    fn leader_is_retained(&self, _identity: ProcessGroupIdentity) -> bool {
        self.leader.is_retained()
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&mut self, duration: Duration) {
        thread::sleep(duration);
    }
}

#[cfg(unix)]
struct ReaderCompletion {
    bytes: Vec<u8>,
    reached_eof: bool,
}

#[cfg(unix)]
struct ProcessReader {
    stop: Arc<AtomicBool>,
    #[cfg(test)]
    completed: Arc<AtomicBool>,
    handle: JoinHandle<io::Result<ReaderCompletion>>,
}

#[cfg(unix)]
fn run_process_group_unix(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
    environment_policy: ProcessEnvironmentPolicy<'_>,
    after_spawn: &mut dyn FnMut() -> Result<(), GateRunError>,
) -> Result<ProcessOutput, GateRunError> {
    if timeout.is_zero() {
        return Err(process_error("process-group timeout must be positive"));
    }
    // This check gives callers a strict precondition: once they have recorded
    // an interruption, this runner never starts their target. A signal can
    // still race kernel scheduling after this load, so the post-spawn check
    // below immediately terminates and reaps the owned group before output is
    // read if the flag changes during the spawn boundary.
    if interrupted.load(Ordering::SeqCst) {
        return Ok(interrupted_process_output());
    }

    let mut process = Command::new(command);
    match environment_policy {
        ProcessEnvironmentPolicy::Inherit => {}
        ProcessEnvironmentPolicy::SanitizedDockerDaemon(daemon_environment) => {
            process.env_clear();
            process.envs(daemon_environment.base.iter().cloned());
        }
    }
    process
        .args(args)
        .current_dir(cwd)
        .envs(env.iter().cloned())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let child = process
        .spawn()
        .map_err(|error| process_error(format!("could not spawn process group: {error}")))?;
    let leader_pid = i32::try_from(child.id())
        .map_err(|_| process_error("child process ID does not fit Unix pid_t"))?;
    let mut leader = UnreapedLeader::new(child, leader_pid);
    if let Err(error) = after_spawn() {
        return Err(fail_after_spawn(error, &mut leader, None, None));
    }
    if interrupted.load(Ordering::SeqCst) {
        let (_, required_sigkill) = cleanup_owned_process_group_and_reap_leader(&mut leader)?;
        return Ok(ProcessOutput {
            required_sigkill,
            ..interrupted_process_output()
        });
    }

    let stdout = match leader.child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            return Err(fail_after_spawn(
                process_error("spawned process has no stdout pipe"),
                &mut leader,
                None,
                None,
            ));
        }
    };
    let stdout_reader = match spawn_process_reader(stdout) {
        Ok(reader) => reader,
        Err(error) => {
            return Err(fail_after_spawn(
                process_error(format!("could not start stdout reader: {error}")),
                &mut leader,
                None,
                None,
            ));
        }
    };
    let stderr = match leader.child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            return Err(fail_after_spawn(
                process_error("spawned process has no stderr pipe"),
                &mut leader,
                Some(stdout_reader),
                None,
            ));
        }
    };
    let stderr_reader = match spawn_process_reader(stderr) {
        Ok(reader) => reader,
        Err(error) => {
            return Err(fail_after_spawn(
                process_error(format!("could not start stderr reader: {error}")),
                &mut leader,
                Some(stdout_reader),
                None,
            ));
        }
    };

    let started = Instant::now();
    let mut timed_out = false;
    let mut was_interrupted = false;
    loop {
        if interrupted.load(Ordering::SeqCst) {
            was_interrupted = true;
            break;
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            break;
        }
        match leader.observe_exit_unreaped() {
            Ok(true) => break,
            Ok(false) => thread::sleep(PROCESS_GROUP_POLL_INTERVAL),
            Err(error) => {
                return Err(fail_after_spawn(
                    error,
                    &mut leader,
                    Some(stdout_reader),
                    Some(stderr_reader),
                ));
            }
        }
    }

    let group_requires_cleanup = {
        let mut control = UnixProcessGroupControl { leader: &leader };
        match process_group_has_live_members(&mut control, leader.identity) {
            Ok(requires_cleanup) => requires_cleanup,
            Err(error) => {
                return Err(fail_after_spawn(
                    error,
                    &mut leader,
                    Some(stdout_reader),
                    Some(stderr_reader),
                ));
            }
        }
    };
    let (status, required_sigkill) = if timed_out || was_interrupted || group_requires_cleanup {
        match cleanup_owned_process_group_and_reap_leader(&mut leader) {
            Ok(result) => result,
            Err(error) => {
                let reader_errors =
                    finish_optional_process_readers(Some(stdout_reader), Some(stderr_reader))
                        .into_iter()
                        .map(|error| error.to_string())
                        .collect();
                return Err(attach_cleanup_errors(error, reader_errors));
            }
        }
    } else {
        match leader.reap_after_group_cleanup() {
            Ok(status) => (status, false),
            Err(error) => {
                return Err(fail_after_spawn(
                    error,
                    &mut leader,
                    Some(stdout_reader),
                    Some(stderr_reader),
                ));
            }
        }
    };
    let (stdout, stderr) = finish_process_readers(stdout_reader, stderr_reader)?;

    Ok(ProcessOutput {
        success: status.success(),
        stdout,
        stderr,
        timed_out,
        interrupted: was_interrupted,
        required_sigkill,
    })
}

#[cfg(unix)]
fn spawn_process_reader<R>(reader: R) -> io::Result<ProcessReader>
where
    R: Read + AsRawFd + Send + 'static,
{
    spawn_process_reader_with_capture_limit(reader, PROCESS_OUTPUT_CAPTURE_LIMIT)
}

#[cfg(unix)]
fn spawn_process_reader_with_capture_limit<R>(
    reader: R,
    capture_limit: usize,
) -> io::Result<ProcessReader>
where
    R: Read + AsRawFd + Send + 'static,
{
    set_nonblocking(reader.as_raw_fd())?;
    let stop = Arc::new(AtomicBool::new(false));
    let reader_stop = Arc::clone(&stop);
    #[cfg(test)]
    let completed = Arc::new(AtomicBool::new(false));
    #[cfg(test)]
    let reader_completed = Arc::clone(&completed);
    let handle = thread::Builder::new()
        .name("powerscope-process-reader".into())
        .spawn(move || {
            let mut reader = reader;
            let mut bytes = Vec::new();
            let mut buffer = [0_u8; 8192];
            let result = loop {
                // This is deliberately first on every iteration. A continuous
                // writer can otherwise keep every read successful forever.
                if reader_stop.load(Ordering::Acquire) {
                    break Ok(ReaderCompletion {
                        bytes,
                        reached_eof: false,
                    });
                }
                match reader.read(&mut buffer) {
                    Ok(0) => {
                        break Ok(ReaderCompletion {
                            bytes,
                            reached_eof: true,
                        });
                    }
                    Ok(count) => {
                        let Some(new_length) = bytes.len().checked_add(count) else {
                            break Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!("captured output exceeded {capture_limit} bytes"),
                            ));
                        };
                        if new_length > capture_limit {
                            break Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!("captured output exceeded {capture_limit} bytes"),
                            ));
                        }
                        bytes.extend_from_slice(&buffer[..count]);
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        thread::sleep(PROCESS_READER_POLL_INTERVAL);
                    }
                    Err(error) => break Err(error),
                }
            };
            #[cfg(test)]
            reader_completed.store(true, Ordering::Release);
            result
        })?;
    Ok(ProcessReader {
        stop,
        #[cfg(test)]
        completed,
        handle,
    })
}

#[cfg(unix)]
fn set_nonblocking(descriptor: i32) -> io::Result<()> {
    // SAFETY: `descriptor` is owned by the child pipe reader.
    let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: setting O_NONBLOCK changes only this duplicated pipe endpoint.
    if unsafe { libc::fcntl(descriptor, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(unix)]
fn finish_process_readers(
    stdout_reader: ProcessReader,
    stderr_reader: ProcessReader,
) -> Result<(Vec<u8>, Vec<u8>), GateRunError> {
    let deadline = Instant::now() + PROCESS_READER_STOP_GRACE;
    let eof_deadline = Instant::now() + PROCESS_READER_EOF_GRACE;
    while (!stdout_reader.handle.is_finished() || !stderr_reader.handle.is_finished())
        && Instant::now() < eof_deadline
    {
        thread::sleep(PROCESS_READER_POLL_INTERVAL);
    }
    if !stdout_reader.handle.is_finished() || !stderr_reader.handle.is_finished() {
        // Known group members have exited, so ordinary pipes should reach EOF.
        // An escaped holder gets a final stop request, still within the same
        // bounded reader deadline.
        stdout_reader.stop.store(true, Ordering::Release);
        stderr_reader.stop.store(true, Ordering::Release);
    }
    let stdout = finish_process_reader(stdout_reader, "stdout", deadline);
    let stderr = finish_process_reader(stderr_reader, "stderr", deadline);
    match (stdout, stderr) {
        (Ok(stdout), Ok(stderr)) => Ok((stdout, stderr)),
        (stdout, stderr) => Err(process_error(
            [stdout.err(), stderr.err()]
                .into_iter()
                .flatten()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )),
    }
}

#[cfg(unix)]
fn finish_optional_process_readers(
    stdout_reader: Option<ProcessReader>,
    stderr_reader: Option<ProcessReader>,
) -> Vec<GateRunError> {
    if let Some(reader) = stdout_reader.as_ref() {
        reader.stop.store(true, Ordering::Release);
    }
    if let Some(reader) = stderr_reader.as_ref() {
        reader.stop.store(true, Ordering::Release);
    }
    let deadline = Instant::now() + PROCESS_READER_STOP_GRACE;
    let mut errors = Vec::new();
    if let Some(reader) = stdout_reader {
        if let Err(error) = finish_process_reader(reader, "stdout", deadline) {
            errors.push(error);
        }
    }
    if let Some(reader) = stderr_reader {
        if let Err(error) = finish_process_reader(reader, "stderr", deadline) {
            errors.push(error);
        }
    }
    errors
}

#[cfg(unix)]
fn finish_process_reader(
    reader: ProcessReader,
    stream: &str,
    deadline: Instant,
) -> Result<Vec<u8>, GateRunError> {
    while !reader.handle.is_finished() {
        if Instant::now() >= deadline {
            return Err(process_error(format!(
                "child {stream} reader did not stop within the bounded cleanup grace"
            )));
        }
        thread::sleep(PROCESS_READER_POLL_INTERVAL);
    }
    let completion = reader
        .handle
        .join()
        .map_err(|_| process_error(format!("{stream} reader panicked")))?
        .map_err(|error| process_error(format!("could not read child {stream}: {error}")))?;
    if !completion.reached_eof {
        return Err(process_error(format!(
            "child {stream} pipe remained open after process-group cleanup"
        )));
    }
    Ok(completion.bytes)
}

#[cfg(unix)]
fn cleanup_owned_process_group_and_reap_leader(
    leader: &mut UnreapedLeader,
) -> Result<(ExitStatus, bool), GateRunError> {
    let cleanup_result = {
        let mut control = UnixProcessGroupControl { leader: &*leader };
        terminate_process_group_with_control(
            &mut control,
            leader.identity,
            PROCESS_GROUP_TERMINATION_GRACE,
            PROCESS_GROUP_SIGKILL_CONFIRMATION_GRACE,
        )
    };
    let required_sigkill = match cleanup_result {
        Ok(required_sigkill) => required_sigkill,
        Err(error) => return Err(clean_up_owned_leader_after_group_failure(leader, error)),
    };
    match leader.reap_after_group_cleanup() {
        Ok(status) => Ok((status, required_sigkill)),
        Err(error) => Err(clean_up_owned_leader_after_group_failure(leader, error)),
    }
}

#[cfg(unix)]
fn clean_up_owned_leader_after_group_failure(
    leader: &mut UnreapedLeader,
    group_error: GateRunError,
) -> GateRunError {
    match leader.terminate_owned_leader_bounded() {
        Ok(_) => group_error,
        Err(error) => process_error(format!(
            "{group_error}; owned process-group leader cleanup also failed: {error}"
        )),
    }
}

#[cfg(unix)]
fn attach_cleanup_errors(primary: GateRunError, cleanup_errors: Vec<String>) -> GateRunError {
    if cleanup_errors.is_empty() {
        primary
    } else {
        process_error(format!(
            "{primary}; process-group cleanup also failed: {}",
            cleanup_errors.join("; ")
        ))
    }
}

#[cfg(unix)]
fn fail_after_spawn(
    primary: GateRunError,
    leader: &mut UnreapedLeader,
    stdout_reader: Option<ProcessReader>,
    stderr_reader: Option<ProcessReader>,
) -> GateRunError {
    let mut cleanup_errors = Vec::new();
    if let Err(error) = cleanup_owned_process_group_and_reap_leader(leader) {
        cleanup_errors.push(error.to_string());
    }
    cleanup_errors.extend(
        finish_optional_process_readers(stdout_reader, stderr_reader)
            .into_iter()
            .map(|error| error.to_string()),
    );
    attach_cleanup_errors(primary, cleanup_errors)
}

#[cfg(unix)]
fn process_group_members(pgid: i32) -> Result<Vec<ProcessGroupMember>, GateRunError> {
    let pgid_text = pgid.to_string();
    let output = Command::new("/bin/ps")
        .args(["-o", "pid=,stat=", "-g", &pgid_text])
        .output()
        .map_err(|error| {
            process_error(format!("could not inspect process group {pgid}: {error}"))
        })?;
    if !output.status.success() {
        if output.stdout.iter().all(u8::is_ascii_whitespace)
            && output.stderr.iter().all(u8::is_ascii_whitespace)
        {
            // macOS reports a group with no remaining processes as status 1
            // and no output. That is the bounded cleanup terminal state.
            return Ok(Vec::new());
        }
        return Err(process_error(format!(
            "could not inspect process group {pgid}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.iter().all(u8::is_ascii_whitespace))
        .map(|line| {
            let line = std::str::from_utf8(line).map_err(|_| {
                process_error(format!(
                    "process group {pgid} returned non-UTF-8 member output"
                ))
            })?;
            let mut fields = line.split_whitespace();
            let pid = fields
                .next()
                .ok_or_else(|| process_error(format!("process group {pgid} omitted a PID")))?
                .parse::<i32>()
                .map_err(|_| {
                    process_error(format!("process group {pgid} returned a nonnumeric PID"))
                })?;
            if pid <= 0 {
                return Err(process_error(format!(
                    "process group {pgid} returned a nonpositive PID"
                )));
            }
            let status = fields.next().ok_or_else(|| {
                process_error(format!("process group {pgid} omitted a process state"))
            })?;
            if fields.next().is_some() {
                return Err(process_error(format!(
                    "process group {pgid} returned malformed member output"
                )));
            }
            Ok(ProcessGroupMember {
                pid,
                state: if status.starts_with('Z') {
                    ProcessGroupMemberState::Zombie
                } else {
                    ProcessGroupMemberState::Live
                },
            })
        })
        .collect()
}

#[cfg(unix)]
fn process_group_has_live_members<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
) -> Result<bool, GateRunError> {
    Ok(control
        .group_members(identity)?
        .into_iter()
        .any(ProcessGroupMember::is_live))
}

#[cfg(unix)]
fn signal_process_group_with_control<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
    signal: i32,
) -> Result<(), GateRunError> {
    if !control.leader_is_retained(identity) {
        return Err(process_error(format!(
            "cannot signal process group {} after its leader identity was released",
            identity.pgid
        )));
    }
    match control.signal_group(identity, signal) {
        Ok(()) => Ok(()),
        Err(error) if error.raw_os_error() == Some(libc::ESRCH) => Ok(()),
        Err(error) if error.raw_os_error() == Some(libc::EPERM) => {
            // A ps/getpgid check cannot keep a numeric PID stable through a
            // later kill(2). Fail closed rather than risk targeting a reused
            // or newly regrouped process. The owned direct Child is handled
            // separately after this bounded group-cleanup failure.
            Err(process_error(format!(
                "could not signal process group {}: permission denied; refusing unsafe numeric member fallback",
                identity.pgid
            )))
        }
        Err(error) => Err(process_error(format!(
            "could not signal process group {}: {error}",
            identity.pgid
        ))),
    }
}

#[cfg(unix)]
fn wait_for_process_group_quiescence<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
    timeout: Duration,
) -> Result<bool, GateRunError> {
    let deadline = control.now() + timeout;
    loop {
        if !process_group_has_live_members(control, identity)? {
            return Ok(true);
        }
        let now = control.now();
        if now >= deadline {
            return Ok(false);
        }
        control.sleep(PROCESS_GROUP_POLL_INTERVAL.min(deadline.saturating_duration_since(now)));
    }
}

#[cfg(unix)]
fn terminate_process_group_with_control<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
    termination_grace: Duration,
    sigkill_confirmation_grace: Duration,
) -> Result<bool, GateRunError> {
    signal_process_group_with_control(control, identity, libc::SIGTERM)?;
    if wait_for_process_group_quiescence(control, identity, termination_grace)? {
        return Ok(false);
    }
    signal_process_group_with_control(control, identity, libc::SIGKILL)?;
    if wait_for_process_group_quiescence(control, identity, sigkill_confirmation_grace)? {
        return Ok(true);
    }
    Err(process_error(format!(
        "process group {} remained live after SIGKILL for the bounded {:?} cleanup grace",
        identity.pgid, sigkill_confirmation_grace
    )))
}

#[cfg(all(test, unix))]
mod process_cleanup_tests {
    use super::*;
    use std::collections::VecDeque;
    use std::{
        io::{Read, Write},
        os::unix::{io::AsRawFd, net::UnixStream},
        sync::atomic::AtomicUsize,
    };

    struct FakeProcessGroupControl {
        now: Instant,
        group_signal_results: VecDeque<Option<i32>>,
        member_snapshots: VecDeque<Vec<ProcessGroupMember>>,
        group_signals: Vec<i32>,
        member_queries: usize,
        leader_retained: bool,
    }

    impl FakeProcessGroupControl {
        fn new() -> Self {
            Self {
                now: Instant::now(),
                group_signal_results: VecDeque::new(),
                member_snapshots: VecDeque::new(),
                group_signals: Vec::new(),
                member_queries: 0,
                leader_retained: true,
            }
        }
    }

    impl ProcessGroupControl for FakeProcessGroupControl {
        fn signal_group(&mut self, _identity: ProcessGroupIdentity, signal: i32) -> io::Result<()> {
            self.group_signals.push(signal);
            match self.group_signal_results.pop_front().flatten() {
                Some(error) => Err(io::Error::from_raw_os_error(error)),
                None => Ok(()),
            }
        }

        fn group_members(
            &mut self,
            _identity: ProcessGroupIdentity,
        ) -> Result<Vec<ProcessGroupMember>, GateRunError> {
            self.member_queries += 1;
            if self.member_snapshots.len() > 1 {
                Ok(self.member_snapshots.pop_front().unwrap_or_default())
            } else {
                Ok(self.member_snapshots.front().cloned().unwrap_or_default())
            }
        }

        fn leader_is_retained(&self, _identity: ProcessGroupIdentity) -> bool {
            self.leader_retained
        }

        fn now(&self) -> Instant {
            self.now
        }

        fn sleep(&mut self, duration: Duration) {
            self.now += duration;
        }
    }

    #[test]
    fn process_group_eprem_fails_closed_before_a_changed_member_can_be_signaled() {
        let identity = ProcessGroupIdentity::new(4101);
        let mut control = FakeProcessGroupControl::new();
        control
            .member_snapshots
            .push_back(vec![ProcessGroupMember::live(7199)]);
        assert!(
            process_group_has_live_members(&mut control, identity)
                .expect("initial group membership can be observed"),
            "the initial member is live"
        );
        control.member_snapshots.clear();
        control
            .member_snapshots
            .push_back(vec![ProcessGroupMember::live(8203)]);
        control.group_signal_results.push_back(Some(libc::EPERM));

        let error = signal_process_group_with_control(&mut control, identity, libc::SIGTERM)
            .expect_err("an EPERM group signal must fail closed before a numeric member signal");

        assert!(error.to_string().contains("permission denied"));
        assert_eq!(control.group_signals, vec![libc::SIGTERM]);
        assert_eq!(
            control.member_queries, 1,
            "the post-validation changed member list must never be used as a numeric-signal fallback"
        );
        assert_eq!(
            control.member_snapshots.len(),
            1,
            "the changed member is never enumerated for an individual signal"
        );
    }

    struct ObservedReader {
        inner: UnixStream,
        successful_reads: Arc<AtomicUsize>,
    }

    impl Read for ObservedReader {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.inner.read(buffer)?;
            if count > 0 {
                self.successful_reads.fetch_add(1, Ordering::Release);
            }
            Ok(count)
        }
    }

    impl AsRawFd for ObservedReader {
        fn as_raw_fd(&self) -> i32 {
            self.inner.as_raw_fd()
        }
    }

    #[test]
    fn process_reader_stops_and_joins_after_continuous_successful_reads() {
        let (reader_stream, mut writer_stream) = UnixStream::pair().expect("create reader pipe");
        writer_stream
            .set_nonblocking(true)
            .expect("writer pipe can be nonblocking");
        let writer_stop = Arc::new(AtomicBool::new(false));
        let writer_stop_worker = Arc::clone(&writer_stop);
        let writer = thread::spawn(move || {
            let bytes = [b'x'; 4096];
            while !writer_stop_worker.load(Ordering::Acquire) {
                match writer_stream.write(&bytes) {
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::yield_now(),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::BrokenPipe
                                | io::ErrorKind::NotConnected
                                | io::ErrorKind::ConnectionReset
                        ) =>
                    {
                        // macOS reports the reader's close as ENOTCONN,
                        // whereas other Unix targets can report EPIPE.
                        break;
                    }
                    Err(error) => panic!("continuous writer failed: {error}"),
                }
            }
        });
        let successful_reads = Arc::new(AtomicUsize::new(0));
        let reader = spawn_process_reader(ObservedReader {
            inner: reader_stream,
            successful_reads: Arc::clone(&successful_reads),
        })
        .expect("start observed reader");
        let completed = Arc::clone(&reader.completed);
        let ready_deadline = Instant::now() + Duration::from_secs(1);
        while successful_reads.load(Ordering::Acquire) == 0 {
            assert!(
                Instant::now() < ready_deadline,
                "reader should observe successful continuous writes before it is stopped"
            );
            thread::yield_now();
        }

        let started = Instant::now();
        reader.stop.store(true, Ordering::Release);
        let error =
            finish_process_reader(reader, "stdout", Instant::now() + PROCESS_READER_STOP_GRACE)
                .expect_err(
                    "a stopped reader with a writer-held pipe is incomplete rather than detached",
                );
        writer_stop.store(true, Ordering::Release);
        writer.join().expect("continuous writer stopped");

        assert!(
            started.elapsed() <= PROCESS_READER_STOP_GRACE,
            "continuous successful reads still observe the bounded stop deadline"
        );
        assert!(error.to_string().contains("pipe remained open"));
        assert!(
            completed.load(Ordering::Acquire),
            "the reader thread is joined before the runner reports incomplete output"
        );
    }

    #[test]
    fn process_reader_reports_a_bounded_capture_overflow() {
        let (reader_stream, mut writer_stream) = UnixStream::pair().expect("create reader pipe");
        writer_stream
            .write_all(b"overflow")
            .expect("write over-limit test payload");
        drop(writer_stream);

        let reader = spawn_process_reader_with_capture_limit(reader_stream, 4)
            .expect("start bounded reader");
        let error =
            finish_process_reader(reader, "stdout", Instant::now() + PROCESS_READER_STOP_GRACE)
                .expect_err("an over-limit stream returns a capture error");

        assert!(error
            .to_string()
            .contains("captured output exceeded 4 bytes"));
    }

    #[test]
    fn process_group_eprem_fallback_requires_the_unreaped_leader_identity() {
        let identity = ProcessGroupIdentity::new(4102);
        let mut control = FakeProcessGroupControl::new();
        control.leader_retained = false;

        assert!(signal_process_group_with_control(&mut control, identity, libc::SIGTERM).is_err());
        assert!(
            control.group_signals.is_empty() && control.member_queries == 0,
            "cleanup cannot signal a process group after its leader identity is released"
        );
    }

    #[test]
    fn process_group_cleanup_reports_failed_term_and_kill_without_waiting_forever() {
        let identity = ProcessGroupIdentity::new(4103);
        let mut term_failure = FakeProcessGroupControl::new();
        term_failure.group_signal_results.push_back(Some(libc::EIO));
        let started = term_failure.now;

        assert!(terminate_process_group_with_control(
            &mut term_failure,
            identity,
            Duration::from_millis(20),
            Duration::from_millis(20),
        )
        .is_err());
        assert_eq!(term_failure.group_signals, vec![libc::SIGTERM]);
        assert_eq!(
            term_failure.now, started,
            "TERM failure does not enter a wait loop"
        );

        let mut kill_failure = FakeProcessGroupControl::new();
        kill_failure
            .member_snapshots
            .push_back(vec![ProcessGroupMember::live(7111)]);
        kill_failure.group_signal_results.push_back(None);
        kill_failure.group_signal_results.push_back(Some(libc::EIO));
        let started = kill_failure.now;

        assert!(terminate_process_group_with_control(
            &mut kill_failure,
            identity,
            Duration::from_millis(20),
            Duration::from_millis(20),
        )
        .is_err());
        assert_eq!(
            kill_failure.group_signals,
            vec![libc::SIGTERM, libc::SIGKILL]
        );
        assert!(
            kill_failure.now - started <= Duration::from_millis(30),
            "a SIGKILL failure returns after the fixed TERM grace rather than blocking"
        );
    }

    #[test]
    fn process_group_cleanup_expiry_is_bounded_after_sigkill() {
        let identity = ProcessGroupIdentity::new(4104);
        let mut control = FakeProcessGroupControl::new();
        control
            .member_snapshots
            .push_back(vec![ProcessGroupMember::live(7112)]);
        let started = control.now;

        let error = terminate_process_group_with_control(
            &mut control,
            identity,
            Duration::from_millis(20),
            Duration::from_millis(30),
        )
        .expect_err("a group that survives SIGKILL reaches the bounded cleanup expiry");

        assert!(error.to_string().contains("SIGKILL"));
        assert_eq!(control.group_signals, vec![libc::SIGTERM, libc::SIGKILL]);
        assert!(
            control.now - started >= Duration::from_millis(50)
                && control.now - started <= Duration::from_millis(60),
            "cleanup consumes only the configured TERM and SIGKILL grace windows"
        );
    }
}

const SUPPLY_VOLTS: f64 = 1.8;
const FROZEN_REFERENCE_HEADER: &str = "# PowerScope gate reference values";
const FROZEN_REFERENCE_COLUMNS: &str = "# Columns: fixture  node  v_min_V  droop_V  t_peak_s";
const FROZEN_C_KEYS: [&str; 4] = [
    "total_power_W",
    "worstcase_IR_V",
    "average_IR_V",
    "percentage_drop",
];

#[derive(Debug, Clone, Copy)]
struct ExactDecimal {
    coefficient: i128,
    exponent: i32,
}

const SUPPLY_DECIMAL: ExactDecimal = ExactDecimal {
    coefficient: 18,
    exponent: -1,
};

fn expected_synthetic_nodes(fixture: SyntheticFixture) -> BTreeSet<String> {
    match fixture {
        SyntheticFixture::A => ["n1".to_owned()].into_iter().collect(),
        SyntheticFixture::B => (0..10)
            .flat_map(|row| (0..10).map(move |column| format!("n{row}_{column}")))
            .collect(),
    }
}

fn parse_finite_measurement_value(
    token: &str,
    label: &str,
    line: usize,
) -> Result<f64, GateRunError> {
    let value = token.parse::<f64>().map_err(|_| {
        GateRunError::Parse(format!(
            "ngspice line {line} has malformed {label} `{token}`"
        ))
    })?;
    if !value.is_finite() {
        return Err(GateRunError::Parse(format!(
            "ngspice line {line} has non-finite {label} `{token}`"
        )));
    }
    Ok(value)
}

fn node_for_measurement_name(
    fixture: SyntheticFixture,
    name: &str,
    line: usize,
) -> Result<String, GateRunError> {
    let node = match fixture {
        SyntheticFixture::A if name == "vmin" => "n1".to_owned(),
        SyntheticFixture::B => {
            let suffix = name.strip_prefix("vmin_").ok_or_else(|| {
                GateRunError::Parse(format!(
                    "ngspice line {line} has unknown fixture-B measurement `{name}`"
                ))
            })?;
            let mut parts = suffix.split('_');
            let row = parts.next().filter(|part| !part.is_empty());
            let column = parts.next().filter(|part| !part.is_empty());
            if row.is_none() || column.is_none() || parts.next().is_some() {
                return Err(GateRunError::Parse(format!(
                    "ngspice line {line} has unknown fixture-B measurement `{name}`"
                )));
            }
            format!("n{suffix}")
        }
        _ => {
            return Err(GateRunError::Parse(format!(
                "ngspice line {line} has unknown measurement `{name}`"
            )));
        }
    };
    if !expected_synthetic_nodes(fixture).contains(&node) {
        return Err(GateRunError::Parse(format!(
            "ngspice line {line} has unknown {fixture:?} node `{node}`"
        )));
    }
    Ok(node)
}

pub fn parse_ngspice_measurements(
    fixture: SyntheticFixture,
    stdout: &str,
) -> Result<Vec<NgspiceMetric>, GateRunError> {
    let mut metrics = BTreeMap::new();
    for (index, raw_line) in stdout.lines().enumerate() {
        let line = index + 1;
        let fields = raw_line.split_whitespace().collect::<Vec<_>>();
        let Some(name) = fields.first().copied() else {
            continue;
        };
        if !name.starts_with("vmin") {
            if fields.len() == 5 && fields[1] == "=" && fields[3] == "at=" {
                return Err(GateRunError::Parse(format!(
                    "ngspice line {line} has unknown measurement `{name}`"
                )));
            }
            continue;
        }
        if fields.len() != 5 || fields[1] != "=" || fields[3] != "at=" {
            return Err(GateRunError::Parse(format!(
                "ngspice line {line} must have exactly `measurement = value at= time`"
            )));
        }
        let node = node_for_measurement_name(fixture, name, line)?;
        let metric = NgspiceMetric {
            node: node.clone(),
            minimum_volts: parse_finite_measurement_value(fields[2], "minimum voltage", line)?,
            peak_seconds: parse_finite_measurement_value(fields[4], "peak time", line)?,
        };
        if metrics.insert(node.clone(), metric).is_some() {
            return Err(GateRunError::Parse(format!(
                "ngspice line {line} repeats measurement for `{node}`"
            )));
        }
    }

    let expected = expected_synthetic_nodes(fixture);
    let actual = metrics.keys().cloned().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(GateRunError::Parse(format!(
            "ngspice {fixture:?} measurements do not match the frozen node set"
        )));
    }
    Ok(metrics.into_values().collect())
}

fn parse_finite_frozen_value(token: &str, label: &str, line: usize) -> Result<f64, GateRunError> {
    let value = token.parse::<f64>().map_err(|_| {
        GateRunError::Parse(format!(
            "frozen reference line {line} has malformed {label} `{token}`"
        ))
    })?;
    if !value.is_finite() {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} has non-finite {label} `{token}`"
        )));
    }
    Ok(value)
}

fn parse_exact_decimal(
    token: &str,
    label: &str,
    line: usize,
) -> Result<ExactDecimal, GateRunError> {
    let parts = token
        .split(|character: char| character == 'e' || character == 'E')
        .collect::<Vec<_>>();
    if parts.len() > 2 || parts.first().is_none_or(|part| part.is_empty()) {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} has malformed {label} decimal `{token}`"
        )));
    }
    let explicit_exponent = match parts.get(1) {
        Some(exponent) => exponent.parse::<i32>().map_err(|_| {
            GateRunError::Parse(format!(
                "frozen reference line {line} has malformed {label} decimal `{token}`"
            ))
        })?,
        None => 0,
    };
    let (negative, mantissa) = match parts[0].as_bytes().first() {
        Some(b'+') => (false, &parts[0][1..]),
        Some(b'-') => (true, &parts[0][1..]),
        _ => (false, parts[0]),
    };
    let mut coefficient = 0_i128;
    let mut saw_decimal = false;
    let mut digits = 0_usize;
    let mut decimal_places = 0_i32;
    for byte in mantissa.bytes() {
        if byte.is_ascii_digit() {
            coefficient = coefficient
                .checked_mul(10)
                .and_then(|value| value.checked_add(i128::from(byte - b'0')))
                .ok_or_else(|| {
                    GateRunError::Parse(format!(
                        "frozen reference line {line} {label} decimal is too large"
                    ))
                })?;
            digits += 1;
            if saw_decimal {
                decimal_places = decimal_places.checked_add(1).ok_or_else(|| {
                    GateRunError::Parse(format!(
                        "frozen reference line {line} {label} decimal scale is too large"
                    ))
                })?;
            }
        } else if byte == b'.' && !saw_decimal {
            saw_decimal = true;
        } else {
            return Err(GateRunError::Parse(format!(
                "frozen reference line {line} has malformed {label} decimal `{token}`"
            )));
        }
    }
    if digits == 0 {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} has malformed {label} decimal `{token}`"
        )));
    }
    if negative {
        coefficient = -coefficient;
    }
    let exponent = explicit_exponent
        .checked_sub(decimal_places)
        .ok_or_else(|| {
            GateRunError::Parse(format!(
                "frozen reference line {line} {label} decimal scale is too large"
            ))
        })?;
    Ok(ExactDecimal {
        coefficient,
        exponent,
    })
}

fn scale_decimal(
    value: ExactDecimal,
    target_exponent: i32,
    label: &str,
    line: usize,
) -> Result<i128, GateRunError> {
    let scale = value.exponent.checked_sub(target_exponent).ok_or_else(|| {
        GateRunError::Parse(format!(
            "frozen reference line {line} cannot scale {label} for rail validation"
        ))
    })?;
    let scale = usize::try_from(scale).map_err(|_| {
        GateRunError::Parse(format!(
            "frozen reference line {line} cannot scale {label} for rail validation"
        ))
    })?;
    if scale > 38 {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} cannot scale {label} for rail validation"
        )));
    }
    let mut coefficient = value.coefficient;
    for _ in 0..scale {
        coefficient = coefficient.checked_mul(10).ok_or_else(|| {
            GateRunError::Parse(format!(
                "frozen reference line {line} cannot scale {label} for rail validation"
            ))
        })?;
    }
    Ok(coefficient)
}

fn decimal_tokens_sum_to_supply(
    minimum_token: &str,
    droop_token: &str,
    line: usize,
) -> Result<bool, GateRunError> {
    let minimum = parse_exact_decimal(minimum_token, "minimum voltage", line)?;
    let droop = parse_exact_decimal(droop_token, "droop", line)?;
    let exponent = minimum
        .exponent
        .min(droop.exponent)
        .min(SUPPLY_DECIMAL.exponent);
    let sum = scale_decimal(minimum, exponent, "minimum voltage", line)?
        .checked_add(scale_decimal(droop, exponent, "droop", line)?)
        .ok_or_else(|| {
            GateRunError::Parse(format!(
                "frozen reference line {line} overflows rail validation"
            ))
        })?;
    Ok(sum == scale_decimal(SUPPLY_DECIMAL, exponent, "supply", line)?)
}

fn parse_frozen_ab_row(
    fixture: SyntheticFixture,
    fields: &[&str],
    line: usize,
) -> Result<FrozenAbMetric, GateRunError> {
    if fields.len() != 5 {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} must have five A/B fields"
        )));
    }
    let node = fields[1];
    if !expected_synthetic_nodes(fixture).contains(node) {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} has unknown {fixture:?} node `{node}`"
        )));
    }
    let minimum_volts = parse_finite_frozen_value(fields[2], "minimum voltage", line)?;
    let _droop_volts = parse_finite_frozen_value(fields[3], "droop", line)?;
    let peak_seconds = parse_finite_frozen_value(fields[4], "peak time", line)?;
    if !decimal_tokens_sum_to_supply(fields[2], fields[3], line)? {
        return Err(GateRunError::Parse(format!(
            "frozen reference line {line} does not sum to the 1.8 V rail"
        )));
    }
    Ok(FrozenAbMetric {
        node: node.to_owned(),
        minimum_volts,
        peak_seconds,
        minimum_token: fields[2].to_owned(),
        peak_token: fields[4].to_owned(),
    })
}

pub fn parse_frozen_ab_references(text: &str) -> Result<FrozenAbReferences, GateRunError> {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, FROZEN_REFERENCE_HEADER)) => {}
        _ => {
            return Err(GateRunError::Parse(
                "frozen reference has the wrong header".into(),
            ));
        }
    }

    let mut saw_columns = false;
    let mut a = BTreeMap::new();
    let mut b = BTreeMap::new();
    let mut c = BTreeSet::new();
    for (index, raw_line) in lines {
        let line = index + 1;
        if raw_line == FROZEN_REFERENCE_COLUMNS {
            if saw_columns {
                return Err(GateRunError::Parse(
                    "frozen reference repeats its column header".into(),
                ));
            }
            saw_columns = true;
            continue;
        }
        if raw_line.starts_with("# Columns:") {
            return Err(GateRunError::Parse(format!(
                "frozen reference line {line} has the wrong columns"
            )));
        }
        if raw_line.is_empty() || raw_line.starts_with('#') {
            continue;
        }
        let fields = raw_line.split_whitespace().collect::<Vec<_>>();
        match fields.first().copied() {
            Some("A") => {
                let metric = parse_frozen_ab_row(SyntheticFixture::A, &fields, line)?;
                if a.insert(metric.node.clone(), metric).is_some() {
                    return Err(GateRunError::Parse(format!(
                        "frozen reference line {line} repeats an A node"
                    )));
                }
            }
            Some("B") => {
                let metric = parse_frozen_ab_row(SyntheticFixture::B, &fields, line)?;
                if b.insert(metric.node.clone(), metric).is_some() {
                    return Err(GateRunError::Parse(format!(
                        "frozen reference line {line} repeats a B node"
                    )));
                }
            }
            Some("C") => {
                if fields.len() != 3 {
                    return Err(GateRunError::Parse(format!(
                        "frozen reference line {line} must have three C fields"
                    )));
                }
                let key = fields[1];
                if !FROZEN_C_KEYS.contains(&key) {
                    return Err(GateRunError::Parse(format!(
                        "frozen reference line {line} has unknown C key `{key}`"
                    )));
                }
                parse_finite_frozen_value(fields[2], "C value", line)?;
                if !c.insert(key.to_owned()) {
                    return Err(GateRunError::Parse(format!(
                        "frozen reference line {line} repeats C key `{key}`"
                    )));
                }
            }
            Some(other) => {
                return Err(GateRunError::Parse(format!(
                    "frozen reference line {line} has unknown fixture `{other}`"
                )));
            }
            None => unreachable!("empty lines are skipped before tokenization"),
        }
    }
    if !saw_columns {
        return Err(GateRunError::Parse(
            "frozen reference is missing its exact column header".into(),
        ));
    }
    if a.keys().cloned().collect::<BTreeSet<_>>() != expected_synthetic_nodes(SyntheticFixture::A) {
        return Err(GateRunError::Parse(
            "frozen reference A rows do not match the frozen node set".into(),
        ));
    }
    if b.keys().cloned().collect::<BTreeSet<_>>() != expected_synthetic_nodes(SyntheticFixture::B) {
        return Err(GateRunError::Parse(
            "frozen reference B rows do not match the frozen node set".into(),
        ));
    }
    if c.len() != FROZEN_C_KEYS.len() {
        return Err(GateRunError::Parse(
            "frozen reference C section does not have all frozen keys".into(),
        ));
    }
    Ok(FrozenAbReferences {
        a: a.into_values().collect(),
        b: b.into_values().collect(),
    })
}

fn strictly_sorted_nodes<'a>(nodes: impl IntoIterator<Item = &'a str>) -> bool {
    let mut nodes = nodes.into_iter();
    let Some(mut previous) = nodes.next() else {
        return true;
    };
    for current in nodes {
        if previous >= current {
            return false;
        }
        previous = current;
    }
    true
}

pub fn reproduce_frozen_reference(
    fresh: &[NgspiceMetric],
    frozen: &[FrozenAbMetric],
) -> Result<(), ReferenceReproductionFailure> {
    let structural_error = if fresh.len() != frozen.len() {
        Some(format!(
            "fresh row count {} does not match frozen row count {}",
            fresh.len(),
            frozen.len()
        ))
    } else if !strictly_sorted_nodes(fresh.iter().map(|metric| metric.node.as_str())) {
        Some("fresh node sequence is not strictly sorted".into())
    } else if !strictly_sorted_nodes(frozen.iter().map(|metric| metric.node.as_str())) {
        Some("frozen node sequence is not strictly sorted".into())
    } else if fresh
        .iter()
        .map(|metric| metric.node.as_str())
        .ne(frozen.iter().map(|metric| metric.node.as_str()))
    {
        Some("fresh node sequence does not match the frozen node sequence".into())
    } else {
        None
    };
    if let Some(structural_error) = structural_error {
        return Err(ReferenceReproductionFailure {
            mismatches: Vec::new(),
            structural_error: Some(structural_error),
        });
    }

    let mismatches = fresh
        .iter()
        .zip(frozen)
        .filter_map(|(fresh, frozen)| {
            (fresh.minimum_volts != frozen.minimum_volts
                || fresh.peak_seconds != frozen.peak_seconds)
                .then(|| ReferenceMismatch {
                    node: fresh.node.clone(),
                    fresh_minimum_volts: fresh.minimum_volts,
                    frozen_minimum_volts: frozen.minimum_volts,
                    fresh_peak_seconds: fresh.peak_seconds,
                    frozen_peak_seconds: frozen.peak_seconds,
                })
        })
        .collect::<Vec<_>>();
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(ReferenceReproductionFailure {
            mismatches,
            structural_error: None,
        })
    }
}

fn fixture_name(fixture: SyntheticFixture) -> &'static str {
    match fixture {
        SyntheticFixture::A => "A",
        SyntheticFixture::B => "B",
    }
}

fn expected_fixture_counts(fixture: SyntheticFixture) -> (usize, usize) {
    match fixture {
        SyntheticFixture::A => (A_EXPECTED_ROWS, A_EXPECTED_GATED),
        SyntheticFixture::B => (B_EXPECTED_ROWS, B_EXPECTED_GATED),
    }
}

fn validate_fresh_node_set(
    fixture: SyntheticFixture,
    fresh: &[NgspiceMetric],
) -> Result<(), GateRunError> {
    let nodes = fresh
        .iter()
        .map(|metric| metric.node.clone())
        .collect::<BTreeSet<_>>();
    let expected = expected_synthetic_nodes(fixture);
    if fresh.len() != expected.len() || nodes != expected {
        return Err(GateRunError::Evidence(format!(
            "fixture {} fresh reference rows do not match the frozen node set",
            fixture_name(fixture)
        )));
    }
    Ok(())
}

fn validate_supply_shape(netlist_text: &str) -> Result<crate::netlist::Netlist, GateRunError> {
    let net = parse(netlist_text)
        .map_err(|error| GateRunError::Parse(format!("synthetic netlist: {error}")))?;
    let sources = net
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::VoltageSource {
                pos, neg, volts, ..
            } => Some((*pos, *neg, *volts)),
            _ => None,
        })
        .collect::<Vec<_>>();
    if sources.len() != 1 {
        return Err(GateRunError::Evidence(format!(
            "synthetic netlist must have exactly one 1.8 V source to ground, got {} voltage sources",
            sources.len()
        )));
    }
    let (pos, neg, volts) = sources[0];
    if pos == 0 || neg != 0 || volts != SUPPLY_VOLTS {
        return Err(GateRunError::Evidence(
            "synthetic netlist must have exactly one 1.8 V source from a node to ground".into(),
        ));
    }
    Ok(net)
}

pub fn compare_synthetic_fixture(
    fixture: SyntheticFixture,
    netlist_text: &str,
    fresh: &[NgspiceMetric],
) -> Result<FixtureComparison, GateRunError> {
    validate_fresh_node_set(fixture, fresh)?;
    let net = validate_supply_shape(netlist_text)?;
    let trace = TransientSolver::new(&net, GATE_CONFIG)
        .map_err(|error| GateRunError::Evidence(format!("synthetic solver setup: {error}")))?
        .run()
        .map_err(|error| GateRunError::Evidence(format!("synthetic transient solve: {error}")))?;
    if trace.sample_count() != 1501 {
        return Err(GateRunError::Evidence(format!(
            "fixture {} produced {} samples instead of {}",
            fixture_name(fixture),
            trace.sample_count(),
            1501
        )));
    }
    let initial = trace.sample(0).ok_or_else(|| {
        GateRunError::Evidence(format!(
            "fixture {} has no initial sample",
            fixture_name(fixture)
        ))
    })?;
    for metric in fresh {
        let node = net.node_id(&metric.node).ok_or_else(|| {
            GateRunError::Evidence(format!(
                "fixture {} reference node {} is absent from the netlist",
                fixture_name(fixture),
                metric.node
            ))
        })?;
        let voltage = initial.get(node).ok_or_else(|| {
            GateRunError::Evidence(format!(
                "fixture {} initial sample is missing reference node {}",
                fixture_name(fixture),
                metric.node
            ))
        })?;
        if (*voltage - SUPPLY_VOLTS).abs() > 1e-12 {
            return Err(GateRunError::Evidence(format!(
                "fixture {} reference node {} does not start at 1.8 V",
                fixture_name(fixture),
                metric.node
            )));
        }
    }
    let references = fresh
        .iter()
        .map(|metric| {
            if !metric.minimum_volts.is_finite() || !metric.peak_seconds.is_finite() {
                return Err(GateRunError::Evidence(format!(
                    "fixture {} has a non-finite fresh reference for {}",
                    fixture_name(fixture),
                    metric.node
                )));
            }
            let peak_ps = metric.peak_seconds * 1e12;
            if !peak_ps.is_finite() {
                return Err(GateRunError::Evidence(format!(
                    "fixture {} peak time overflows picoseconds for {}",
                    fixture_name(fixture),
                    metric.node
                )));
            }
            Ok(ReferenceMetric::new(
                metric.node.clone(),
                metric.minimum_volts,
                SUPPLY_VOLTS - metric.minimum_volts,
                peak_ps,
            ))
        })
        .collect::<Result<Vec<_>, GateRunError>>()?;
    let comparison = compare_fixture(fixture_name(fixture), &trace, SUPPLY_VOLTS, &references)
        .map_err(|error| GateRunError::Evidence(format!("synthetic comparison: {error}")))?;
    let (expected_rows, expected_gated) = expected_fixture_counts(fixture);
    if comparison.rows.len() != expected_rows || comparison.gated_count() != expected_gated {
        return Err(GateRunError::Evidence(format!(
            "fixture {} comparison count drifted to {} rows and {} gated rows",
            fixture_name(fixture),
            comparison.rows.len(),
            comparison.gated_count()
        )));
    }
    Ok(comparison)
}

pub fn evaluate_synthetic_fixture(
    fixture: SyntheticFixture,
    netlist_text: &str,
    fresh: &[NgspiceMetric],
    frozen: &[FrozenAbMetric],
) -> SyntheticResult {
    if let Err(failure) = reproduce_frozen_reference(fresh, frozen) {
        let mut diagnostics = failure.structural_error.into_iter().collect::<Vec<_>>();
        diagnostics.extend(failure.mismatches.iter().map(|mismatch| {
            format!(
                "{} fresh minimum={} frozen minimum={} fresh peak={} frozen peak={}",
                mismatch.node,
                mismatch.fresh_minimum_volts,
                mismatch.frozen_minimum_volts,
                mismatch.fresh_peak_seconds,
                mismatch.frozen_peak_seconds,
            )
        }));
        return SyntheticResult {
            fixture,
            completeness: Completeness::Invalid,
            verdict: FixtureVerdict::Invalid,
            comparison: None,
            fresh_frozen_reproduction: FreshFrozenReproduction::Fail,
            reference_mismatches: failure.mismatches,
            diagnostics,
        };
    }

    match compare_synthetic_fixture(fixture, netlist_text, fresh) {
        Ok(comparison) => SyntheticResult {
            fixture,
            completeness: Completeness::Complete,
            verdict: if comparison.passes() {
                FixtureVerdict::Pass
            } else {
                FixtureVerdict::Fail
            },
            comparison: Some(comparison),
            fresh_frozen_reproduction: FreshFrozenReproduction::Pass,
            reference_mismatches: Vec::new(),
            diagnostics: Vec::new(),
        },
        Err(error) => SyntheticResult {
            fixture,
            completeness: Completeness::Invalid,
            verdict: FixtureVerdict::Invalid,
            comparison: None,
            fresh_frozen_reproduction: FreshFrozenReproduction::Pass,
            reference_mismatches: Vec::new(),
            diagnostics: vec![error.to_string()],
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Decimal {
    mantissa: i128,
    exponent: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DecimalInterval {
    lower: Decimal,
    upper: Decimal,
}

fn fixture_c_decimal_error(message: impl Into<String>) -> GateRunError {
    GateRunError::Evidence(format!("fixture-C decimal interval: {}", message.into()))
}

fn parse_decimal_token(token: &str) -> Result<Decimal, GateRunError> {
    if token.is_empty() || !token.is_ascii() {
        return Err(fixture_c_decimal_error(format!(
            "malformed decimal `{token}`"
        )));
    }

    let exponent_positions = token
        .bytes()
        .enumerate()
        .filter_map(|(index, byte)| matches!(byte, b'e' | b'E').then_some(index))
        .collect::<Vec<_>>();
    if exponent_positions.len() > 1 {
        return Err(fixture_c_decimal_error(format!(
            "malformed decimal `{token}`"
        )));
    }
    let (significand, explicit_exponent) = match exponent_positions.first().copied() {
        Some(index) => {
            let exponent_token = &token[index + 1..];
            if exponent_token.is_empty()
                || !exponent_token.bytes().enumerate().all(|(offset, byte)| {
                    byte.is_ascii_digit() || (offset == 0 && matches!(byte, b'+' | b'-'))
                })
                || exponent_token.len() == 1 && matches!(exponent_token.as_bytes()[0], b'+' | b'-')
            {
                return Err(fixture_c_decimal_error(format!(
                    "malformed decimal `{token}`"
                )));
            }
            let exponent = exponent_token.parse::<i32>().map_err(|_| {
                fixture_c_decimal_error(format!("decimal `{token}` has an invalid exponent"))
            })?;
            (&token[..index], exponent)
        }
        None => (token, 0),
    };

    let (negative, digits_token) = match significand.as_bytes().first() {
        Some(b'+') => (false, &significand[1..]),
        Some(b'-') => (true, &significand[1..]),
        _ => (false, significand),
    };
    if digits_token.is_empty() {
        return Err(fixture_c_decimal_error(format!(
            "malformed decimal `{token}`"
        )));
    }

    let mut mantissa = 0_i128;
    let mut decimal_places = 0_i32;
    let mut saw_decimal_point = false;
    let mut digit_count = 0_usize;
    for byte in digits_token.bytes() {
        if byte.is_ascii_digit() {
            mantissa = mantissa
                .checked_mul(10)
                .and_then(|value| value.checked_add(i128::from(byte - b'0')))
                .ok_or_else(|| {
                    fixture_c_decimal_error(format!("decimal `{token}` overflows i128"))
                })?;
            digit_count += 1;
            if saw_decimal_point {
                decimal_places = decimal_places.checked_add(1).ok_or_else(|| {
                    fixture_c_decimal_error(format!("decimal `{token}` has too much precision"))
                })?;
            }
        } else if byte == b'.' && !saw_decimal_point {
            saw_decimal_point = true;
        } else {
            return Err(fixture_c_decimal_error(format!(
                "malformed decimal `{token}`"
            )));
        }
    }
    if digit_count == 0 {
        return Err(fixture_c_decimal_error(format!(
            "malformed decimal `{token}`"
        )));
    }

    let exponent = explicit_exponent
        .checked_sub(decimal_places)
        .ok_or_else(|| {
            fixture_c_decimal_error(format!("decimal `{token}` has an out-of-range exponent"))
        })?;
    if negative {
        mantissa = mantissa
            .checked_neg()
            .ok_or_else(|| fixture_c_decimal_error(format!("decimal `{token}` overflows i128")))?;
    }
    Ok(Decimal { mantissa, exponent })
}

fn displayed_interval(token: &str) -> Result<DecimalInterval, GateRunError> {
    let center = parse_decimal_token(token)?;
    let exponent = center.exponent.checked_sub(1).ok_or_else(|| {
        fixture_c_decimal_error(format!(
            "decimal `{token}` has an out-of-range display unit"
        ))
    })?;
    let center_mantissa = center.mantissa.checked_mul(10).ok_or_else(|| {
        fixture_c_decimal_error(format!("decimal `{token}` overflows its display interval"))
    })?;
    let lower = center_mantissa.checked_sub(5).ok_or_else(|| {
        fixture_c_decimal_error(format!("decimal `{token}` overflows its display interval"))
    })?;
    let upper = center_mantissa.checked_add(5).ok_or_else(|| {
        fixture_c_decimal_error(format!("decimal `{token}` overflows its display interval"))
    })?;
    Ok(DecimalInterval {
        lower: Decimal {
            mantissa: lower,
            exponent,
        },
        upper: Decimal {
            mantissa: upper,
            exponent,
        },
    })
}

fn scale_decimal_to(
    value: Decimal,
    target_exponent: i32,
    context: &str,
) -> Result<i128, GateRunError> {
    let decimal_places = value
        .exponent
        .checked_sub(target_exponent)
        .ok_or_else(|| fixture_c_decimal_error(format!("{context} has incompatible exponents")))?;
    let decimal_places = usize::try_from(decimal_places)
        .map_err(|_| fixture_c_decimal_error(format!("{context} has incompatible exponents")))?;
    if value.mantissa == 0 {
        return Ok(0);
    }
    let mut scaled = value.mantissa;
    for _ in 0..decimal_places {
        scaled = scaled.checked_mul(10).ok_or_else(|| {
            fixture_c_decimal_error(format!("{context} overflows a common decimal exponent"))
        })?;
    }
    Ok(scaled)
}

fn common_decimal_exponent(
    values: impl IntoIterator<Item = Decimal>,
    context: &str,
) -> Result<i32, GateRunError> {
    values
        .into_iter()
        .map(|value| value.exponent)
        .min()
        .ok_or_else(|| fixture_c_decimal_error(format!("{context} has no decimal values")))
}

fn compare_decimal(
    left: Decimal,
    right: Decimal,
    context: &str,
) -> Result<std::cmp::Ordering, GateRunError> {
    let exponent = common_decimal_exponent([left, right], context)?;
    Ok(
        scale_decimal_to(left, exponent, context)?
            .cmp(&scale_decimal_to(right, exponent, context)?),
    )
}

fn subtract_decimal(left: Decimal, right: Decimal, context: &str) -> Result<Decimal, GateRunError> {
    let exponent = common_decimal_exponent([left, right], context)?;
    let mantissa = scale_decimal_to(left, exponent, context)?
        .checked_sub(scale_decimal_to(right, exponent, context)?)
        .ok_or_else(|| {
            fixture_c_decimal_error(format!("{context} overflows a common decimal exponent"))
        })?;
    Ok(Decimal { mantissa, exponent })
}

fn zero_decimal(exponent: i32) -> Decimal {
    Decimal {
        mantissa: 0,
        exponent,
    }
}

fn validate_interval(interval: DecimalInterval, context: &str) -> Result<(), GateRunError> {
    if compare_decimal(interval.lower, interval.upper, context)? == std::cmp::Ordering::Greater {
        return Err(fixture_c_decimal_error(format!(
            "{context} has lower bound above upper bound"
        )));
    }
    Ok(())
}

fn nonnegative_interval(
    interval: DecimalInterval,
    context: &str,
) -> Result<DecimalInterval, GateRunError> {
    validate_interval(interval, context)?;
    let zero = zero_decimal(interval.lower.exponent.min(interval.upper.exponent));
    if compare_decimal(interval.upper, zero, context)? == std::cmp::Ordering::Less {
        return Err(fixture_c_decimal_error(format!("{context} is negative")));
    }
    let lower = if compare_decimal(interval.lower, zero, context)? == std::cmp::Ordering::Less {
        zero
    } else {
        interval.lower
    };
    Ok(DecimalInterval {
        lower,
        upper: interval.upper,
    })
}

fn interval_intersection(
    left: DecimalInterval,
    right: DecimalInterval,
    context: &str,
) -> Result<DecimalInterval, GateRunError> {
    validate_interval(left, context)?;
    validate_interval(right, context)?;
    let lower = if compare_decimal(left.lower, right.lower, context)? == std::cmp::Ordering::Less {
        right.lower
    } else {
        left.lower
    };
    let upper = if compare_decimal(left.upper, right.upper, context)? == std::cmp::Ordering::Greater
    {
        right.upper
    } else {
        left.upper
    };
    if compare_decimal(lower, upper, context)? == std::cmp::Ordering::Greater {
        return Err(fixture_c_decimal_error(format!("{context} is empty")));
    }
    Ok(DecimalInterval { lower, upper })
}

fn absolute_error_interval(
    reference: Decimal,
    droop: DecimalInterval,
) -> Result<DecimalInterval, GateRunError> {
    validate_interval(droop, "PowerScope drop interval")?;
    let zero = zero_decimal(reference.exponent);
    if compare_decimal(reference, zero, "fixture-C reference drop")? != std::cmp::Ordering::Greater
    {
        return Err(fixture_c_decimal_error(
            "fixture-C reference drop must be positive",
        ));
    }

    let lower = match compare_decimal(reference, droop.lower, "PowerScope drop interval")? {
        std::cmp::Ordering::Less => {
            subtract_decimal(droop.lower, reference, "PowerScope error interval")?
        }
        std::cmp::Ordering::Equal | std::cmp::Ordering::Greater => {
            if compare_decimal(reference, droop.upper, "PowerScope drop interval")?
                == std::cmp::Ordering::Greater
            {
                subtract_decimal(reference, droop.upper, "PowerScope error interval")?
            } else {
                zero_decimal(reference.exponent.min(droop.lower.exponent))
            }
        }
    };
    let upper_from_lower =
        match compare_decimal(reference, droop.lower, "PowerScope drop interval")? {
            std::cmp::Ordering::Greater => {
                subtract_decimal(reference, droop.lower, "PowerScope error interval")?
            }
            std::cmp::Ordering::Equal | std::cmp::Ordering::Less => {
                subtract_decimal(droop.lower, reference, "PowerScope error interval")?
            }
        };
    let upper_from_upper =
        match compare_decimal(reference, droop.upper, "PowerScope drop interval")? {
            std::cmp::Ordering::Greater => {
                subtract_decimal(reference, droop.upper, "PowerScope error interval")?
            }
            std::cmp::Ordering::Equal | std::cmp::Ordering::Less => {
                subtract_decimal(droop.upper, reference, "PowerScope error interval")?
            }
        };
    let upper = if compare_decimal(
        upper_from_lower,
        upper_from_upper,
        "PowerScope error interval",
    )? == std::cmp::Ordering::Greater
    {
        upper_from_lower
    } else {
        upper_from_upper
    };
    Ok(DecimalInterval { lower, upper })
}

fn percentage_error_interval(
    reference: Decimal,
    percentage: DecimalInterval,
) -> Result<DecimalInterval, GateRunError> {
    let percentage = nonnegative_interval(percentage, "displayed percentage error")?;
    let zero = zero_decimal(reference.exponent);
    if compare_decimal(reference, zero, "fixture-C reference drop")? != std::cmp::Ordering::Greater
    {
        return Err(fixture_c_decimal_error(
            "fixture-C reference drop must be positive",
        ));
    }
    let multiply = |percentage: Decimal| -> Result<Decimal, GateRunError> {
        Ok(Decimal {
            mantissa: reference
                .mantissa
                .checked_mul(percentage.mantissa)
                .ok_or_else(|| {
                    fixture_c_decimal_error("reference and percentage multiplication overflows")
                })?,
            exponent: reference
                .exponent
                .checked_add(percentage.exponent)
                .and_then(|value| value.checked_sub(2))
                .ok_or_else(|| {
                    fixture_c_decimal_error("reference and percentage exponent overflows")
                })?,
        })
    };
    Ok(DecimalInterval {
        lower: multiply(percentage.lower)?,
        upper: multiply(percentage.upper)?,
    })
}

fn common_fixture_c_error_interval(
    reference: Decimal,
    droop: DecimalInterval,
    displayed_error: DecimalInterval,
    displayed_percentage: DecimalInterval,
) -> Result<DecimalInterval, GateRunError> {
    let implied_by_droop = absolute_error_interval(reference, droop)?;
    let displayed_error = nonnegative_interval(displayed_error, "displayed absolute error")?;
    let implied_by_percentage = percentage_error_interval(reference, displayed_percentage)?;
    let shared = interval_intersection(
        implied_by_droop,
        displayed_error,
        "PowerScope and displayed absolute-error intervals",
    )?;
    interval_intersection(shared, implied_by_percentage, "fixture-C error intervals")
}

fn fixture_c_interval_verdict(error: DecimalInterval, tolerance: Decimal) -> FixtureVerdict {
    if validate_interval(error, "fixture-C error interval").is_err() {
        return FixtureVerdict::Invalid;
    }
    match compare_decimal(error.upper, tolerance, "fixture-C tolerance") {
        Ok(std::cmp::Ordering::Less | std::cmp::Ordering::Equal) => FixtureVerdict::Pass,
        Ok(std::cmp::Ordering::Greater) => {
            match compare_decimal(error.lower, tolerance, "fixture-C tolerance") {
                Ok(std::cmp::Ordering::Greater) => FixtureVerdict::Fail,
                Ok(std::cmp::Ordering::Less | std::cmp::Ordering::Equal) | Err(_) => {
                    FixtureVerdict::Invalid
                }
            }
        }
        Err(_) => FixtureVerdict::Invalid,
    }
}

const FIXTURE_C_FROZEN_REFERENCE_SHA256: &str =
    "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c";
const FIXTURE_C_REFERENCE_TOKEN: &str = "1.200000000e-3";
const FIXTURE_C_TOLERANCE_TOKEN: &str = "2.400000000e-5";
const FIXTURE_C_PHASE_KEYS: [&str; 11] = [
    "output_preflight",
    "host_identity",
    "container_identity",
    "openroad_identity",
    "export",
    "export_validation",
    "parse",
    "benchmark",
    "manifest",
    "comparison",
    "gate",
];
const FIXTURE_C_FROZEN_REFERENCE_FIELDS: [&str; 4] = [
    "input_hashes_gate_reference",
    "manifest_input_sha256_gate_reference",
    "frozen_reference_sha256",
    "input_hashes.gate_reference",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureCPhaseStatus {
    Pass,
    Fail,
    NotRun,
}

impl FixtureCPhaseStatus {
    fn parse(token: &str) -> Option<Self> {
        match token {
            "PASS" => Some(Self::Pass),
            "FAIL" => Some(Self::Fail),
            "NOT_RUN" => Some(Self::NotRun),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureCOuterStatus {
    Pass,
    Fail,
}

impl FixtureCOuterStatus {
    fn parse(token: &str) -> Option<Self> {
        match token {
            "PASS" => Some(Self::Pass),
            "FAIL" => Some(Self::Fail),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureCBindingVerdict {
    Pass,
    Fail,
    Unavailable,
}

impl FixtureCBindingVerdict {
    fn parse_summary(token: &str) -> Option<Self> {
        match token {
            "PASS" => Some(Self::Pass),
            "FAIL" => Some(Self::Fail),
            "NOT_RUN" | "UNAVAILABLE" => Some(Self::Unavailable),
            _ => None,
        }
    }

    fn parse_detail(token: &str) -> Option<Self> {
        match token {
            "PASS" => Some(Self::Pass),
            "FAIL" => Some(Self::Fail),
            _ => None,
        }
    }

    fn as_fixture_verdict(self) -> Option<FixtureVerdict> {
        match self {
            Self::Pass => Some(FixtureVerdict::Pass),
            Self::Fail => Some(FixtureVerdict::Fail),
            Self::Unavailable => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FixtureCDetailedBinding {
    verdict: FixtureCBindingVerdict,
    reference_token: String,
    droop_token: String,
    absolute_error_token: String,
    percentage_token: String,
    tolerance_token: String,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedFixtureCBinding {
    summary: FixtureCBindingVerdict,
    summary_line: usize,
    detailed: Option<FixtureCDetailedBinding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FixtureCReportLayers {
    outer_commit_line: usize,
    scalar_report_commit_line: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParsedFixtureCOuterStatus {
    status: FixtureCOuterStatus,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureCResult {
    pub completeness: Completeness,
    pub verdict: FixtureVerdict,
    pub scalar_phases_complete: bool,
    pub portable_report: String,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureState {
    pub completeness: Completeness,
    pub verdict: FixtureVerdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportSet {
    pub a: Vec<u8>,
    pub b: Vec<u8>,
    pub c: Vec<u8>,
    pub decision: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportTargets {
    pub a: PathBuf,
    pub b: PathBuf,
    pub c: PathBuf,
    pub decision: PathBuf,
}

impl ReportTargets {
    pub fn from_prefix(prefix: &Path) -> Result<Self, GateRunError> {
        if prefix.as_os_str().is_empty() {
            return Err(GateRunError::InvalidRequest(
                "report output prefix is empty".into(),
            ));
        }

        let with_suffix = |suffix: &str| {
            let mut path = prefix.as_os_str().to_os_string();
            path.push(suffix);
            PathBuf::from(path)
        };
        Ok(Self {
            a: with_suffix("-a.txt"),
            b: with_suffix("-b.txt"),
            c: with_suffix("-c.txt"),
            decision: with_suffix("-decision.txt"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContainerId(String);

impl ContainerId {
    pub fn parse(token: &str) -> Result<ContainerId, GateRunError> {
        let valid_length = matches!(token.len(), 12 | 64);
        let valid_hex = token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'));
        if valid_length && valid_hex {
            Ok(Self(token.to_owned()))
        } else {
            Err(GateRunError::Evidence(format!(
                "invalid Docker container ID `{token}`"
            )))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub fn coalesce_container_ids(
    ids: &BTreeSet<ContainerId>,
) -> Result<BTreeSet<ContainerId>, GateRunError> {
    let full = ids
        .iter()
        .filter(|id| id.as_str().len() == 64)
        .collect::<Vec<_>>();
    let mut output = BTreeSet::new();

    for id in ids {
        if id.as_str().len() == 64 {
            output.insert(id.clone());
            continue;
        }

        let matches = full
            .iter()
            .filter(|full_id| full_id.as_str().starts_with(id.as_str()))
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [] => {
                output.insert(id.clone());
            }
            [unique] => {
                output.insert((**unique).clone());
            }
            _ => {
                return Err(GateRunError::Evidence(format!(
                    "ambiguous Docker container ID prefix `{}`",
                    id.as_str()
                )));
            }
        }
    }
    Ok(output)
}

/// One reviewed Docker call as recorded by the private day-5 shim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DockerCallKind {
    ImageInspect,
    InputHashRun,
    OpenroadVersionRun,
    OpenroadExportRun,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerReceipt {
    pub kind: DockerCallKind,
    pub completed: bool,
    pub cidfile: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptCollection {
    pub observations: Vec<DockerReceipt>,
    pub valid_cidfile_ids: BTreeSet<ContainerId>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptExpectation {
    CompleteScalarComparison,
    EarlyExit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptOutcome {
    pub valid: bool,
    pub attempt_count: usize,
    pub completion_count: usize,
    pub cidfile_count: usize,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct DockerReceiptSpec {
    kind: DockerCallKind,
    slot: usize,
    kind_token: &'static str,
    signature: &'static str,
    cidfile_path: Option<&'static str>,
}

const DAY5_RECEIPT_SPECS: [DockerReceiptSpec; 4] = [
    DockerReceiptSpec {
        kind: DockerCallKind::ImageInspect,
        slot: 1,
        kind_token: "image-inspect",
        signature: "image-inspect-v1",
        cidfile_path: None,
    },
    DockerReceiptSpec {
        kind: DockerCallKind::InputHashRun,
        slot: 2,
        kind_token: "input-hash-run",
        signature: "input-hash-run-v1",
        cidfile_path: Some("slot-2-input-hash-run/container-id"),
    },
    DockerReceiptSpec {
        kind: DockerCallKind::OpenroadVersionRun,
        slot: 3,
        kind_token: "openroad-version-run",
        signature: "openroad-version-run-v1",
        cidfile_path: Some("slot-3-openroad-version-run/container-id"),
    },
    DockerReceiptSpec {
        kind: DockerCallKind::OpenroadExportRun,
        slot: 4,
        kind_token: "openroad-export-run",
        signature: "openroad-export-run-v1",
        cidfile_path: Some("slot-4-openroad-export-run/container-id"),
    },
];

fn expected_receipt_name(spec: DockerReceiptSpec, completed: bool) -> String {
    let receipt_type = if completed { "completion" } else { "attempt" };
    format!("{receipt_type}-{}-{}.receipt", spec.slot, spec.kind_token)
}

fn expected_slot_name(spec: DockerReceiptSpec) -> String {
    format!("slot-{}-{}", spec.slot, spec.kind_token)
}

fn expected_receipt_bytes(spec: DockerReceiptSpec, completed: bool) -> String {
    let receipt_type = if completed { "completion" } else { "attempt" };
    let status = if completed { "SUCCESS" } else { "FORWARDED" };
    let cidfile_path = spec.cidfile_path.unwrap_or("-");
    format!(
        "powerscope-day5-docker-receipt-v1\n\
type={receipt_type}\n\
kind={}\n\
slot={}\n\
signature={}\n\
cidfile={cidfile_path}\n\
status={status}\n",
        spec.kind_token, spec.slot, spec.signature,
    )
}

fn receipt_diagnostic(diagnostics: &mut Vec<String>, message: impl Into<String>) {
    diagnostics.push(format!("Docker receipt: {}", message.into()));
}

fn regular_non_symlink(path: &Path) -> Result<bool, io::Error> {
    let metadata = fs::symlink_metadata(path)?;
    Ok(!metadata.file_type().is_symlink() && metadata.is_file())
}

fn directory_non_symlink(path: &Path) -> Result<bool, io::Error> {
    let metadata = fs::symlink_metadata(path)?;
    Ok(!metadata.file_type().is_symlink() && metadata.is_dir())
}

fn parse_day5_cidfile(path: &Path) -> Result<ContainerId, String> {
    if !regular_non_symlink(path).map_err(|error| error.to_string())? {
        return Err("is not a regular non-symlink file".into());
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let token_bytes = match bytes.len() {
        64 => &bytes[..64],
        65 if bytes[64] == b'\n' => &bytes[..64],
        _ => return Err("does not contain exactly one full container ID".into()),
    };
    if !token_bytes
        .iter()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return Err("does not contain exactly one full container ID".into());
    }
    let token = std::str::from_utf8(token_bytes)
        .expect("lowercase ASCII hex cidfile bytes are valid UTF-8");
    ContainerId::parse(token).map_err(|error| error.to_string())
}

fn receipt_entry_is_allowed(name: &str) -> bool {
    DAY5_RECEIPT_SPECS.iter().any(|spec| {
        name == expected_receipt_name(*spec, false)
            || name == expected_receipt_name(*spec, true)
            || name == expected_slot_name(*spec)
    })
}

fn collect_cidfile_from_namespace(
    collection: &mut ReceiptCollection,
    directory: &Path,
    spec: DockerReceiptSpec,
) {
    let Some(relative_path) = spec.cidfile_path else {
        return;
    };
    let namespace_name = expected_slot_name(spec);
    let namespace = directory.join(&namespace_name);
    match directory_non_symlink(&namespace) {
        Ok(true) => {}
        Ok(false) => {
            receipt_diagnostic(
                &mut collection.diagnostics,
                format!("cidfile namespace `{namespace_name}` is not a real directory"),
            );
            return;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => {
            receipt_diagnostic(
                &mut collection.diagnostics,
                format!("cannot inspect cidfile namespace `{namespace_name}`: {error}"),
            );
            return;
        }
    }
    let entries = match fs::read_dir(&namespace) {
        Ok(entries) => entries,
        Err(error) => {
            receipt_diagnostic(
                &mut collection.diagnostics,
                format!("cannot list cidfile namespace `{namespace_name}`: {error}"),
            );
            return;
        }
    };
    for entry in entries {
        match entry {
            Ok(entry) => match entry.file_name().into_string() {
                Ok(name) if name == "container-id" => match parse_day5_cidfile(&entry.path()) {
                    Ok(id) => {
                        collection.valid_cidfile_ids.insert(id);
                    }
                    Err(reason) => receipt_diagnostic(
                        &mut collection.diagnostics,
                        format!("cidfile `{relative_path}` {reason}"),
                    ),
                },
                Ok(name) => receipt_diagnostic(
                    &mut collection.diagnostics,
                    format!("unexpected entry `{name}` in cidfile namespace `{namespace_name}`"),
                ),
                Err(_) => receipt_diagnostic(
                    &mut collection.diagnostics,
                    format!("cidfile namespace `{namespace_name}` contains a non-UTF-8 entry name"),
                ),
            },
            Err(error) => receipt_diagnostic(
                &mut collection.diagnostics,
                format!("cannot read cidfile namespace `{namespace_name}` entry: {error}"),
            ),
        }
    }
}

/// Read every available receipt and cidfile without making cleanup depend on
/// perfect metadata.  The classifier later turns diagnostics into INVALID;
/// cleanup can still use every full, safely read cidfile ID.
pub fn collect_docker_receipts(directory: &Path) -> ReceiptCollection {
    let mut collection = ReceiptCollection {
        observations: Vec::new(),
        valid_cidfile_ids: BTreeSet::new(),
        diagnostics: Vec::new(),
    };

    match directory_non_symlink(directory) {
        Ok(true) => {}
        Ok(false) => {
            receipt_diagnostic(
                &mut collection.diagnostics,
                format!(
                    "receipt directory `{}` is not a real directory",
                    directory.display()
                ),
            );
            return collection;
        }
        Err(error) => {
            receipt_diagnostic(
                &mut collection.diagnostics,
                format!(
                    "cannot inspect receipt directory `{}`: {error}",
                    directory.display()
                ),
            );
            return collection;
        }
    }

    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            receipt_diagnostic(
                &mut collection.diagnostics,
                format!(
                    "cannot list receipt directory `{}`: {error}",
                    directory.display()
                ),
            );
            return collection;
        }
    };
    let mut names = BTreeSet::new();
    for entry in entries {
        match entry {
            Ok(entry) => match entry.file_name().into_string() {
                Ok(name) => {
                    if !receipt_entry_is_allowed(&name) {
                        receipt_diagnostic(
                            &mut collection.diagnostics,
                            format!("unexpected entry `{name}`"),
                        );
                    }
                    names.insert(name);
                }
                Err(_) => receipt_diagnostic(
                    &mut collection.diagnostics,
                    "receipt directory contains a non-UTF-8 entry name",
                ),
            },
            Err(error) => receipt_diagnostic(
                &mut collection.diagnostics,
                format!("cannot read receipt-directory entry: {error}"),
            ),
        }
    }

    for spec in DAY5_RECEIPT_SPECS {
        collect_cidfile_from_namespace(&mut collection, directory, spec);
    }

    for spec in DAY5_RECEIPT_SPECS {
        for completed in [false, true] {
            let name = expected_receipt_name(spec, completed);
            if !names.contains(&name) {
                continue;
            }
            let path = directory.join(&name);
            match regular_non_symlink(&path) {
                Ok(true) => {}
                Ok(false) => {
                    receipt_diagnostic(
                        &mut collection.diagnostics,
                        format!("receipt `{name}` is not a regular non-symlink file"),
                    );
                    continue;
                }
                Err(error) => {
                    receipt_diagnostic(
                        &mut collection.diagnostics,
                        format!("cannot inspect receipt `{name}`: {error}"),
                    );
                    continue;
                }
            }
            match fs::read_to_string(&path) {
                Ok(contents) if contents == expected_receipt_bytes(spec, completed) => {
                    collection.observations.push(DockerReceipt {
                        kind: spec.kind,
                        completed,
                        cidfile: spec.cidfile_path.map(PathBuf::from),
                    });
                }
                Ok(_) => receipt_diagnostic(
                    &mut collection.diagnostics,
                    format!("receipt `{name}` metadata is not the reviewed exact form"),
                ),
                Err(error) => receipt_diagnostic(
                    &mut collection.diagnostics,
                    format!("cannot read receipt `{name}`: {error}"),
                ),
            }
        }
    }
    collection
}

fn receipt_matches_event(
    receipt: &DockerReceipt,
    spec: DockerReceiptSpec,
    completed: bool,
) -> bool {
    receipt.kind == spec.kind
        && receipt.completed == completed
        && match (&receipt.cidfile, spec.cidfile_path) {
            (None, None) => true,
            (Some(actual), Some(expected)) => actual == Path::new(expected),
            _ => false,
        }
}

fn receipt_event_prefix_length(observations: &[DockerReceipt]) -> Result<usize, String> {
    if observations.len() > DAY5_RECEIPT_SPECS.len() * 2 {
        return Err("receipt observations continue past the four reviewed calls".into());
    }
    for (event, receipt) in observations.iter().enumerate() {
        let spec = DAY5_RECEIPT_SPECS[event / 2];
        let completed = event % 2 == 1;
        if !receipt_matches_event(receipt, spec, completed) {
            return Err("receipt observations are not a strict event prefix".into());
        }
    }
    Ok(observations.len())
}

fn expected_cidfile_count(completed_calls: usize) -> usize {
    DAY5_RECEIPT_SPECS
        .iter()
        .take(completed_calls)
        .filter(|spec| spec.cidfile_path.is_some())
        .count()
}

fn validate_cidfile_bindings(
    directory: &Path,
    completed_calls: usize,
    terminal_attempt: Option<usize>,
    diagnostics: &mut Vec<String>,
) {
    for (index, spec) in DAY5_RECEIPT_SPECS.iter().enumerate() {
        let Some(cidfile_path) = spec.cidfile_path else {
            continue;
        };
        let path = directory.join(cidfile_path);
        let belongs_to_completed_call = index < completed_calls;
        let belongs_to_terminal_attempt = terminal_attempt == Some(index);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if belongs_to_completed_call {
                    receipt_diagnostic(
                        diagnostics,
                        format!(
                            "completed `{}` receipt has no matching cidfile `{cidfile_path}`",
                            spec.kind_token
                        ),
                    );
                }
            }
            Err(error) => receipt_diagnostic(
                diagnostics,
                format!("cannot inspect cidfile `{cidfile_path}`: {error}"),
            ),
            Ok(_) if !belongs_to_completed_call && !belongs_to_terminal_attempt => {
                receipt_diagnostic(
                    diagnostics,
                    format!(
                        "cidfile `{cidfile_path}` exists beyond the strict receipt event prefix"
                    ),
                )
            }
            Ok(_) => {
                if let Err(reason) = parse_day5_cidfile(&path) {
                    receipt_diagnostic(diagnostics, format!("cidfile `{cidfile_path}` {reason}"));
                }
            }
        }
    }
}

/// Classify the private receipt transcript only after the caller has performed
/// cleanup with `collect_docker_receipts(...).valid_cidfile_ids`.
pub fn classify_docker_receipts(
    directory: &Path,
    expectation: ReceiptExpectation,
    child_succeeded: bool,
) -> ReceiptOutcome {
    let collection = collect_docker_receipts(directory);
    let mut diagnostics = collection.diagnostics;
    let attempt_count = collection
        .observations
        .iter()
        .filter(|receipt| !receipt.completed)
        .count();
    let completion_count = collection
        .observations
        .iter()
        .filter(|receipt| receipt.completed)
        .count();
    let cidfile_count = collection.valid_cidfile_ids.len();

    let event_prefix_length = match receipt_event_prefix_length(&collection.observations) {
        Ok(length) => length,
        Err(reason) => {
            receipt_diagnostic(&mut diagnostics, reason);
            0
        }
    };
    let completed_calls = event_prefix_length / 2;
    let terminal_attempt = (event_prefix_length % 2 == 1).then_some(completed_calls);
    let expected_cidfiles = expected_cidfile_count(completed_calls);
    validate_cidfile_bindings(
        directory,
        completed_calls,
        terminal_attempt,
        &mut diagnostics,
    );
    let maximum_cidfiles = expected_cidfiles
        + terminal_attempt
            .and_then(|index| DAY5_RECEIPT_SPECS[index].cidfile_path)
            .is_some() as usize;
    if !(expected_cidfiles..=maximum_cidfiles).contains(&cidfile_count) {
        receipt_diagnostic(
            &mut diagnostics,
            format!(
                "strict receipt event prefix permits {expected_cidfiles} through {maximum_cidfiles} valid cidfile IDs but has {cidfile_count}"
            ),
        );
    }

    let valid = match expectation {
        ReceiptExpectation::CompleteScalarComparison => {
            if event_prefix_length != DAY5_RECEIPT_SPECS.len() * 2
                || attempt_count != 4
                || completion_count != 4
                || cidfile_count != 3
            {
                receipt_diagnostic(
                    &mut diagnostics,
                    "complete scalar comparison requires the exact four-call receipt sequence",
                );
                false
            } else {
                true
            }
        }
        ReceiptExpectation::EarlyExit => {
            if child_succeeded {
                receipt_diagnostic(
                    &mut diagnostics,
                    "early receipt prefix disagrees with a successful fixture-C child",
                );
                false
            } else if event_prefix_length == DAY5_RECEIPT_SPECS.len() * 2 {
                receipt_diagnostic(
                    &mut diagnostics,
                    "early exit requires an incomplete strict receipt prefix",
                );
                false
            } else {
                true
            }
        }
    } && diagnostics.is_empty();

    ReceiptOutcome {
        valid,
        attempt_count,
        completion_count,
        cidfile_count,
        diagnostics,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupProof {
    pub owned_container_count: usize,
    pub cleanup_required: bool,
    pub all_recorded_ids_absent: bool,
    pub label_set_empty: bool,
}

fn exact_control_stdout<'a>(
    output: &'a ProcessOutput,
    context: &str,
) -> Result<&'a str, GateRunError> {
    if !output.success {
        return Err(GateRunError::Evidence(format!(
            "Docker {context} control command failed: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        )));
    }
    std::str::from_utf8(&output.stdout).map_err(|_| {
        GateRunError::Evidence(format!("Docker {context} control output is not UTF-8"))
    })
}

pub fn parse_labeled_container_ids(
    output: &ProcessOutput,
) -> Result<BTreeSet<ContainerId>, GateRunError> {
    let stdout = exact_control_stdout(output, "label list")?;
    let mut ids = BTreeSet::new();
    for line in stdout.split_terminator('\n') {
        if line.is_empty() || line.contains('\r') {
            return Err(GateRunError::Evidence(
                "Docker label list contains an empty or carriage-return ID line".into(),
            ));
        }
        ids.insert(ContainerId::parse(line)?);
    }
    if stdout.ends_with('\n') || stdout.is_empty() {
        Ok(ids)
    } else {
        Err(GateRunError::Evidence(
            "Docker label list does not end at an ID line boundary".into(),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnershipInspection {
    Owned,
    Absent,
}

fn inspect_ownership(
    output: &ProcessOutput,
    expected: &str,
    id: &ContainerId,
) -> Result<OwnershipInspection, GateRunError> {
    if !output.success {
        return Err(GateRunError::Evidence(format!(
            "Docker ownership inspect for `{}` failed: {}",
            id.as_str(),
            String::from_utf8_lossy(&output.stderr).trim_end()
        )));
    }
    let stdout = exact_control_stdout(output, "ownership inspect")?;
    if stdout == format!("{expected}\n") {
        Ok(OwnershipInspection::Owned)
    } else {
        Err(GateRunError::Evidence(format!(
            "Docker container `{}` has missing or different day-5 ownership",
            id.as_str()
        )))
    }
}

fn exact_absence_query(output: &ProcessOutput, id: &ContainerId) -> Result<bool, GateRunError> {
    if !output.success {
        Err(GateRunError::Evidence(format!(
            "Docker cannot prove container `{}` absent after cleanup",
            id.as_str()
        )))
    } else if !output.stderr.is_empty() {
        Err(GateRunError::Evidence(format!(
            "Docker absence query for `{}` wrote unexpected stderr",
            id.as_str()
        )))
    } else {
        Ok(output.stdout.is_empty())
    }
}

fn current_ownership_with_control<F>(
    control: &mut F,
    expected: &str,
    id: &ContainerId,
) -> Result<OwnershipInspection, GateRunError>
where
    F: for<'a> FnMut(DockerControl<'a>) -> Result<ProcessOutput, GateRunError>,
{
    let ownership = control(DockerControl::InspectOwnership(id.as_str()))?;
    if ownership.success {
        return inspect_ownership(&ownership, expected, id);
    }
    let absence = control(DockerControl::InspectAbsent(id.as_str()))?;
    if exact_absence_query(&absence, id)? {
        Ok(OwnershipInspection::Absent)
    } else {
        Err(GateRunError::Evidence(format!(
            "Docker ownership inspect for `{}` failed while the exact ID query still finds it",
            id.as_str()
        )))
    }
}

fn cleanup_one_owned_container_with_control<F>(
    control: &mut F,
    ownership_value: &str,
    id: &ContainerId,
    diagnostics: &mut Vec<String>,
) where
    F: for<'a> FnMut(DockerControl<'a>) -> Result<ProcessOutput, GateRunError>,
{
    if !recheck_owned_container(control, ownership_value, id, diagnostics) {
        return;
    }

    let stopped = match control(DockerControl::Stop(id.as_str())) {
        Ok(output) => output,
        Err(error) => {
            diagnostics.push(error.to_string());
            return;
        }
    };
    match control(DockerControl::InspectAbsent(id.as_str()))
        .and_then(|output| exact_absence_query(&output, id))
    {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => {
            diagnostics.push(error.to_string());
            return;
        }
    }

    if !stopped.success {
        if !recheck_owned_container(control, ownership_value, id, diagnostics) {
            return;
        }
        let killed = match control(DockerControl::Kill(id.as_str())) {
            Ok(output) => output,
            Err(error) => {
                diagnostics.push(error.to_string());
                return;
            }
        };
        match control(DockerControl::InspectAbsent(id.as_str()))
            .and_then(|output| exact_absence_query(&output, id))
        {
            Ok(true) => return,
            Ok(false) if killed.success => {}
            Ok(false) => {
                diagnostics.push(format!(
                    "Docker could not kill owned container `{}`: {}",
                    id.as_str(),
                    String::from_utf8_lossy(&killed.stderr).trim_end()
                ));
                return;
            }
            Err(error) => {
                diagnostics.push(error.to_string());
                return;
            }
        }
    }

    if !recheck_owned_container(control, ownership_value, id, diagnostics) {
        return;
    }
    let removed = match control(DockerControl::Remove(id.as_str())) {
        Ok(output) => output,
        Err(error) => {
            diagnostics.push(error.to_string());
            return;
        }
    };
    match control(DockerControl::InspectAbsent(id.as_str()))
        .and_then(|output| exact_absence_query(&output, id))
    {
        Ok(true) => {}
        Ok(false) => diagnostics.push(format!(
            "Docker could not remove owned container `{}`: {}",
            id.as_str(),
            String::from_utf8_lossy(&removed.stderr).trim_end()
        )),
        Err(error) => diagnostics.push(error.to_string()),
    }
}

fn recheck_owned_container<F>(
    control: &mut F,
    ownership_value: &str,
    id: &ContainerId,
    diagnostics: &mut Vec<String>,
) -> bool
where
    F: for<'a> FnMut(DockerControl<'a>) -> Result<ProcessOutput, GateRunError>,
{
    match current_ownership_with_control(control, ownership_value, id) {
        Ok(OwnershipInspection::Owned) => true,
        Ok(OwnershipInspection::Absent) => false,
        Err(error) => {
            diagnostics.push(error.to_string());
            false
        }
    }
}

/// The full cleanup observation, including IDs found by the final ownership
/// sweep. The IDs are deliberately absent from portable reports but let the
/// binary's portability check scan every private identifier it observed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupOutcome {
    pub proof: CleanupProof,
    pub observed_container_ids: BTreeSet<ContainerId>,
}

/// Safely reclaim only containers proved to have this exact attempt ownership
/// through a reviewed Docker-control callback. The caller must collect
/// cidfiles before calling this function and classify their receipt transcript
/// only after this function returns a proof.
pub fn clean_owned_containers_with_control<F>(
    ownership_value: &str,
    recorded: &BTreeSet<ContainerId>,
    mut control: F,
) -> Result<CleanupOutcome, GateRunError>
where
    F: for<'a> FnMut(DockerControl<'a>) -> Result<ProcessOutput, GateRunError>,
{
    validate_ownership_value(ownership_value)?;
    let full_label = format!("{DAY5_OWNERSHIP_LABEL_KEY}={ownership_value}");
    let mut diagnostics = Vec::new();
    let label_ids = match control(DockerControl::ListByLabel(&full_label)) {
        Ok(output) => match parse_labeled_container_ids(&output) {
            Ok(ids) => ids,
            Err(error) => {
                diagnostics.push(error.to_string());
                BTreeSet::new()
            }
        },
        Err(error) => {
            diagnostics.push(error.to_string());
            BTreeSet::new()
        }
    };

    let mut discovered = recorded.clone();
    discovered.extend(label_ids);
    let all_ids = coalesce_container_ids(&discovered)?;

    let mut present_owned = BTreeSet::new();
    for id in &all_ids {
        match current_ownership_with_control(&mut control, ownership_value, id) {
            Ok(OwnershipInspection::Owned) => {
                present_owned.insert(id.clone());
            }
            Ok(OwnershipInspection::Absent) => {}
            Err(error) => diagnostics.push(error.to_string()),
        }
    }

    for id in &present_owned {
        cleanup_one_owned_container_with_control(
            &mut control,
            ownership_value,
            id,
            &mut diagnostics,
        );
    }

    let mut label_set_empty = false;
    match control(DockerControl::ListByLabel(&full_label)) {
        Ok(output) => match parse_labeled_container_ids(&output) {
            Ok(ids) if ids.is_empty() => label_set_empty = true,
            Ok(_) => diagnostics
                .push("Docker label sweep still finds owned containers after cleanup".into()),
            Err(error) => diagnostics.push(error.to_string()),
        },
        Err(error) => diagnostics.push(error.to_string()),
    }
    let mut all_recorded_ids_absent = true;
    for id in &all_ids {
        match control(DockerControl::InspectAbsent(id.as_str()))
            .and_then(|output| exact_absence_query(&output, id))
        {
            Ok(true) => {}
            Ok(false) => {
                all_recorded_ids_absent = false;
                diagnostics.push(format!(
                    "Docker container `{}` still exists after cleanup",
                    id.as_str()
                ));
            }
            Err(error) => {
                all_recorded_ids_absent = false;
                diagnostics.push(error.to_string());
            }
        }
    }

    if !diagnostics.is_empty() {
        return Err(GateRunError::Evidence(format!(
            "Docker cleanup failed: {}",
            diagnostics.join("; ")
        )));
    }

    Ok(CleanupOutcome {
        proof: CleanupProof {
            owned_container_count: present_owned.len(),
            cleanup_required: !present_owned.is_empty(),
            all_recorded_ids_absent,
            label_set_empty,
        },
        observed_container_ids: all_ids,
    })
}

/// Compatibility wrapper for direct production/library callers. Binary
/// orchestration uses the callback form above so its fake runtime can verify
/// every control call without receiving an executable path.
pub fn clean_owned_containers(
    docker: &ResolvedDocker,
    ownership_value: &str,
    recorded: &BTreeSet<ContainerId>,
) -> Result<CleanupProof, GateRunError> {
    clean_owned_containers_with_control(ownership_value, recorded, |control| {
        run_docker_control(docker, control)
    })
    .map(|outcome| outcome.proof)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerEvidenceSummary {
    pub receipts_valid: bool,
    pub attempt_count: usize,
    pub completion_count: usize,
    pub cidfile_count: usize,
    pub owned_container_count: usize,
    pub cleanup_required: bool,
    pub all_recorded_ids_absent: bool,
    pub label_set_empty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenHashSummary {
    pub gate_contract: String,
    pub fixture_a: String,
    pub fixture_b: String,
    pub fixture_c_analysis: String,
    pub reference: String,
}

pub struct PortabilityContext<'a> {
    pub attempt_token: Option<&'a str>,
    pub observed_container_ids: &'a BTreeSet<ContainerId>,
    pub approved_scratch_paths: [&'a str; 3],
}

fn portability_error(report: &str, issue: &str) -> GateRunError {
    GateRunError::Evidence(format!("report portability rejected {report}: {issue}"))
}

fn validate_approved_scratch_paths(paths: [&str; 3]) -> Result<(), GateRunError> {
    let [raw, compact, docker] = paths;
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.contains('\\')
        || raw.contains("..")
        || !raw.starts_with("scratch/fixture-c/day5-")
        || !raw.ends_with("-raw")
    {
        return Err(GateRunError::Evidence(
            "approved fixture-C raw scratch path is invalid".into(),
        ));
    }
    let base = raw
        .strip_suffix("-raw")
        .expect("validated raw scratch path retains its suffix");
    let run_label = base
        .strip_prefix("scratch/fixture-c/day5-")
        .expect("validated raw scratch path retains its prefix");
    if run_label.is_empty()
        || !run_label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(GateRunError::Evidence(
            "approved fixture-C scratch label is invalid".into(),
        ));
    }
    if compact != format!("{base}-c.txt") || docker != format!("{base}-docker") {
        return Err(GateRunError::Evidence(
            "approved fixture-C scratch paths do not share one safe prefix".into(),
        ));
    }
    Ok(())
}

fn trim_portability_token(token: &str) -> &str {
    token.trim_matches(|character: char| {
        matches!(
            character,
            '#' | '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';'
        )
    })
}

fn has_absolute_path_shape(token: &str) -> bool {
    let bytes = token.as_bytes();
    token.starts_with('/')
        || token.starts_with("~/")
        || token.starts_with('\\')
        || (bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'/' | b'\\'))
}

fn is_known_secret_field(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "AWS_ACCESS_KEY_ID"
            | "AWS_SECRET_ACCESS_KEY"
            | "AWS_SESSION_TOKEN"
            | "ANTHROPIC_API_KEY"
            | "OPENAI_API_KEY"
            | "GITHUB_TOKEN"
            | "GH_TOKEN"
            | "DOCKER_AUTH_CONFIG"
            | "DOCKER_PASSWORD"
            | "CI_JOB_TOKEN"
            | "NPM_TOKEN"
            | "PYPI_TOKEN"
            | "CARGO_REGISTRY_TOKEN"
            | "ATTEMPT_TOKEN"
    ) || upper.ends_with("_TOKEN")
        || upper.ends_with("_SECRET")
        || upper.ends_with("_PASSWORD")
        || upper.ends_with("_API_KEY")
        || upper.ends_with("_PRIVATE_KEY")
}

fn is_portability_field_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

fn parse_portability_field(text: &str) -> Option<(&str, &str)> {
    let delimiter = text.find(|character| matches!(character, '=' | ':'))?;
    let key = text[..delimiter].trim();
    if !is_portability_field_key(key) {
        return None;
    }
    let value = trim_portability_token(text[delimiter + 1..].trim());
    Some((key, value))
}

fn token_stream_field_key(raw_token: &str) -> Option<&str> {
    let token = trim_portability_token(raw_token);
    let key = token.rsplit('=').next().unwrap_or(token);
    is_portability_field_key(key).then_some(key)
}

fn is_path_field_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    matches!(lower.as_str(), "path" | "file" | "directory" | "dir")
        || lower.ends_with("_path")
        || lower.ends_with("_file")
        || lower.ends_with("_directory")
        || lower.ends_with("_dir")
}

fn path_value_is_approved(value: &str, context: &PortabilityContext<'_>) -> bool {
    context
        .approved_scratch_paths
        .iter()
        .any(|path| *path == value)
}

fn is_path_shaped_value(value: &str) -> bool {
    value.contains('/')
        || value.contains('\\')
        || value.starts_with('~')
        || has_absolute_path_shape(value)
}

fn validate_portability_field(
    report: &str,
    key: &str,
    value: &str,
    context: &PortabilityContext<'_>,
) -> Result<(), GateRunError> {
    let lower = key.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "pid" | "process" | "process_id" | "session" | "session_id"
    ) {
        return Err(portability_error(report, "process or session field"));
    }
    if key.eq_ignore_ascii_case("PATH") {
        return Err(portability_error(report, "PATH field"));
    }
    if is_known_secret_field(key) {
        return Err(portability_error(report, "secret environment field"));
    }

    let value_is_single_token = !value.chars().any(char::is_whitespace);
    if is_path_field_key(key) || (value_is_single_token && is_path_shaped_value(value)) {
        if path_value_is_approved(value, context) {
            return Ok(());
        }
        return Err(portability_error(report, "unapproved path-valued field"));
    }
    Ok(())
}

fn contains_exact_portability_token(text: &str, value: &str) -> bool {
    text.match_indices(value).any(|(offset, _)| {
        let before = offset
            .checked_sub(1)
            .and_then(|index| text.as_bytes().get(index))
            .copied();
        let after = text.as_bytes().get(offset + value.len()).copied();
        let is_identifier_byte = |byte: Option<u8>| {
            byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        };
        !is_identifier_byte(before) && !is_identifier_byte(after)
    })
}

fn validate_portability_token(
    report: &str,
    raw_token: &str,
    next_raw_token: Option<&str>,
    context: &PortabilityContext<'_>,
) -> Result<(), GateRunError> {
    let token = trim_portability_token(raw_token);
    if token.is_empty() {
        return Ok(());
    }
    if has_absolute_path_shape(token) {
        return Err(portability_error(report, "absolute path"));
    }
    if token.contains('=') {
        let fields = token
            .split('=')
            .map(trim_portability_token)
            .collect::<Vec<_>>();
        for pair in fields.windows(2) {
            let [key, value] = pair else {
                unreachable!("windows of two always has two fields");
            };
            if is_portability_field_key(key) {
                validate_portability_field(report, key, value, context)?;
            }
            if let Some((nested_key, nested_value)) = parse_portability_field(value) {
                validate_portability_field(report, nested_key, nested_value, context)?;
            }
        }
    } else if let Some((key, value)) = parse_portability_field(token) {
        let value = if value.is_empty() {
            next_raw_token
                .map(trim_portability_token)
                .unwrap_or_default()
        } else {
            value
        };
        validate_portability_field(report, key, value, context)?;
    }

    // `A/B` is the literal frozen all-pass rule's fixture notation, not a path.
    if !token.contains('=') && !token.contains(':') && token.contains('/') && token != "A/B" {
        if !path_value_is_approved(token, context) {
            return Err(portability_error(report, "unapproved relative path"));
        }
    }
    Ok(())
}

fn validate_portability_text(
    name: &str,
    bytes: &[u8],
    context: &PortabilityContext<'_>,
) -> Result<(), GateRunError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| portability_error(name, "non-UTF-8 bytes"))?;
    if let Some(token) = context.attempt_token {
        if !token.is_empty() && contains_exact_portability_token(text, token) {
            return Err(portability_error(name, "Docker attempt token"));
        }
    }
    for id in context.observed_container_ids {
        if contains_exact_portability_token(text, id.as_str()) {
            return Err(portability_error(name, "observed Docker container ID"));
        }
    }

    for line in text.lines() {
        let line = line.trim_start();
        let content = line.strip_prefix('#').map(str::trim_start).unwrap_or(line);
        if let Some((key, value)) = parse_portability_field(content) {
            validate_portability_field(name, key, value, context)?;
        }
        let tokens = content.split_whitespace().collect::<Vec<_>>();
        for (index, raw_token) in tokens.iter().enumerate() {
            validate_portability_token(name, raw_token, tokens.get(index + 1).copied(), context)?;
            let Some(key) = token_stream_field_key(raw_token) else {
                continue;
            };
            let Some(separator) = tokens
                .get(index + 1)
                .map(|token| trim_portability_token(token))
            else {
                continue;
            };
            if matches!(separator, ":" | "=") {
                let value = tokens
                    .get(index + 2)
                    .map(|token| trim_portability_token(token))
                    .unwrap_or_default();
                validate_portability_field(name, key, value, context)?;
            }
        }
    }
    Ok(())
}

pub fn validate_portable_reports(
    reports: &ReportSet,
    context: &PortabilityContext<'_>,
) -> Result<(), GateRunError> {
    validate_approved_scratch_paths(context.approved_scratch_paths)?;
    for (name, bytes) in [
        ("A", reports.a.as_slice()),
        ("B", reports.b.as_slice()),
        ("C", reports.c.as_slice()),
        ("decision", reports.decision.as_slice()),
    ] {
        validate_portability_text(name, bytes, context)?;
    }
    Ok(())
}

trait PrivateReportWriter {
    fn write_all(&mut self, file: &mut File, bytes: &[u8]) -> io::Result<()>;
    fn sync_all(&mut self, file: &File) -> io::Result<()>;
}

struct FilesystemReportWriter;

impl PrivateReportWriter for FilesystemReportWriter {
    fn write_all(&mut self, file: &mut File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }

    fn sync_all(&mut self, file: &File) -> io::Result<()> {
        file.sync_all()
    }
}

trait PrivateReportTempRemover {
    fn remove_file(&mut self, path: &Path) -> io::Result<()>;
}

struct FilesystemReportTempRemover;

impl PrivateReportTempRemover for FilesystemReportTempRemover {
    fn remove_file(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }
}

trait PrivatePublicationWarningSink {
    fn warn(&mut self, message: &str) -> io::Result<()>;
}

struct StderrPublicationWarningSink;

impl PrivatePublicationWarningSink for StderrPublicationWarningSink {
    fn warn(&mut self, message: &str) -> io::Result<()> {
        let mut stderr = io::stderr().lock();
        writeln!(stderr, "warning: {message}")
    }
}

const DECISION_TEMP_CLEANUP_WARNING: &str =
    "decision report was published but its private temporary remains; manual review is required before another attempt";

struct PendingReport {
    temp: PathBuf,
    file: Option<File>,
}

static PRIVATE_REPORT_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn ensure_report_target_vacant(target: &Path) -> Result<(), GateRunError> {
    match fs::symlink_metadata(target) {
        Ok(_) => Err(GateRunError::Publication(
            "report target is already occupied".into(),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(GateRunError::Publication(format!(
            "could not lstat report target: {error}"
        ))),
    }
}

fn report_target_parent(target: &Path) -> Result<&Path, GateRunError> {
    let parent = target
        .parent()
        .ok_or_else(|| GateRunError::Publication("report target has no parent directory".into()))?;
    Ok(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })
}

fn reject_crash_leftover_private_report_temps(
    entries: &[(&PathBuf, &[u8])],
) -> Result<(), GateRunError> {
    let mut parents = BTreeSet::new();
    for (target, _) in entries {
        parents.insert(report_target_parent(target)?.to_path_buf());
    }

    for parent in parents {
        let directory = fs::read_dir(&parent).map_err(|error| {
            GateRunError::Publication(format!(
                "could not inspect report target parent for private temporary files: {error}"
            ))
        })?;
        for entry in directory {
            let entry = entry.map_err(|error| {
                GateRunError::Publication(format!(
                    "could not inspect a report target parent entry: {error}"
                ))
            })?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".powerscope-report-")
            {
                return Err(GateRunError::Publication(
                    "a private report temporary from an earlier interrupted attempt requires manual review"
                        .into(),
                ));
            }
        }
    }
    Ok(())
}

fn create_private_report_temp(
    target: &Path,
    ordinal: usize,
) -> Result<PendingReport, GateRunError> {
    let parent = report_target_parent(target)?;
    for _ in 0..128 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| {
                GateRunError::Publication(format!("system clock is before the Unix epoch: {error}"))
            })?
            .as_nanos();
        let sequence = PRIVATE_REPORT_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temp = parent.join(format!(
            ".powerscope-report-{nanos}-{sequence}-{ordinal}.tmp"
        ));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => {
                return Ok(PendingReport {
                    temp,
                    file: Some(file),
                });
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(GateRunError::Publication(format!(
                    "could not create private report temporary: {error}"
                )));
            }
        }
    }
    Err(GateRunError::Publication(
        "could not allocate a unique private report temporary".into(),
    ))
}

fn remove_private_report_temps(
    pending: &mut [PendingReport],
    remover: &mut dyn PrivateReportTempRemover,
) {
    for report in pending.iter_mut() {
        report.file.take();
    }
    for report in pending {
        if let Err(error) = remover.remove_file(&report.temp) {
            if error.kind() != io::ErrorKind::NotFound {
                // The final report has never been written through this private name, so there is
                // no safe recovery action here. The caller returns the original publication error.
            }
        }
    }
}

fn publish_report_set_with_writer(
    targets: &ReportTargets,
    reports: &ReportSet,
    before_link: &mut dyn FnMut(&Path) -> Result<(), GateRunError>,
    writer: &mut dyn PrivateReportWriter,
) -> Result<Vec<PathBuf>, GateRunError> {
    let mut remover = FilesystemReportTempRemover;
    let mut warnings = StderrPublicationWarningSink;
    publish_report_set_with_dependencies(
        targets,
        reports,
        before_link,
        writer,
        &mut remover,
        &mut warnings,
    )
}

fn publish_report_set_with_dependencies(
    targets: &ReportTargets,
    reports: &ReportSet,
    before_link: &mut dyn FnMut(&Path) -> Result<(), GateRunError>,
    writer: &mut dyn PrivateReportWriter,
    remover: &mut dyn PrivateReportTempRemover,
    warnings: &mut dyn PrivatePublicationWarningSink,
) -> Result<Vec<PathBuf>, GateRunError> {
    let entries = [
        (&targets.a, reports.a.as_slice()),
        (&targets.b, reports.b.as_slice()),
        (&targets.c, reports.c.as_slice()),
        (&targets.decision, reports.decision.as_slice()),
    ];

    for (target, _) in entries {
        ensure_report_target_vacant(target)?;
    }
    reject_crash_leftover_private_report_temps(&entries)?;

    let mut pending = Vec::with_capacity(entries.len());
    for (ordinal, (target, _)) in entries.iter().enumerate() {
        match create_private_report_temp(target, ordinal) {
            Ok(temp) => pending.push(temp),
            Err(error) => {
                remove_private_report_temps(&mut pending, remover);
                return Err(error);
            }
        }
    }

    for (report, (_, bytes)) in pending.iter_mut().zip(entries.iter()) {
        let file = report
            .file
            .as_mut()
            .expect("created private report temporary retains an open file");
        if let Err(error) = writer.write_all(file, bytes) {
            remove_private_report_temps(&mut pending, remover);
            return Err(GateRunError::Publication(format!(
                "could not write private report temporary: {error}"
            )));
        }
    }
    for report in &pending {
        let file = report
            .file
            .as_ref()
            .expect("written private report temporary retains an open file");
        if let Err(error) = writer.sync_all(file) {
            remove_private_report_temps(&mut pending, remover);
            return Err(GateRunError::Publication(format!(
                "could not sync private report temporary: {error}"
            )));
        }
    }
    for report in &mut pending {
        report.file.take();
    }

    for (target, _) in entries {
        if let Err(error) = ensure_report_target_vacant(target) {
            remove_private_report_temps(&mut pending, remover);
            return Err(error);
        }
    }

    let mut published = Vec::with_capacity(entries.len());
    for index in 0..entries.len() {
        let target = entries[index].0;
        if let Err(error) = before_link(target) {
            remove_private_report_temps(&mut pending[index..], remover);
            return Err(error);
        }
        if let Err(error) = fs::hard_link(&pending[index].temp, target) {
            remove_private_report_temps(&mut pending[index..], remover);
            return Err(GateRunError::Publication(format!(
                "could not hard-link private report temporary: {error}"
            )));
        }
        if let Err(error) = remover.remove_file(&pending[index].temp) {
            if index == entries.len() - 1 {
                let _ = warnings.warn(DECISION_TEMP_CLEANUP_WARNING);
                published.push(target.to_path_buf());
                return Ok(published);
            }
            remove_private_report_temps(&mut pending[index + 1..], remover);
            return Err(GateRunError::Publication(format!(
                "could not remove linked private report temporary: {error}"
            )));
        }
        published.push(target.to_path_buf());
    }
    Ok(published)
}

pub fn publish_report_set(
    targets: &ReportTargets,
    reports: &ReportSet,
) -> Result<Vec<PathBuf>, GateRunError> {
    publish_report_set_with_hook(targets, reports, &mut |_| Ok(()))
}

pub fn publish_report_set_with_hook(
    targets: &ReportTargets,
    reports: &ReportSet,
    before_link: &mut dyn FnMut(&Path) -> Result<(), GateRunError>,
) -> Result<Vec<PathBuf>, GateRunError> {
    let mut writer = FilesystemReportWriter;
    publish_report_set_with_writer(targets, reports, before_link, &mut writer)
}

fn completeness_name(completeness: Completeness) -> &'static str {
    match completeness {
        Completeness::Complete => "COMPLETE",
        Completeness::Invalid => "INVALID",
    }
}

fn fixture_verdict_name(verdict: FixtureVerdict) -> &'static str {
    match verdict {
        FixtureVerdict::Pass => "PASS",
        FixtureVerdict::Fail => "FAIL",
        FixtureVerdict::Invalid => "INVALID",
    }
}

fn decision_name(decision: GateDecision) -> &'static str {
    match decision {
        GateDecision::Go => "GO",
        GateDecision::Kill => "KILL",
        GateDecision::Invalid => "INVALID",
    }
}

fn fresh_frozen_reproduction_name(reproduction: FreshFrozenReproduction) -> &'static str {
    match reproduction {
        FreshFrozenReproduction::Pass => "PASS",
        FreshFrozenReproduction::Fail => "FAIL",
        FreshFrozenReproduction::Unavailable => "UNAVAILABLE",
    }
}

pub fn render_synthetic_report(
    measured_commit: &str,
    tool_fields: [(&str, &str); 4],
    hashes: &FrozenHashSummary,
    result: &SyntheticResult,
) -> Vec<u8> {
    let fixture = fixture_name(result.fixture);
    let (expected_rows, expected_gated) = expected_fixture_counts(result.fixture);
    let (observed_rows, observed_gated) = result
        .comparison
        .as_ref()
        .map(|comparison| (comparison.rows.len(), comparison.gated_count()))
        .unwrap_or((0, 0));
    let reproduction = fresh_frozen_reproduction_name(result.fresh_frozen_reproduction);

    let mut report = String::from("# PowerScope week-one synthetic gate report\n");
    report.push_str(&format!("# fixture={fixture}\n"));
    report.push_str(&format!("# measured_commit_sha={measured_commit}\n"));
    for (key, value) in tool_fields {
        report.push_str(&format!("# {key}={value}\n"));
    }
    report.push_str(&format!(
        "# frozen_hash_gate_contract_sha256={}\n",
        hashes.gate_contract
    ));
    report.push_str(&format!(
        "# frozen_hash_fixture_a_sha256={}\n",
        hashes.fixture_a
    ));
    report.push_str(&format!(
        "# frozen_hash_fixture_b_sha256={}\n",
        hashes.fixture_b
    ));
    report.push_str(&format!(
        "# frozen_hash_fixture_c_analysis_sha256={}\n",
        hashes.fixture_c_analysis
    ));
    report.push_str(&format!(
        "# frozen_hash_reference_sha256={}\n",
        hashes.reference
    ));
    report.push_str("# timestep_ps=1\n# window_ps=1500\n");
    report.push_str(&format!(
        "# completeness={}\n",
        completeness_name(result.completeness)
    ));
    report.push_str(&format!("# fresh_frozen_reproduction={reproduction}\n"));
    report.push_str(&format!(
        "# fresh_frozen_mismatch_count={}\n",
        result.reference_mismatches.len()
    ));
    report.push_str(&format!("# expected_node_count={expected_rows}\n"));
    report.push_str(&format!("# expected_gated_count={expected_gated}\n"));
    report.push_str(&format!("# node_count={observed_rows}\n"));
    report.push_str(&format!("# gated_count={observed_gated}\n"));
    for mismatch in &result.reference_mismatches {
        report.push_str(&format!(
            "# fresh_frozen_mismatch node={} fresh_minimum_V={:.17e} frozen_minimum_V={:.17e} fresh_peak_s={:.17e} frozen_peak_s={:.17e}\n",
            mismatch.node,
            mismatch.fresh_minimum_volts,
            mismatch.frozen_minimum_volts,
            mismatch.fresh_peak_seconds,
            mismatch.frozen_peak_seconds,
        ));
    }
    if !result.diagnostics.is_empty() {
        report.push_str(&format!(
            "# diagnostic_count={}\n",
            result.diagnostics.len()
        ));
    }
    if let Some(comparison) = &result.comparison {
        report.push_str(&comparison.render_report());
    } else {
        report.push_str("# comparison=UNAVAILABLE\n");
    }
    report.push_str(&format!(
        "# verdict={}\n",
        fixture_verdict_name(result.verdict)
    ));
    report.into_bytes()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureCFailureClass {
    None,
    NotStartedPreflight,
    NotStartedCargoIdentity,
    ChildReportedInvalid,
    ChildEvidenceInvalid,
    ChildTimeout,
    ChildTimeoutForced,
    ChildInterrupted,
    ChildInterruptedForced,
    ChildForcedTermination,
}

impl FixtureCFailureClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::NotStartedPreflight => "NOT_STARTED_PREFLIGHT",
            Self::NotStartedCargoIdentity => "NOT_STARTED_CARGO_IDENTITY",
            Self::ChildReportedInvalid => "CHILD_REPORTED_INVALID",
            Self::ChildEvidenceInvalid => "CHILD_EVIDENCE_INVALID",
            Self::ChildTimeout => "CHILD_TIMEOUT",
            Self::ChildTimeoutForced => "CHILD_TIMEOUT_FORCED",
            Self::ChildInterrupted => "CHILD_INTERRUPTED",
            Self::ChildInterruptedForced => "CHILD_INTERRUPTED_FORCED",
            Self::ChildForcedTermination => "CHILD_FORCED_TERMINATION",
        }
    }
}

pub fn render_fixture_c_report_with_failure_class(
    result: &FixtureCResult,
    failure_class: FixtureCFailureClass,
) -> Vec<u8> {
    if result.completeness == Completeness::Complete
        && matches!(result.verdict, FixtureVerdict::Pass | FixtureVerdict::Fail)
        && !result.portable_report.is_empty()
    {
        return result.portable_report.as_bytes().to_vec();
    }

    if failure_class == FixtureCFailureClass::ChildReportedInvalid
        && !result.portable_report.is_empty()
    {
        return result.portable_report.as_bytes().to_vec();
    }

    format!(
        "# PowerScope fixture-C static cross-check\n# status=INVALID\n# failure_code={}\n",
        failure_class.as_str()
    )
    .into_bytes()
}

pub fn render_fixture_c_report(result: &FixtureCResult) -> Vec<u8> {
    render_fixture_c_report_with_failure_class(result, FixtureCFailureClass::ChildEvidenceInvalid)
}

pub fn render_decision_report(
    measured_commit: &str,
    run_label: &str,
    a: FixtureState,
    b: FixtureState,
    c: FixtureState,
    fixture_reports: [&[u8]; 3],
    docker: &DockerEvidenceSummary,
    decision: GateDecision,
) -> Vec<u8> {
    render_decision_report_inner(
        measured_commit,
        run_label,
        a,
        b,
        c,
        fixture_reports,
        docker,
        decision,
        Some(FixtureCFailureClass::None),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_decision_report_with_failure_class(
    measured_commit: &str,
    run_label: &str,
    a: FixtureState,
    b: FixtureState,
    c: FixtureState,
    fixture_reports: [&[u8]; 3],
    docker: &DockerEvidenceSummary,
    decision: GateDecision,
    failure_class: FixtureCFailureClass,
) -> Vec<u8> {
    render_decision_report_inner(
        measured_commit,
        run_label,
        a,
        b,
        c,
        fixture_reports,
        docker,
        decision,
        Some(failure_class),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_decision_report_inner(
    measured_commit: &str,
    run_label: &str,
    a: FixtureState,
    b: FixtureState,
    c: FixtureState,
    fixture_reports: [&[u8]; 3],
    docker: &DockerEvidenceSummary,
    decision: GateDecision,
    failure_class: Option<FixtureCFailureClass>,
) -> Vec<u8> {
    let report_hash = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let mut report = String::from("# PowerScope week-one gate decision\n");
    report.push_str(&format!("# measured_commit_sha={measured_commit}\n"));
    report.push_str(&format!("# run_label={run_label}\n"));
    report.push_str(&format!(
        "# report_sha256_a={}\n",
        report_hash(fixture_reports[0])
    ));
    report.push_str(&format!(
        "# report_sha256_b={}\n",
        report_hash(fixture_reports[1])
    ));
    report.push_str(&format!(
        "# report_sha256_c={}\n",
        report_hash(fixture_reports[2])
    ));
    for (name, state) in [("a", a), ("b", b), ("c", c)] {
        report.push_str(&format!(
            "# fixture_{name}_completeness={}\n",
            completeness_name(state.completeness)
        ));
        report.push_str(&format!(
            "# fixture_{name}_verdict={}\n",
            fixture_verdict_name(state.verdict)
        ));
    }
    report.push_str(&format!(
        "# docker_receipts_valid={}\n",
        docker.receipts_valid
    ));
    report.push_str(&format!(
        "# docker_attempt_count={}\n",
        docker.attempt_count
    ));
    report.push_str(&format!(
        "# docker_completion_count={}\n",
        docker.completion_count
    ));
    report.push_str(&format!(
        "# docker_cidfile_count={}\n",
        docker.cidfile_count
    ));
    report.push_str(&format!(
        "# docker_owned_container_count={}\n",
        docker.owned_container_count
    ));
    report.push_str(&format!(
        "# docker_cleanup_required={}\n",
        docker.cleanup_required
    ));
    report.push_str(&format!(
        "# docker_all_recorded_ids_absent={}\n",
        docker.all_recorded_ids_absent
    ));
    report.push_str(&format!(
        "# docker_label_set_empty={}\n",
        docker.label_set_empty
    ));
    report
        .push_str("# all_pass_rule=GO only if every gated A/B row and the fixture-C scalar pass\n");
    report.push_str(&format!("# result={}\n", decision_name(decision)));
    report.push_str("# caveat=The current stimulus is not validated as resembling a real chip.\n");
    report.push_str("# caveat=Accuracy is established only on the three frozen networks.\n");
    report.push_str("# caveat=No speed or scale claim is established.\n");
    report.push_str("# caveat=This is not signoff quality.\n");
    report.push_str(
        "# caveat=Fixture C is static and establishes no real-design transient behavior.\n",
    );
    report.push_str("# caveat=PowerScope and PDNSim share extraction, so physical extraction is not independently validated.\n");
    report.push_str(
        "# caveat=Fixture-C gates one worst-drop scalar; per-instance values are diagnostic.\n",
    );
    if let Some(failure_class) = failure_class {
        report.push_str(&format!(
            "# fixture_c_failure_class={}\n",
            failure_class.as_str()
        ));
    }
    report.into_bytes()
}

pub fn decide(a: FixtureState, b: FixtureState, c: FixtureState) -> GateDecision {
    let fixtures = [a, b, c];
    if fixtures.iter().any(|fixture| {
        fixture.completeness == Completeness::Invalid || fixture.verdict == FixtureVerdict::Invalid
    }) {
        GateDecision::Invalid
    } else if fixtures
        .iter()
        .any(|fixture| fixture.verdict == FixtureVerdict::Fail)
    {
        GateDecision::Kill
    } else {
        GateDecision::Go
    }
}

fn invalid_fixture_c_result(
    scalar_phases_complete: bool,
    diagnostic: impl Into<String>,
) -> FixtureCResult {
    FixtureCResult {
        completeness: Completeness::Invalid,
        verdict: FixtureVerdict::Invalid,
        scalar_phases_complete,
        portable_report: String::new(),
        diagnostics: vec![diagnostic.into()],
    }
}

fn parse_fixture_c_phase_statuses(
    text: &str,
) -> Result<BTreeMap<String, (FixtureCPhaseStatus, usize)>, GateRunError> {
    let mut phases = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let Some(phase) = line.strip_prefix("# phase_") else {
            continue;
        };
        let (name, status) = phase.split_once('=').ok_or_else(|| {
            GateRunError::Evidence(format!(
                "fixture-C line {} has malformed phase status",
                index + 1
            ))
        })?;
        if !FIXTURE_C_PHASE_KEYS.contains(&name) {
            return Err(GateRunError::Evidence(format!(
                "fixture-C line {} has an unknown phase `{name}`",
                index + 1
            )));
        }
        let status = FixtureCPhaseStatus::parse(status).ok_or_else(|| {
            GateRunError::Evidence(format!(
                "fixture-C line {} has an invalid `{name}` phase status",
                index + 1
            ))
        })?;
        if phases.insert(name.to_owned(), (status, index)).is_some() {
            return Err(GateRunError::Evidence(format!(
                "fixture-C line {} repeats phase `{name}`",
                index + 1
            )));
        }
    }
    if phases.len() != FIXTURE_C_PHASE_KEYS.len()
        || FIXTURE_C_PHASE_KEYS
            .iter()
            .any(|name| !phases.contains_key(*name))
    {
        return Err(GateRunError::Evidence(
            "fixture-C evidence does not contain exactly the eleven required phase statuses".into(),
        ));
    }
    Ok(phases)
}

fn fixture_c_scalar_phases_complete(
    phases: &BTreeMap<String, (FixtureCPhaseStatus, usize)>,
) -> bool {
    ["comparison", "gate"].into_iter().all(|phase| {
        matches!(
            phases.get(phase).map(|(status, _)| *status),
            Some(FixtureCPhaseStatus::Pass | FixtureCPhaseStatus::Fail)
        )
    })
}

fn parse_fixture_c_outer_status(text: &str) -> Result<ParsedFixtureCOuterStatus, GateRunError> {
    let statuses = text
        .lines()
        .enumerate()
        .filter_map(|(index, line)| line.strip_prefix("# status=").map(|status| (index, status)))
        .collect::<Vec<_>>();
    if statuses.len() != 1 {
        return Err(GateRunError::Evidence(
            "fixture-C evidence must contain exactly one outer status".into(),
        ));
    }
    let (line, status) = statuses[0];
    let status = FixtureCOuterStatus::parse(status).ok_or_else(|| {
        GateRunError::Evidence(format!(
            "fixture-C line {} has an invalid outer status",
            line + 1
        ))
    })?;
    Ok(ParsedFixtureCOuterStatus { status, line })
}

fn validate_fixture_c_commits(
    text: &str,
    expected_commit: &str,
) -> Result<FixtureCReportLayers, GateRunError> {
    if expected_commit.is_empty() {
        return Err(GateRunError::Evidence(
            "fixture-C expected measured commit is empty".into(),
        ));
    }
    let commits = text
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            line.strip_prefix("# measured_commit_sha=")
                .map(|commit| (index, commit))
        })
        .collect::<Vec<_>>();
    if !matches!(commits.len(), 1 | 2)
        || commits.iter().any(|(_, commit)| *commit != expected_commit)
    {
        return Err(GateRunError::Evidence(
            "fixture-C evidence must contain one outer measured commit and at most one matching embedded measured commit".into(),
        ));
    }
    Ok(FixtureCReportLayers {
        outer_commit_line: commits[0].0,
        scalar_report_commit_line: commits.get(1).map(|(line, _)| *line),
    })
}

fn validate_fixture_c_frozen_reference_hashes(
    text: &str,
    phases: &BTreeMap<String, (FixtureCPhaseStatus, usize)>,
    layers: FixtureCReportLayers,
) -> Result<BTreeMap<String, usize>, GateRunError> {
    let mut values = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let Some(field) = line.strip_prefix("# ") else {
            continue;
        };
        let Some((key, value)) = field.split_once('=') else {
            continue;
        };
        if key.contains("gate_reference") || key == "frozen_reference_sha256" {
            if !FIXTURE_C_FROZEN_REFERENCE_FIELDS.contains(&key) {
                return Err(GateRunError::Evidence(format!(
                    "fixture-C line {} has an unexpected frozen-reference field `{key}`",
                    index + 1
                )));
            }
            if values
                .insert(key.to_owned(), (value.to_owned(), index))
                .is_some()
            {
                return Err(GateRunError::Evidence(format!(
                    "fixture-C line {} repeats frozen-reference field `{key}`",
                    index + 1
                )));
            }
        }
    }
    let expected_fields = if layers.scalar_report_commit_line.is_some() {
        FIXTURE_C_FROZEN_REFERENCE_FIELDS.as_slice()
    } else if matches!(
        phases.get("manifest").map(|(status, _)| *status),
        Some(FixtureCPhaseStatus::Pass)
    ) {
        &FIXTURE_C_FROZEN_REFERENCE_FIELDS[..2]
    } else {
        &FIXTURE_C_FROZEN_REFERENCE_FIELDS[..1]
    };
    if values.len() != expected_fields.len()
        || expected_fields.iter().any(|field| {
            values.get(*field).map(|(value, _)| value.as_str())
                != Some(FIXTURE_C_FROZEN_REFERENCE_SHA256)
        })
    {
        return Err(GateRunError::Evidence(
            "fixture-C frozen-reference hashes do not exactly match the frozen identity".into(),
        ));
    }
    Ok(values
        .into_iter()
        .map(|(field, (_, line))| (field, line))
        .collect())
}

fn parse_binding_field<'a>(
    token: &'a str,
    name: &str,
    line: usize,
) -> Result<&'a str, GateRunError> {
    token.strip_prefix(name).ok_or_else(|| {
        GateRunError::Evidence(format!(
            "fixture-C line {line} has malformed `{}` binding field",
            name.trim_end_matches('=')
        ))
    })
}

fn parse_fixture_c_binding(text: &str) -> Result<ParsedFixtureCBinding, GateRunError> {
    let mut summaries = Vec::new();
    let mut detailed = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.starts_with("# binding_gate") && !line.starts_with("# binding_gate=") {
            return Err(GateRunError::Evidence(format!(
                "fixture-C line {} has malformed binding-gate syntax",
                index + 1
            )));
        }
        let Some(rest) = line.strip_prefix("# binding_gate=") else {
            continue;
        };
        if !rest.contains(' ') {
            let verdict = FixtureCBindingVerdict::parse_summary(rest).ok_or_else(|| {
                GateRunError::Evidence(format!(
                    "fixture-C line {} has an invalid binding-gate summary",
                    index + 1
                ))
            })?;
            summaries.push((verdict, index));
            continue;
        }

        let fields = rest.split(' ').collect::<Vec<_>>();
        if fields.len() != 6 || fields.iter().any(|field| field.is_empty()) {
            return Err(GateRunError::Evidence(format!(
                "fixture-C line {} has malformed detailed binding-gate fields",
                index + 1
            )));
        }
        let verdict = FixtureCBindingVerdict::parse_detail(fields[0]).ok_or_else(|| {
            GateRunError::Evidence(format!(
                "fixture-C line {} has an invalid detailed binding-gate verdict",
                index + 1
            ))
        })?;
        detailed.push(FixtureCDetailedBinding {
            verdict,
            reference_token: parse_binding_field(fields[1], "reference_drop_V=", index + 1)?
                .to_owned(),
            droop_token: parse_binding_field(fields[2], "powerscope_drop_V=", index + 1)?
                .to_owned(),
            absolute_error_token: parse_binding_field(fields[3], "absolute_error_V=", index + 1)?
                .to_owned(),
            percentage_token: parse_binding_field(fields[4], "percentage_error=", index + 1)?
                .to_owned(),
            tolerance_token: parse_binding_field(fields[5], "tolerance_V=", index + 1)?.to_owned(),
            line: index,
        });
    }
    if summaries.len() != 1 {
        return Err(GateRunError::Evidence(
            "fixture-C evidence must contain exactly one binding-gate summary".into(),
        ));
    }
    let (summary, summary_line) = summaries[0];
    match summary {
        FixtureCBindingVerdict::Unavailable if detailed.is_empty() => {}
        FixtureCBindingVerdict::Unavailable => {
            return Err(GateRunError::Evidence(
                "fixture-C unavailable binding-gate summary must not carry a detailed row".into(),
            ));
        }
        FixtureCBindingVerdict::Pass | FixtureCBindingVerdict::Fail if detailed.len() == 1 => {}
        FixtureCBindingVerdict::Pass | FixtureCBindingVerdict::Fail => {
            return Err(GateRunError::Evidence(
                "fixture-C completed binding gate must contain exactly one detailed row".into(),
            ));
        }
    }
    Ok(ParsedFixtureCBinding {
        summary,
        summary_line,
        detailed: detailed.into_iter().next(),
    })
}

fn validate_fixture_c_report_order(
    phases: &BTreeMap<String, (FixtureCPhaseStatus, usize)>,
    layers: FixtureCReportLayers,
    outer_status: ParsedFixtureCOuterStatus,
    frozen_reference_lines: &BTreeMap<String, usize>,
    binding: &ParsedFixtureCBinding,
) -> Result<(), GateRunError> {
    if outer_status.line >= layers.outer_commit_line {
        return Err(GateRunError::Evidence(
            "fixture-C outer status must remain before the outer measured commit".into(),
        ));
    }

    let mut previous_phase_line = layers.outer_commit_line;
    let scalar_boundary = layers.scalar_report_commit_line.unwrap_or(usize::MAX);
    for phase in FIXTURE_C_PHASE_KEYS {
        let phase_line = phases
            .get(phase)
            .expect("strict fixture-C phase parser retains every required phase")
            .1;
        if phase_line <= previous_phase_line || phase_line >= scalar_boundary {
            return Err(GateRunError::Evidence(
                "fixture-C phase statuses must remain in frozen outer-report order".into(),
            ));
        }
        previous_phase_line = phase_line;
    }

    let comparison_phase_line = phases
        .get("comparison")
        .expect("strict fixture-C phase parser retains comparison")
        .1;
    let gate_phase_line = phases
        .get("gate")
        .expect("strict fixture-C phase parser retains gate")
        .1;
    let first_phase_line = phases
        .get(FIXTURE_C_PHASE_KEYS[0])
        .expect("strict fixture-C phase parser retains its first phase")
        .1;
    for field in [
        "input_hashes_gate_reference",
        "manifest_input_sha256_gate_reference",
    ] {
        if let Some(line) = frozen_reference_lines.get(field) {
            if *line <= layers.outer_commit_line || *line >= first_phase_line {
                return Err(GateRunError::Evidence(format!(
                    "fixture-C outer frozen-reference field `{field}` is outside the outer context layer"
                )));
            }
        }
    }
    for field in ["frozen_reference_sha256", "input_hashes.gate_reference"] {
        if let Some(line) = frozen_reference_lines.get(field) {
            let scalar_commit = layers.scalar_report_commit_line.ok_or_else(|| {
                GateRunError::Evidence(
                    "fixture-C embedded frozen-reference field has no scalar-report boundary"
                        .into(),
                )
            })?;
            if *line <= scalar_commit {
                return Err(GateRunError::Evidence(format!(
                    "fixture-C embedded frozen-reference field `{field}` is outside the scalar report"
                )));
            }
        }
    }
    if binding.summary_line <= gate_phase_line || binding.summary_line >= scalar_boundary {
        return Err(GateRunError::Evidence(
            "fixture-C binding-gate summary must follow the outer gate phase".into(),
        ));
    }
    if let Some(detailed) = &binding.detailed {
        let scalar_commit = layers.scalar_report_commit_line.ok_or_else(|| {
            GateRunError::Evidence(
                "fixture-C detailed binding row has no embedded scalar-report boundary".into(),
            )
        })?;
        if detailed.line <= comparison_phase_line
            || detailed.line <= binding.summary_line
            || detailed.line <= scalar_commit
        {
            return Err(GateRunError::Evidence(
                "fixture-C detailed binding row must follow the embedded scalar-report boundary"
                    .into(),
            ));
        }
    }
    Ok(())
}

fn all_fixture_c_phases_pass(phases: &BTreeMap<String, (FixtureCPhaseStatus, usize)>) -> bool {
    phases
        .values()
        .all(|(status, _)| *status == FixtureCPhaseStatus::Pass)
}

fn fixture_c_producer_failure_reason_category(reason: &str) -> &'static str {
    let reason = reason.to_ascii_lowercase();
    if reason.contains("candidate monitor failure") {
        "CANDIDATE_MONITOR_FAILURE"
    } else if reason.contains("resource failure")
        || reason.contains("timeout")
        || reason.contains("memory limit")
    {
        "RESOURCE_FAILURE"
    } else if reason.contains("no winner") || reason.contains("selection-eligible") {
        "NO_BACKEND_WINNER"
    } else if reason.contains("malformed") {
        "MALFORMED_OUTPUT"
    } else if reason.contains("could not") || reason.contains("failed to") {
        "EXTERNAL_OR_IO_FAILURE"
    } else {
        "UNCLASSIFIED_FAILURE"
    }
}

fn fixture_c_producer_approved_scratch_paths(text: &str) -> Result<[String; 3], GateRunError> {
    let commands = text
        .split('\n')
        .filter_map(|line| line.strip_prefix("# exact_command="))
        .collect::<Vec<_>>();
    if commands.len() != 1 {
        return Err(GateRunError::Evidence(
            "fixture-C producer early failure must contain exactly one exact command".into(),
        ));
    }
    let values_for = |name: &str| {
        commands[0]
            .split_ascii_whitespace()
            .filter_map(|token| token.strip_prefix(name))
            .collect::<Vec<_>>()
    };
    let raw_values = values_for("POWERSCOPE_FIXTURE_C_RAW_DIR=");
    let compact_values = values_for("POWERSCOPE_FIXTURE_C_EVIDENCE=");
    if raw_values.len() != 1
        || compact_values.len() != 1
        || raw_values[0].is_empty()
        || compact_values[0].is_empty()
    {
        return Err(GateRunError::Evidence(
            "fixture-C producer exact command changed its scratch path fields".into(),
        ));
    }
    let raw = raw_values[0].to_owned();
    let compact = compact_values[0].to_owned();
    let base = raw.strip_suffix("-raw").ok_or_else(|| {
        GateRunError::Evidence(
            "fixture-C producer exact command has an invalid raw scratch suffix".into(),
        )
    })?;
    let docker = format!("{base}-docker");
    validate_approved_scratch_paths([&raw, &compact, &docker])?;
    Ok([raw, compact, docker])
}

fn validate_fixture_c_producer_failure_reason(
    text: &str,
    reason: &str,
) -> Result<(), GateRunError> {
    if reason.is_empty() || reason.chars().any(char::is_control) {
        return Err(GateRunError::Evidence(
            "fixture-C producer failure_reason must be a nonempty portable single line".into(),
        ));
    }

    let observed_container_ids = BTreeSet::new();
    let approved_scratch_paths = fixture_c_producer_approved_scratch_paths(text)?;
    let context = PortabilityContext {
        attempt_token: None,
        observed_container_ids: &observed_container_ids,
        approved_scratch_paths: [
            &approved_scratch_paths[0],
            &approved_scratch_paths[1],
            &approved_scratch_paths[2],
        ],
    };
    validate_portability_text(
        "fixture-C producer failure_reason",
        reason.as_bytes(),
        &context,
    )
}

fn validate_fixture_c_producer_early_failure(
    text: &str,
    phases: &BTreeMap<String, (FixtureCPhaseStatus, usize)>,
    layers: FixtureCReportLayers,
    outer_status: ParsedFixtureCOuterStatus,
    frozen_reference_lines: &BTreeMap<String, usize>,
    binding: &ParsedFixtureCBinding,
) -> Result<(), GateRunError> {
    if layers.scalar_report_commit_line.is_some() {
        return Err(GateRunError::Evidence(
            "fixture-C producer early failure unexpectedly contains an embedded scalar report"
                .into(),
        ));
    }
    if binding.summary != FixtureCBindingVerdict::Unavailable || binding.detailed.is_some() {
        return Err(GateRunError::Evidence(
            "fixture-C producer early failure must leave the binding gate unavailable".into(),
        ));
    }

    let mut failed_phase = None;
    for phase in FIXTURE_C_PHASE_KEYS {
        let status = phases
            .get(phase)
            .expect("strict fixture-C phase parser retains every required phase")
            .0;
        match (failed_phase.is_some(), status) {
            (false, FixtureCPhaseStatus::Pass) => {}
            (false, FixtureCPhaseStatus::Fail) => failed_phase = Some(phase),
            (true, FixtureCPhaseStatus::NotRun) => {}
            _ => {
                return Err(GateRunError::Evidence(
                    "fixture-C producer early failure must have prior PASS phases, exactly one FAIL phase, and later NOT_RUN phases"
                        .into(),
                ));
            }
        }
    }
    let failed_phase = failed_phase.ok_or_else(|| {
        GateRunError::Evidence(
            "fixture-C producer early failure does not contain its one FAIL phase".into(),
        )
    })?;
    let failure_phases = text
        .lines()
        .enumerate()
        .filter_map(|(line, text)| {
            text.strip_prefix("# failure_phase=")
                .map(|phase| (line, phase))
        })
        .collect::<Vec<_>>();
    if failure_phases.len() != 1 || failure_phases[0].1 != failed_phase {
        return Err(GateRunError::Evidence(
            "fixture-C producer failure_phase does not exactly match its FAIL transition".into(),
        ));
    }
    if failure_phases[0].0 <= outer_status.line || failure_phases[0].0 >= layers.outer_commit_line {
        return Err(GateRunError::Evidence(
            "fixture-C producer failure_phase is outside the outer failure header".into(),
        ));
    }

    let mut failure_codes = Vec::new();
    let mut failure_reasons = Vec::new();
    let mut outer_context_lines = Vec::new();
    for (line, text) in text.split('\n').enumerate() {
        if text.starts_with("# failure_code") {
            let code = text.strip_prefix("# failure_code=").ok_or_else(|| {
                GateRunError::Evidence(
                    "fixture-C producer failure_code has malformed syntax".into(),
                )
            })?;
            failure_codes.push((line, code));
        }
        if text.starts_with("# failure_reason") {
            let reason = text.strip_prefix("# failure_reason=").ok_or_else(|| {
                GateRunError::Evidence(
                    "fixture-C producer failure_reason has malformed syntax".into(),
                )
            })?;
            failure_reasons.push((line, reason));
        }
        if text.starts_with("# run_suffix") {
            text.strip_prefix("# run_suffix=").ok_or_else(|| {
                GateRunError::Evidence("fixture-C producer run_suffix has malformed syntax".into())
            })?;
            outer_context_lines.push(line);
        }
    }
    if failure_codes.len() != 1 || failure_reasons.len() != 1 {
        return Err(GateRunError::Evidence(
            "fixture-C producer early failure must contain exactly one failure_code and failure_reason"
                .into(),
        ));
    }
    if outer_context_lines.len() != 1 {
        return Err(GateRunError::Evidence(
            "fixture-C producer early failure must contain exactly one outer run context".into(),
        ));
    }
    let (failure_code_line, failure_code) = failure_codes[0];
    let (failure_reason_line, failure_reason) = failure_reasons[0];
    if failure_phases[0].0 != outer_status.line + 1
        || failure_code_line != failure_phases[0].0 + 1
        || failure_reason_line != failure_code_line + 1
        || outer_context_lines[0] != failure_reason_line + 1
        || outer_context_lines[0] >= layers.outer_commit_line
    {
        return Err(GateRunError::Evidence(
            "fixture-C producer failure_phase, failure_code, and failure_reason changed their outer-header order"
                .into(),
        ));
    }
    validate_fixture_c_producer_failure_reason(text, failure_reason)?;
    let expected_failure_code = format!(
        "{}_{}",
        failed_phase.to_ascii_uppercase(),
        fixture_c_producer_failure_reason_category(failure_reason)
    );
    if failure_code != expected_failure_code {
        return Err(GateRunError::Evidence(
            "fixture-C producer failure_code disagrees with its phase and reason category".into(),
        ));
    }
    validate_fixture_c_report_order(
        phases,
        layers,
        outer_status,
        frozen_reference_lines,
        binding,
    )
}

fn fixture_c_scalar_failure_phases_are_complete(
    phases: &BTreeMap<String, (FixtureCPhaseStatus, usize)>,
) -> bool {
    FIXTURE_C_PHASE_KEYS.iter().all(|phase| {
        let Some((status, _)) = phases.get(*phase) else {
            return false;
        };
        if *phase == "gate" {
            *status == FixtureCPhaseStatus::Fail
        } else {
            *status == FixtureCPhaseStatus::Pass
        }
    })
}

fn verify_fixture_c_detailed_binding(
    detailed: &FixtureCDetailedBinding,
    comparison_phase_line: usize,
) -> Result<FixtureVerdict, GateRunError> {
    if detailed.line <= comparison_phase_line {
        return Err(GateRunError::Evidence(
            "fixture-C detailed binding row appears before the comparison phase".into(),
        ));
    }
    if detailed.reference_token != FIXTURE_C_REFERENCE_TOKEN {
        return Err(GateRunError::Evidence(
            "fixture-C detailed binding row changed the frozen reference token".into(),
        ));
    }
    if detailed.tolerance_token != FIXTURE_C_TOLERANCE_TOKEN {
        return Err(GateRunError::Evidence(
            "fixture-C detailed binding row changed the frozen tolerance token".into(),
        ));
    }
    let reference = parse_decimal_token(FIXTURE_C_REFERENCE_TOKEN)?;
    let tolerance = parse_decimal_token(FIXTURE_C_TOLERANCE_TOKEN)?;
    let common = common_fixture_c_error_interval(
        reference,
        displayed_interval(&detailed.droop_token)?,
        displayed_interval(&detailed.absolute_error_token)?,
        displayed_interval(&detailed.percentage_token)?,
    )?;
    let verdict = fixture_c_interval_verdict(common, tolerance);
    if verdict == FixtureVerdict::Invalid {
        return Err(GateRunError::Evidence(
            "fixture-C displayed rounding interval straddles the frozen tolerance".into(),
        ));
    }
    if detailed.verdict.as_fixture_verdict() != Some(verdict) {
        return Err(GateRunError::Evidence(
            "fixture-C detailed binding verdict disagrees with its decimal interval".into(),
        ));
    }
    Ok(verdict)
}

pub fn parse_fixture_c_evidence(
    text: &str,
    expected_commit: &str,
    child_succeeded: bool,
) -> FixtureCResult {
    let phases = match parse_fixture_c_phase_statuses(text) {
        Ok(phases) => phases,
        Err(error) => return invalid_fixture_c_result(false, error.to_string()),
    };
    let scalar_phases_complete = fixture_c_scalar_phases_complete(&phases);
    let outer_status = match parse_fixture_c_outer_status(text) {
        Ok(status) => status,
        Err(error) => return invalid_fixture_c_result(scalar_phases_complete, error.to_string()),
    };
    let early_failure = (|| -> Result<bool, GateRunError> {
        if outer_status.status != FixtureCOuterStatus::Fail || child_succeeded {
            return Ok(false);
        }
        let layers = validate_fixture_c_commits(text, expected_commit)?;
        if layers.scalar_report_commit_line.is_some() {
            return Ok(false);
        }
        let frozen_reference_lines =
            validate_fixture_c_frozen_reference_hashes(text, &phases, layers)?;
        let binding = parse_fixture_c_binding(text)?;
        validate_fixture_c_producer_early_failure(
            text,
            &phases,
            layers,
            outer_status,
            &frozen_reference_lines,
            &binding,
        )?;
        Ok(true)
    })();
    match early_failure {
        Ok(true) => {
            return FixtureCResult {
                completeness: Completeness::Invalid,
                verdict: FixtureVerdict::Invalid,
                scalar_phases_complete: false,
                portable_report: text.to_owned(),
                diagnostics: Vec::new(),
            };
        }
        Ok(false) => {}
        Err(error) => return invalid_fixture_c_result(scalar_phases_complete, error.to_string()),
    }
    let parsed = (|| -> Result<FixtureVerdict, GateRunError> {
        if !matches!(
            (outer_status.status, child_succeeded),
            (FixtureCOuterStatus::Pass, true) | (FixtureCOuterStatus::Fail, false)
        ) {
            return Err(GateRunError::Evidence(
                "fixture-C outer status disagrees with child status".into(),
            ));
        }
        let layers = validate_fixture_c_commits(text, expected_commit)?;
        if layers.scalar_report_commit_line.is_none() {
            return Err(GateRunError::Evidence(
                "fixture-C complete scalar evidence is missing its embedded measured commit".into(),
            ));
        }
        let frozen_reference_lines =
            validate_fixture_c_frozen_reference_hashes(text, &phases, layers)?;
        let binding = parse_fixture_c_binding(text)?;
        validate_fixture_c_report_order(
            &phases,
            layers,
            outer_status,
            &frozen_reference_lines,
            &binding,
        )?;
        let comparison_phase_line = phases
            .get("comparison")
            .expect("strict fixture-C phase parser retains comparison")
            .1;
        match binding.summary {
            FixtureCBindingVerdict::Unavailable => Err(GateRunError::Evidence(
                "fixture-C binding gate is unavailable, so the scalar comparison is incomplete"
                    .into(),
            )),
            FixtureCBindingVerdict::Pass => {
                let detailed = binding
                    .detailed
                    .expect("completed binding gate has detailed row");
                if detailed.verdict != FixtureCBindingVerdict::Pass {
                    return Err(GateRunError::Evidence(
                        "fixture-C binding-gate summary and detailed verdict disagree".into(),
                    ));
                }
                if outer_status.status != FixtureCOuterStatus::Pass
                    || !all_fixture_c_phases_pass(&phases)
                {
                    return Err(GateRunError::Evidence(
                        "fixture-C PASS requires child success and every phase to pass".into(),
                    ));
                }
                let verdict = verify_fixture_c_detailed_binding(&detailed, comparison_phase_line)?;
                if verdict != FixtureVerdict::Pass {
                    return Err(GateRunError::Evidence(
                        "fixture-C PASS summary does not have a wholly passing decimal interval"
                            .into(),
                    ));
                }
                Ok(FixtureVerdict::Pass)
            }
            FixtureCBindingVerdict::Fail => {
                let detailed = binding
                    .detailed
                    .expect("completed binding gate has detailed row");
                if detailed.verdict != FixtureCBindingVerdict::Fail {
                    return Err(GateRunError::Evidence(
                        "fixture-C binding-gate summary and detailed verdict disagree".into(),
                    ));
                }
                if outer_status.status != FixtureCOuterStatus::Fail
                    || !fixture_c_scalar_failure_phases_are_complete(&phases)
                {
                    return Err(GateRunError::Evidence(
                        "fixture-C scalar FAIL requires all pre-gate phases to pass and gate to fail"
                            .into(),
                    ));
                }
                let verdict = verify_fixture_c_detailed_binding(&detailed, comparison_phase_line)?;
                if verdict != FixtureVerdict::Fail {
                    return Err(GateRunError::Evidence(
                        "fixture-C FAIL summary does not have a wholly failing decimal interval"
                            .into(),
                    ));
                }
                Ok(FixtureVerdict::Fail)
            }
        }
    })();
    match parsed {
        Ok(verdict) => FixtureCResult {
            completeness: Completeness::Complete,
            verdict,
            scalar_phases_complete,
            portable_report: text.to_owned(),
            diagnostics: Vec::new(),
        },
        Err(error) => invalid_fixture_c_result(scalar_phases_complete, error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        ffi::OsString,
        fs,
        io::{self, Write},
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    const FIXTURE_C_REFERENCE: Decimal = Decimal {
        mantissa: 1_200_000_000,
        exponent: -12,
    };
    const FIXTURE_C_TOLERANCE: Decimal = Decimal {
        mantissa: 24,
        exponent: -6,
    };

    const CIDFILE_TEST_ID: &str =
        "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

    static CIDFILE_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    struct CidfileTestDirectory {
        path: PathBuf,
    }

    impl CidfileTestDirectory {
        fn new(name: &str) -> Self {
            let sequence = CIDFILE_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("the test clock is after the Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "powerscope-week-one-gate-cidfile-{name}-{nanos}-{sequence}"
            ));
            fs::create_dir(&path).expect("isolated cidfile test directory is created");
            Self { path }
        }
    }

    impl Drop for CidfileTestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn cidfile_bytes_with_final_lf(bytes: &[u8]) -> Vec<u8> {
        let mut output = bytes.to_vec();
        output.push(b'\n');
        output
    }

    #[test]
    fn parse_day5_cidfile_accepts_exact_64_lower_hex_at_eof() {
        let directory = CidfileTestDirectory::new("accepts-eof");
        let path = directory.path.join("container-id");
        let bytes = CIDFILE_TEST_ID.as_bytes();
        assert_eq!(bytes.len(), 64);
        fs::write(&path, bytes).expect("the exact EOF-form cidfile is written");

        let id = parse_day5_cidfile(&path)
            .expect("an exact 64-byte lowercase-hex cidfile at EOF is accepted");
        assert_eq!(id.as_str(), CIDFILE_TEST_ID);
    }

    #[test]
    fn parse_day5_cidfile_accepts_exact_64_lower_hex_with_one_lf() {
        let directory = CidfileTestDirectory::new("accepts-lf");
        let path = directory.path.join("container-id");
        let bytes = cidfile_bytes_with_final_lf(CIDFILE_TEST_ID.as_bytes());
        assert_eq!(bytes.len(), 65);
        fs::write(&path, bytes).expect("the one-final-LF cidfile is written");

        let id = parse_day5_cidfile(&path)
            .expect("an exact 64-byte lowercase-hex cidfile with one final LF is accepted");
        assert_eq!(id.as_str(), CIDFILE_TEST_ID);
    }

    #[test]
    fn parse_day5_cidfile_rejects_every_non_contract_form() {
        let directory = CidfileTestDirectory::new("rejects");
        let valid = CIDFILE_TEST_ID.as_bytes();
        let replace = |index: usize, byte: u8| {
            let mut bytes = valid.to_vec();
            bytes[index] = byte;
            bytes
        };
        let mut invalid_forms: Vec<(String, usize, Vec<u8>)> = vec![
            ("empty".to_owned(), 0, Vec::new()),
            ("twelve-byte".to_owned(), 12, b"abcdef012345".to_vec()),
            ("sixty-five-all-hex".to_owned(), 65, vec![b'a'; 65]),
            ("128-all-hex".to_owned(), 128, vec![b'a'; 128]),
            ("uppercase-eof".to_owned(), 64, replace(0, b'A')),
            (
                "uppercase-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(0, b'A')),
            ),
            ("mixed-case-eof".to_owned(), 64, replace(1, b'F')),
            (
                "mixed-case-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(1, b'F')),
            ),
            ("non-hex-eof".to_owned(), 64, replace(10, b'g')),
            (
                "non-hex-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(10, b'g')),
            ),
            ("non-ascii-eof".to_owned(), 64, replace(10, 0x80)),
            (
                "non-ascii-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(10, 0x80)),
            ),
            ("leading-LF-eof".to_owned(), 64, replace(0, b'\n')),
            (
                "leading-LF-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(0, b'\n')),
            ),
            ("embedded-LF-eof".to_owned(), 64, replace(32, b'\n')),
            (
                "embedded-LF-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(32, b'\n')),
            ),
            ("leading-space-eof".to_owned(), 64, replace(0, b' ')),
            (
                "leading-space-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(0, b' ')),
            ),
            ("trailing-space-eof".to_owned(), 64, replace(63, b' ')),
            (
                "trailing-space-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(63, b' ')),
            ),
            ("leading-tab-eof".to_owned(), 64, replace(0, b'\t')),
            (
                "leading-tab-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(0, b'\t')),
            ),
            ("trailing-tab-eof".to_owned(), 64, replace(63, b'\t')),
            (
                "trailing-tab-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(63, b'\t')),
            ),
            ("embedded-CR-eof".to_owned(), 64, replace(32, b'\r')),
            (
                "embedded-CR-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(32, b'\r')),
            ),
            ("final-CR-eof".to_owned(), 64, replace(63, b'\r')),
            (
                "final-CR-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(63, b'\r')),
            ),
            ("embedded-NUL-eof".to_owned(), 64, replace(32, 0)),
            (
                "embedded-NUL-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(32, 0)),
            ),
            ("embedded-padding-eof".to_owned(), 64, replace(32, b'x')),
            (
                "embedded-padding-one-final-lf".to_owned(),
                65,
                cidfile_bytes_with_final_lf(&replace(32, b'x')),
            ),
            ("trailing-space-after-64".to_owned(), 65, {
                let mut bytes = valid.to_vec();
                bytes.push(b' ');
                bytes
            }),
            ("trailing-tab-after-64".to_owned(), 65, {
                let mut bytes = valid.to_vec();
                bytes.push(b'\t');
                bytes
            }),
            ("trailing-NUL-after-64".to_owned(), 65, {
                let mut bytes = valid.to_vec();
                bytes.push(0);
                bytes
            }),
            ("trailing-padding-after-64".to_owned(), 65, {
                let mut bytes = valid.to_vec();
                bytes.push(b'x');
                bytes
            }),
            ("CRLF".to_owned(), 66, {
                let mut bytes = valid.to_vec();
                bytes.extend_from_slice(b"\r\n");
                bytes
            }),
            ("two-LF".to_owned(), 66, {
                let mut bytes = valid.to_vec();
                bytes.extend_from_slice(b"\n\n");
                bytes
            }),
            ("sha256-prefix".to_owned(), 71, {
                let mut bytes = b"sha256:".to_vec();
                bytes.extend_from_slice(valid);
                bytes
            }),
            ("sha256-prefix-one-final-lf".to_owned(), 72, {
                let mut bytes = b"sha256:".to_vec();
                bytes.extend_from_slice(valid);
                bytes.push(b'\n');
                bytes
            }),
        ];
        for length in 1..=63 {
            invalid_forms.push((
                format!("bare-all-hex-length-{length}"),
                length,
                vec![b'a'; length],
            ));
        }

        for (name, expected_length, bytes) in invalid_forms {
            assert_eq!(
                bytes.len(),
                expected_length,
                "raw cidfile fixture `{name}` has its intended byte length"
            );
            let path = directory.path.join(format!("invalid-{name}"));
            fs::write(&path, bytes).expect("the malformed cidfile is written");
            assert!(
                parse_day5_cidfile(&path).is_err(),
                "malformed cidfile form `{name}` must be rejected"
            );
        }

        let missing = directory.path.join("missing");
        assert!(
            parse_day5_cidfile(&missing).is_err(),
            "a missing cidfile must be rejected"
        );

        let directory_path = directory.path.join("directory");
        fs::create_dir(&directory_path).expect("the directory-form cidfile is created");
        assert!(
            parse_day5_cidfile(&directory_path).is_err(),
            "a directory-form cidfile must be rejected"
        );

        #[cfg(unix)]
        {
            let target = directory.path.join("symlink-target");
            let symlink = directory.path.join("symlink");
            fs::write(&target, cidfile_bytes_with_final_lf(valid))
                .expect("the symlink target is written");
            std::os::unix::fs::symlink(&target, &symlink)
                .expect("the symlink-form cidfile is created");
            assert!(
                parse_day5_cidfile(&symlink).is_err(),
                "a symlink-form cidfile must be rejected"
            );

            let unreadable = directory.path.join("unreadable");
            fs::write(&unreadable, cidfile_bytes_with_final_lf(valid))
                .expect("the unreadable cidfile is written");
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(&unreadable)
                .expect("the unreadable cidfile metadata is readable")
                .permissions();
            permissions.set_mode(0);
            fs::set_permissions(&unreadable, permissions).expect("the cidfile is made unreadable");
            let result = parse_day5_cidfile(&unreadable);
            let mut restore = fs::metadata(&unreadable)
                .expect("the unreadable cidfile remains present")
                .permissions();
            restore.set_mode(0o600);
            fs::set_permissions(&unreadable, restore)
                .expect("the unreadable cidfile permissions are restored");
            assert!(result.is_err(), "an unreadable cidfile must be rejected");
        }
    }

    #[test]
    fn parse_day5_cidfile_preserves_bytes_and_makes_no_writes() {
        let directory = CidfileTestDirectory::new("preserves-bytes");
        for (name, expected_length, bytes) in [
            (
                "one-final-lf",
                65,
                cidfile_bytes_with_final_lf(CIDFILE_TEST_ID.as_bytes()),
            ),
            ("at-eof", 64, CIDFILE_TEST_ID.as_bytes().to_vec()),
        ] {
            assert_eq!(bytes.len(), expected_length);
            let path = directory.path.join(name);
            fs::write(&path, &bytes).expect("the accepted cidfile is written");
            let before = fs::read(&path).expect("the cidfile bytes are snapshotted before parse");
            let id = parse_day5_cidfile(&path)
                .expect("both accepted cidfile forms must parse successfully");
            let after = fs::read(&path).expect("the cidfile bytes are snapshotted after parse");
            assert_eq!(id.as_str(), CIDFILE_TEST_ID);
            assert_eq!(before, after, "parsing must not rewrite `{name}`");
        }
    }

    #[test]
    fn container_id_parse_accepts_12_and_64_bytes_while_cidfile_requires_64() {
        let short = &CIDFILE_TEST_ID[..12];
        assert!(ContainerId::parse(short).is_ok());
        assert!(ContainerId::parse(CIDFILE_TEST_ID).is_ok());

        let directory = CidfileTestDirectory::new("container-id-contract");
        let path = directory.path.join("short-cidfile");
        fs::write(&path, cidfile_bytes_with_final_lf(short.as_bytes()))
            .expect("the short cidfile is written");
        assert!(
            parse_day5_cidfile(&path).is_err(),
            "the cidfile reader requires the full 64-byte form"
        );
    }

    #[test]
    fn abnormal_docker_control_metadata_is_rejected_before_callers_can_parse_stdout() {
        for (description, timed_out, interrupted, required_sigkill, expected) in [
            ("timeout", true, false, false, "timed out"),
            ("interruption", false, true, false, "was interrupted"),
            ("SIGKILL escalation", false, false, true, "required SIGKILL"),
        ] {
            let error = reject_abnormal_docker_control_completion(ProcessOutput {
                success: true,
                stdout: Vec::new(),
                stderr: Vec::new(),
                timed_out,
                interrupted,
                required_sigkill,
            })
            .expect_err("abnormal metadata cannot be presented to a Docker stdout parser");
            assert!(
                matches!(error, GateRunError::Process(_)),
                "{description} is a process-boundary failure"
            );
            assert!(
                error.to_string().contains(expected),
                "{description} stays explicit in the diagnostic"
            );
        }

        let normal = reject_abnormal_docker_control_completion(ProcessOutput {
            success: true,
            stdout: Vec::new(),
            stderr: Vec::new(),
            timed_out: false,
            interrupted: false,
            required_sigkill: false,
        })
        .expect("normal Docker control metadata remains available to its caller");
        assert!(normal.success);
    }

    #[test]
    fn decimal_interval_accepts_consistent_fixture_c_display_values() {
        let common = common_fixture_c_error_interval(
            FIXTURE_C_REFERENCE,
            displayed_interval("1.195623234e-3").unwrap(),
            displayed_interval("4.376765867e-6").unwrap(),
            displayed_interval("3.647304889e-1").unwrap(),
        )
        .expect("the approved fixture-C display values share an exact error interval");

        assert_eq!(
            fixture_c_interval_verdict(common, FIXTURE_C_TOLERANCE),
            FixtureVerdict::Pass
        );
    }

    #[test]
    fn decimal_interval_rejects_an_inconsistent_absolute_error() {
        let result = common_fixture_c_error_interval(
            FIXTURE_C_REFERENCE,
            displayed_interval("1.195623234e-3").unwrap(),
            displayed_interval("1.000000000e-6").unwrap(),
            displayed_interval("3.647304889e-1").unwrap(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn decimal_interval_rejects_an_inconsistent_percentage() {
        let result = common_fixture_c_error_interval(
            FIXTURE_C_REFERENCE,
            displayed_interval("1.195623234e-3").unwrap(),
            displayed_interval("4.376765867e-6").unwrap(),
            displayed_interval("9.000000000e-1").unwrap(),
        );

        assert!(result.is_err());
    }

    #[test]
    fn decimal_interval_rejects_negative_error_or_percentage() {
        let negative_error = common_fixture_c_error_interval(
            FIXTURE_C_REFERENCE,
            displayed_interval("1.195623234e-3").unwrap(),
            displayed_interval("-4.376765867e-6").unwrap(),
            displayed_interval("3.647304889e-1").unwrap(),
        );
        let negative_percentage = common_fixture_c_error_interval(
            FIXTURE_C_REFERENCE,
            displayed_interval("1.195623234e-3").unwrap(),
            displayed_interval("4.376765867e-6").unwrap(),
            displayed_interval("-3.647304889e-1").unwrap(),
        );

        assert!(negative_error.is_err());
        assert!(negative_percentage.is_err());
    }

    #[test]
    fn decimal_interval_rejects_nonfinite_or_overflowing_syntax() {
        for token in ["NaN", "inf", "-inf", "1e", "1.2.3", "", "1e2147483648"] {
            assert!(
                displayed_interval(token).is_err(),
                "{token} is not a decimal"
            );
        }
    }

    #[test]
    fn decimal_interval_display_expansion_overflow_is_a_graceful_error() {
        let token = i128::MAX.to_string();

        assert!(matches!(
            std::panic::catch_unwind(|| displayed_interval(&token).map(|_| ())),
            Ok(Err(GateRunError::Evidence(_)))
        ));
    }

    #[test]
    fn decimal_interval_common_exponent_scaling_overflow_is_a_graceful_error() {
        let value = Decimal {
            mantissa: i128::MAX,
            exponent: 0,
        };

        assert!(matches!(
            std::panic::catch_unwind(|| scale_decimal_to(value, -1, "overflow").map(|_| ())),
            Ok(Err(GateRunError::Evidence(_)))
        ));
    }

    #[test]
    fn decimal_interval_absolute_difference_overflow_is_a_graceful_error() {
        let reference = Decimal {
            mantissa: i128::MAX,
            exponent: 0,
        };
        let droop = DecimalInterval {
            lower: Decimal {
                mantissa: i128::MIN,
                exponent: 0,
            },
            upper: Decimal {
                mantissa: i128::MIN,
                exponent: 0,
            },
        };

        assert!(matches!(
            std::panic::catch_unwind(|| absolute_error_interval(reference, droop).map(|_| ())),
            Ok(Err(GateRunError::Evidence(_)))
        ));
    }

    #[test]
    fn decimal_interval_percentage_multiplication_overflow_is_a_graceful_error() {
        let reference = Decimal {
            mantissa: i128::MAX,
            exponent: 0,
        };
        let percentage = DecimalInterval {
            lower: Decimal {
                mantissa: 0,
                exponent: 0,
            },
            upper: Decimal {
                mantissa: 2,
                exponent: 0,
            },
        };

        assert!(matches!(
            std::panic::catch_unwind(
                || percentage_error_interval(reference, percentage).map(|_| ())
            ),
            Ok(Err(GateRunError::Evidence(_)))
        ));
    }

    #[test]
    fn decimal_interval_passes_when_upper_bound_equals_tolerance() {
        let interval = DecimalInterval {
            lower: Decimal {
                mantissa: 0,
                exponent: -6,
            },
            upper: FIXTURE_C_TOLERANCE,
        };

        assert_eq!(
            fixture_c_interval_verdict(interval, FIXTURE_C_TOLERANCE),
            FixtureVerdict::Pass
        );
    }

    #[test]
    fn decimal_interval_passes_when_upper_bound_is_below_tolerance() {
        let interval = DecimalInterval {
            lower: Decimal {
                mantissa: 0,
                exponent: -6,
            },
            upper: Decimal {
                mantissa: 23,
                exponent: -6,
            },
        };

        assert_eq!(
            fixture_c_interval_verdict(interval, FIXTURE_C_TOLERANCE),
            FixtureVerdict::Pass
        );
    }

    #[test]
    fn decimal_interval_fails_when_lower_bound_is_above_tolerance() {
        let interval = DecimalInterval {
            lower: Decimal {
                mantissa: 25,
                exponent: -6,
            },
            upper: Decimal {
                mantissa: 26,
                exponent: -6,
            },
        };

        assert_eq!(
            fixture_c_interval_verdict(interval, FIXTURE_C_TOLERANCE),
            FixtureVerdict::Fail
        );
    }

    #[test]
    fn decimal_interval_is_invalid_when_rounding_straddles_tolerance() {
        let interval = DecimalInterval {
            lower: Decimal {
                mantissa: 23,
                exponent: -6,
            },
            upper: Decimal {
                mantissa: 25,
                exponent: -6,
            },
        };

        assert_eq!(
            fixture_c_interval_verdict(interval, FIXTURE_C_TOLERANCE),
            FixtureVerdict::Invalid
        );
    }

    static PUBLICATION_IO_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn publication_io_test_directory(name: &str) -> PathBuf {
        let sequence = PUBLICATION_IO_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the test clock is after the Unix epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "powerscope-week-one-gate-publication-io-{name}-{nanos}-{sequence}"
        ));
        fs::create_dir(&directory).expect("isolated library publication directory is created");
        directory
    }

    fn publication_io_targets(root: &Path) -> ReportTargets {
        ReportTargets {
            a: root.join("a.txt"),
            b: root.join("b.txt"),
            c: root.join("c.txt"),
            decision: root.join("decision.txt"),
        }
    }

    fn publication_io_reports() -> ReportSet {
        ReportSet {
            a: b"A\n".to_vec(),
            b: b"B\n".to_vec(),
            c: b"C\n".to_vec(),
            decision: b"decision\n".to_vec(),
        }
    }

    struct FailingReportWriter {
        fail_write: bool,
        fail_sync: bool,
    }

    impl PrivateReportWriter for FailingReportWriter {
        fn write_all(&mut self, file: &mut fs::File, bytes: &[u8]) -> io::Result<()> {
            if self.fail_write {
                return Err(io::Error::other("injected write failure"));
            }
            file.write_all(bytes)
        }

        fn sync_all(&mut self, file: &fs::File) -> io::Result<()> {
            if self.fail_sync {
                return Err(io::Error::other("injected sync failure"));
            }
            file.sync_all()
        }
    }

    struct FailingReportTempRemover {
        failure_on_call: usize,
        calls: usize,
    }

    impl PrivateReportTempRemover for FailingReportTempRemover {
        fn remove_file(&mut self, path: &Path) -> io::Result<()> {
            self.calls += 1;
            if self.calls == self.failure_on_call {
                return Err(io::Error::other("injected private-temp unlink failure"));
            }
            fs::remove_file(path)
        }
    }

    #[derive(Default)]
    struct CapturingPublicationWarnings {
        messages: Vec<String>,
    }

    impl PrivatePublicationWarningSink for CapturingPublicationWarnings {
        fn warn(&mut self, message: &str) -> io::Result<()> {
            self.messages.push(message.to_owned());
            Ok(())
        }
    }

    struct FailingPublicationWarnings;

    impl PrivatePublicationWarningSink for FailingPublicationWarnings {
        fn warn(&mut self, _message: &str) -> io::Result<()> {
            Err(io::Error::other("injected warning-delivery failure"))
        }
    }

    fn private_temp_names(root: &Path) -> Vec<String> {
        let mut names = fs::read_dir(root)
            .expect("publication test directory remains readable")
            .map(|entry| entry.expect("publication entry is readable").file_name())
            .filter_map(|name| name.to_str().map(str::to_owned))
            .filter(|name| name.starts_with(".powerscope-report-"))
            .collect::<Vec<_>>();
        names.sort();
        names
    }

    #[test]
    fn publication_io_write_failure_removes_all_private_temps() {
        let root = publication_io_test_directory("write");
        let targets = publication_io_targets(&root);
        let reports = publication_io_reports();
        let mut writer = FailingReportWriter {
            fail_write: true,
            fail_sync: false,
        };

        assert!(
            publish_report_set_with_writer(&targets, &reports, &mut |_| Ok(()), &mut writer)
                .is_err()
        );
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn publication_io_sync_failure_removes_all_private_temps() {
        let root = publication_io_test_directory("sync");
        let targets = publication_io_targets(&root);
        let reports = publication_io_reports();
        let mut writer = FailingReportWriter {
            fail_write: false,
            fail_sync: true,
        };

        assert!(
            publish_report_set_with_writer(&targets, &reports, &mut |_| Ok(()), &mut writer)
                .is_err()
        );
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn publication_io_unlink_failure_before_decision_keeps_partial_evidence_without_decision() {
        for (failure_on_call, completed_fixture_count) in [(1, 1), (2, 2), (3, 3)] {
            let root = publication_io_test_directory("unlink-before-decision");
            let targets = publication_io_targets(&root);
            let reports = publication_io_reports();
            let mut writer = FilesystemReportWriter;
            let mut remover = FailingReportTempRemover {
                failure_on_call,
                calls: 0,
            };
            let mut warnings = CapturingPublicationWarnings::default();

            let result = publish_report_set_with_dependencies(
                &targets,
                &reports,
                &mut |_| Ok(()),
                &mut writer,
                &mut remover,
                &mut warnings,
            );

            assert!(matches!(result, Err(GateRunError::Publication(_))));
            for (index, (target, bytes)) in [
                (&targets.a, reports.a.as_slice()),
                (&targets.b, reports.b.as_slice()),
                (&targets.c, reports.c.as_slice()),
            ]
            .into_iter()
            .enumerate()
            {
                if index < completed_fixture_count {
                    assert_eq!(fs::read(target).unwrap(), bytes);
                } else {
                    assert!(!target.exists());
                }
            }
            assert!(
                !targets.decision.exists(),
                "an error must never coexist with the authoritative decision"
            );
            assert_eq!(private_temp_names(&root).len(), 1);
            assert!(warnings.messages.is_empty());
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn publication_io_decision_unlink_failure_succeeds_with_manual_review_warning() {
        let root = publication_io_test_directory("decision-unlink");
        let targets = publication_io_targets(&root);
        let reports = publication_io_reports();
        let mut writer = FilesystemReportWriter;
        let mut remover = FailingReportTempRemover {
            failure_on_call: 4,
            calls: 0,
        };
        let mut warnings = CapturingPublicationWarnings::default();

        let published = publish_report_set_with_dependencies(
            &targets,
            &reports,
            &mut |_| Ok(()),
            &mut writer,
            &mut remover,
            &mut warnings,
        )
        .expect("a linked decision remains authoritative when only its temp cleanup fails");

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
        assert_eq!(
            warnings.messages,
            vec![
                "decision report was published but its private temporary remains; manual review is required before another attempt"
                    .to_owned()
            ]
        );
        assert_eq!(private_temp_names(&root).len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn publication_io_decision_unlink_failure_stays_successful_when_warning_delivery_fails() {
        let root = publication_io_test_directory("decision-unlink-warning");
        let targets = publication_io_targets(&root);
        let reports = publication_io_reports();
        let mut writer = FilesystemReportWriter;
        let mut remover = FailingReportTempRemover {
            failure_on_call: 4,
            calls: 0,
        };
        let mut warnings = FailingPublicationWarnings;

        let published = publish_report_set_with_dependencies(
            &targets,
            &reports,
            &mut |_| Ok(()),
            &mut writer,
            &mut remover,
            &mut warnings,
        )
        .expect("warning delivery must not invalidate an already linked decision");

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
        assert_eq!(private_temp_names(&root).len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn docker_daemon_environment_removes_inherited_docker_compose_and_project_variables() {
        let inherited = [
            (OsString::from("HOME"), OsString::from("/safe/home")),
            (
                OsString::from("DOCKER_HOST"),
                OsString::from("tcp://unsafe"),
            ),
            (
                OsString::from("COMPOSE_PROJECT_NAME"),
                OsString::from("unsafe"),
            ),
            (
                OsString::from("POWERSCOPE_DAY5_DOCKER_LABEL"),
                OsString::from("stale"),
            ),
        ];

        assert_eq!(
            DockerDaemonEnvironment::from_inherited(inherited).base,
            vec![
                (OsString::from("HOME"), OsString::from("/safe/home")),
                (OsString::from("LC_ALL"), OsString::from("C")),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn docker_controls_and_fixed_fixture_c_launch_share_one_sanitized_daemon_environment() {
        use std::os::unix::fs::PermissionsExt;

        let root = publication_io_test_directory("shared-docker-daemon-environment");
        let real_docker = root.join("real-docker");
        let transcript = root.join("docker-environment.log");
        let quoted_transcript = format!(
            "'{}'",
            transcript
                .display()
                .to_string()
                .replace('\'', "'\\\"'\\\"'")
        );
        fs::write(
            &real_docker,
            format!(
                "#!/bin/sh\n{{\nprintf 'ARG0=%s\\n' \"${{1-}}\"\nprintf 'SAFE_BASE=%s\\n' \"${{SAFE_BASE-}}\"\nprintf 'LC_ALL=%s\\n' \"${{LC_ALL-}}\"\nprintf 'PATH=%s\\n' \"${{PATH-}}\"\nprintf 'DOCKER_HOST=%s\\n' \"${{DOCKER_HOST-}}\"\nprintf 'DOCKER_CONTEXT=%s\\n' \"${{DOCKER_CONTEXT-}}\"\nprintf 'DOCKER_CONFIG=%s\\n' \"${{DOCKER_CONFIG-}}\"\nprintf 'COMPOSE_PROJECT=%s\\n' \"${{COMPOSE_PROJECT-}}\"\nprintf 'POWERSCOPE_STALE=%s\\n' \"${{POWERSCOPE_STALE-}}\"\nprintf '%s\\n' --\n}} >> {quoted_transcript}\nexit 0\n"
            ),
        )
        .expect("fake real Docker source is written");
        let mut permissions = fs::metadata(&real_docker)
            .expect("fake real Docker metadata is readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&real_docker, permissions).expect("fake real Docker is executable");

        let docker = ResolvedDocker::resolve_with_inherited_environment_for_test(
            &real_docker,
            [
                (OsString::from("SAFE_BASE"), OsString::from("captured")),
                (OsString::from("LC_ALL"), OsString::from("unsafe")),
                (OsString::from("PATH"), OsString::from("/safe/base-path")),
                (OsString::from("HOME"), root.clone().into_os_string()),
                (OsString::from("PWD"), root.clone().into_os_string()),
                (
                    OsString::from("DOCKER_HOST"),
                    OsString::from("tcp://unsafe"),
                ),
                (
                    OsString::from("DOCKER_CONTEXT"),
                    OsString::from("unsafe-context"),
                ),
                (
                    OsString::from("DOCKER_CONFIG"),
                    OsString::from("/unsafe/config"),
                ),
                (
                    OsString::from("COMPOSE_PROJECT"),
                    OsString::from("unsafe-compose"),
                ),
                (
                    OsString::from("POWERSCOPE_STALE"),
                    OsString::from("unsafe-powerscope"),
                ),
            ],
        )
        .expect("test-only resolved Docker captures its injected environment");

        for control in [
            DockerControl::ListByLabel(
                "org.powerscope.day5.run=safe.0123456789abcdef0123456789abcdef",
            ),
            DockerControl::InspectOwnership("abcdef012345"),
            DockerControl::Stop("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"),
            DockerControl::Kill("abcdef012345"),
            DockerControl::Remove(
                "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
            ),
            DockerControl::InspectAbsent("abcdef012345"),
        ] {
            run_docker_control(&docker, control)
                .expect("reviewed Docker control sees the sanitized daemon environment");
        }

        let fake_cargo = root.join("fake-cargo");
        fs::write(
            &fake_cargo,
            "#!/bin/sh\nexec docker image inspect --format '{{index .RepoDigests 0}}' openroad/orfs:latest\n",
        )
        .expect("fake cargo source is written");
        let mut permissions = fs::metadata(&fake_cargo)
            .expect("fake cargo metadata is readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&fake_cargo, permissions).expect("fake cargo is executable");
        let receipts = root.join("receipts");
        fs::create_dir(&receipts).expect("fixture-C receipt directory is created");
        let mut permissions = fs::metadata(&receipts)
            .expect("fixture-C receipt metadata is readable")
            .permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&receipts, permissions)
            .expect("fixture-C receipt directory is private");
        let child_path = OsString::from(format!(
            "{}/tools/day5:/usr/bin:/bin",
            env!("CARGO_MANIFEST_DIR")
        ));
        let request = FixtureCLaunchRequest::new(
            fake_cargo,
            |_| Ok(()),
            docker,
            root.clone(),
            root.join("raw"),
            root.join("evidence.txt"),
            "safe.0123456789abcdef0123456789abcdef".into(),
            receipts,
            child_path.clone(),
        )
        .expect("fixed fixture-C request is valid");
        let interrupted = AtomicBool::new(false);
        let output = match request.execute_system(&interrupted, || {}) {
            FixtureCExecutionOutcome::Started(Ok(output)) => output,
            outcome => panic!("fixed fixture-C launch reaches the day-5 shim: {outcome:?}"),
        };
        assert!(output.success);

        let records = fs::read_to_string(&transcript)
            .expect("the fake Docker records every control and shim call")
            .split("--\n")
            .filter(|record| !record.is_empty())
            .map(|record| {
                record
                    .lines()
                    .map(|line| {
                        let (key, value) = line
                            .split_once('=')
                            .expect("transcript line has a key and value");
                        (key.to_owned(), value.to_owned())
                    })
                    .collect::<BTreeMap<_, _>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            records.len(),
            7,
            "six controls and the fixed C shim call run"
        );
        for record in &records {
            assert_eq!(record["SAFE_BASE"], "captured");
            assert_eq!(record["LC_ALL"], "C");
            assert_eq!(record["DOCKER_HOST"], "");
            assert_eq!(record["DOCKER_CONTEXT"], "");
            assert_eq!(record["DOCKER_CONFIG"], "");
            assert_eq!(record["COMPOSE_PROJECT"], "");
            assert_eq!(record["POWERSCOPE_STALE"], "");
        }
        let controls = records
            .iter()
            .filter(|record| record["ARG0"] == "container")
            .collect::<Vec<_>>();
        assert_eq!(controls.len(), 6);
        assert!(controls
            .iter()
            .all(|record| record["PATH"] == "/safe/base-path"));
        let fixture_c = records
            .iter()
            .find(|record| record["ARG0"] == "image")
            .expect("the fixed C launch reaches the shim's exact image-inspect call");
        assert_eq!(fixture_c["PATH"], child_path.to_string_lossy());

        fs::remove_dir_all(root).expect("test directory is removed");
    }

    #[cfg(unix)]
    #[test]
    fn fixed_fixture_c_launch_passes_workspace_relative_output_paths_to_the_child() {
        use std::os::unix::fs::PermissionsExt;

        let root = publication_io_test_directory("fixture-c-relative-output-paths");
        let cargo = root.join("fake-cargo");
        fs::write(
            &cargo,
            "#!/bin/sh\ntest \"${POWERSCOPE_FIXTURE_C_RAW_DIR-}\" = scratch/fixture-c/launch-boundary-raw && test \"${POWERSCOPE_FIXTURE_C_EVIDENCE-}\" = scratch/fixture-c/launch-boundary-evidence.txt\n",
        )
        .expect("fake Cargo source is written");
        let mut permissions = fs::metadata(&cargo)
            .expect("fake Cargo metadata is readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&cargo, permissions).expect("fake Cargo is executable");

        let docker = root.join("fake-docker");
        fs::write(&docker, "#!/bin/sh\nexit 0\n").expect("fake Docker source is written");
        let mut permissions = fs::metadata(&docker)
            .expect("fake Docker metadata is readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&docker, permissions).expect("fake Docker is executable");

        let receipts = root.join("scratch/fixture-c/launch-boundary-receipts");
        fs::create_dir_all(&receipts).expect("fixture-C receipt directory is created");
        let mut permissions = fs::metadata(&receipts)
            .expect("fixture-C receipt metadata is readable")
            .permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&receipts, permissions)
            .expect("fixture-C receipt directory is private");

        let request = FixtureCLaunchRequest::new(
            cargo,
            |_| Ok(()),
            ResolvedDocker::resolve(&docker).expect("fake Docker resolves"),
            root.clone(),
            root.join("scratch/fixture-c/launch-boundary-raw"),
            root.join("scratch/fixture-c/launch-boundary-evidence.txt"),
            "safe.0123456789abcdef0123456789abcdef".into(),
            receipts,
            OsString::from("/usr/bin:/bin"),
        )
        .expect("fixed fixture-C request retains absolute internal paths");

        let output = match request.execute_system(&AtomicBool::new(false), || {}) {
            FixtureCExecutionOutcome::Started(Ok(output)) => output,
            outcome => panic!("fixed fixture-C child runs: {outcome:?}"),
        };

        assert!(
            output.success,
            "the actual fixed child receives workspace-relative fixture-C output paths"
        );
        fs::remove_dir_all(root).expect("test directory is removed");
    }
}
