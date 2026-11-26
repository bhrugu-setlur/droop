use droop::{
    fixture_c::{
        compare_fixture_c_with_monitored_diagnostics, FixtureCBenchmarkRow,
        FixtureCHarnessTelemetry, FixtureCReportProvenance, PdnsimSummary,
    },
    openroad_spice::{parse_openroad_spice, Decimal, NodeClass, StaticPdn},
    reduced_dc::{ReducedDcMonitoredDiagnostics, ReducedDcResult},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::symlink,
        process::{CommandExt, ExitStatusExt},
    },
    path::{Component, Path, PathBuf},
    process::{self, Child, ChildStderr, Command, ExitStatus, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};

const EXPORTER_PATH: &str = "tools/export_fixture_c.tcl";
const FROZEN_ANALYSIS_PATH: &str = "fixtures/c_cpu/analyze.tcl";
const REFERENCE_PATH: &str = "fixtures/gate-reference.txt";
const CPU_DEF_PATH: &str =
    "/Users/bhrugusetlur/dev/cpu-design/openroad/work/results/sky130hd/cpu8/base/6_final.def";
const TECH_LEF_PATH: &str =
    "/OpenROAD-flow-scripts/flow/platforms/sky130hd/lef/sky130_fd_sc_hd.tlef";
const CELL_LEF_PATH: &str =
    "/OpenROAD-flow-scripts/flow/platforms/sky130hd/lef/sky130_fd_sc_hd_merged.lef";
const LIBERTY_PATH: &str =
    "/OpenROAD-flow-scripts/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib";
const SET_RC_PATH: &str = "/OpenROAD-flow-scripts/flow/platforms/sky130hd/setRC.tcl";
const ORFS_IMAGE: &str = "openroad/orfs:latest";
const ORFS_DIGEST: &str = "sha256:1671deadac534ca2caf402d2b50d2ac8451f2cd2ed210c691e3b004dcc91ce75";
const OPENROAD_COMMIT: &str = "20d2d5c16e";

const REFERENCE_SHA256: &str = "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c";
const ANALYSIS_SHA256: &str = "558a02321abd4b97b5b4c81561ca41f4f33f0ccccf5880bd0a6aa96e0f3a12ae";
const CPU_DEF_SHA256: &str = "8f0f09f18ce0190de066d46c0bbfd465db1f6a2efba17aaed2e5c055d7717da2";
const TECH_LEF_SHA256: &str = "8e99b4e8b016db0713029ebcae6b2cc2aedd9c2c49682e2f23521dd0b1a2085e";
const CELL_LEF_SHA256: &str = "44180aaa0068b1fcb0789f128b090304c01ad48f511d3f7afa66c90b3e176ec5";
const LIBERTY_SHA256: &str = "ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9";
const SET_RC_SHA256: &str = "6aeade350bf498177ea61506db8849a064a71848b05c18ad6a6e1fc5d62c962a";

const FIXTURE_C_RAW_DIR_ENV: &str = "POWERSCOPE_FIXTURE_C_RAW_DIR";
const FIXTURE_C_EVIDENCE_ENV: &str = "POWERSCOPE_FIXTURE_C_EVIDENCE";

static TEMPORARY_DIRECTORY_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static TEMPORARY_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct ExportRun {
    stdout: String,
    output_dir: PathBuf,
}

struct ManifestFacts<'a> {
    input_hashes: &'a BTreeMap<String, String>,
    output_hashes: &'a BTreeMap<String, String>,
    openroad_version: &'a str,
    container_digest: &'a str,
    analysis_corner: &'a str,
    dbu_per_micron: u32,
    matched_count: usize,
    matched_masters: &'a BTreeSet<String>,
    baseline_summary: &'a PdnsimSummary,
    workaround_summary: &'a PdnsimSummary,
    pdn: &'a StaticPdn,
    max_assembled_row_width: usize,
    binding_metrics: &'a BenchmarkMetrics,
}

const INPUT_HASH_LABELS: [&str; 8] = [
    "gate_reference",
    "frozen_analysis",
    "cpu_def",
    "technology_lef",
    "merged_cell_lef",
    "liberty",
    "set_rc",
    "exporter_tcl",
];
const OUTPUT_HASH_LABELS: [&str; 3] = ["pdnsim_baseline_csv", "pdnsim_export_csv", "pdn_spice"];

const VOLT_UNITS: [(&str, Decimal); 5] = [
    (
        "mV",
        Decimal {
            mantissa: 1,
            exponent: -3,
        },
    ),
    (
        "uV",
        Decimal {
            mantissa: 1,
            exponent: -6,
        },
    ),
    (
        "µV",
        Decimal {
            mantissa: 1,
            exponent: -6,
        },
    ),
    (
        "nV",
        Decimal {
            mantissa: 1,
            exponent: -9,
        },
    ),
    (
        "V",
        Decimal {
            mantissa: 1,
            exponent: 0,
        },
    ),
];
const POWER_UNITS: [(&str, Decimal); 3] = [
    (
        "mW",
        Decimal {
            mantissa: 1,
            exponent: -3,
        },
    ),
    (
        "uW",
        Decimal {
            mantissa: 1,
            exponent: -6,
        },
    ),
    (
        "W",
        Decimal {
            mantissa: 1,
            exponent: 0,
        },
    ),
];
const PERCENT_UNITS: [(&str, Decimal); 1] = [(
    "%",
    Decimal {
        mantissa: 1,
        exponent: 0,
    },
)];

fn exporter_text() -> String {
    fs::read_to_string(EXPORTER_PATH)
        .unwrap_or_else(|error| panic!("could not read {EXPORTER_PATH}: {error}"))
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FixtureCOutputPaths {
    raw_dir: PathBuf,
    evidence_path: PathBuf,
    run_suffix: String,
}

impl FixtureCOutputPaths {
    fn from_environment() -> Result<Self, String> {
        Self::from_values(
            std::env::var_os(FIXTURE_C_RAW_DIR_ENV),
            std::env::var_os(FIXTURE_C_EVIDENCE_ENV),
        )
    }

    fn from_values(
        raw_dir: Option<OsString>,
        evidence_path: Option<OsString>,
    ) -> Result<Self, String> {
        let raw_dir = parse_fixture_c_output_path(FIXTURE_C_RAW_DIR_ENV, raw_dir)?;
        let evidence_path = parse_fixture_c_output_path(FIXTURE_C_EVIDENCE_ENV, evidence_path)?;
        let run_suffix = raw_dir
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .ok_or_else(|| format!("{FIXTURE_C_RAW_DIR_ENV} must end in a UTF-8 run suffix"))?
            .to_owned();
        if evidence_path.file_name().is_none() {
            return Err(format!(
                "{FIXTURE_C_EVIDENCE_ENV} must name an evidence file"
            ));
        }
        Ok(Self {
            raw_dir,
            evidence_path,
            run_suffix,
        })
    }

    fn raw_target(&self, root: &Path) -> PathBuf {
        root.join(&self.raw_dir)
    }

    fn evidence_target(&self, root: &Path) -> PathBuf {
        root.join(&self.evidence_path)
    }
}

fn parse_fixture_c_output_path(name: &str, value: Option<OsString>) -> Result<PathBuf, String> {
    let value = value.ok_or_else(|| format!("{name} must be set"))?;
    if value.is_empty() {
        return Err(format!("{name} must not be empty"));
    }
    let path = PathBuf::from(value);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!("{name} must be a workspace-relative path"));
    }
    if path.as_os_str().is_empty() || path.components().next().is_none() {
        return Err(format!("{name} must not be empty"));
    }
    let rendered = path
        .to_str()
        .ok_or_else(|| format!("{name} must be valid UTF-8 for evidence rendering"))?;
    if rendered.chars().any(char::is_control) {
        return Err(format!(
            "{name} must not contain control characters in evidence rendering"
        ));
    }
    Ok(path)
}

fn prepare_fixture_c_output_paths(root: &Path, paths: &FixtureCOutputPaths) -> Result<(), String> {
    let canonical_root = fs::canonicalize(root)
        .map_err(|error| format!("could not canonicalize fixture-C workspace root: {error}"))?;
    let raw_target = canonical_root.join(normalize_fixture_c_output_path(&paths.raw_dir)?);
    let evidence_target =
        canonical_root.join(normalize_fixture_c_output_path(&paths.evidence_path)?);
    reject_nested_fixture_c_output_targets(&canonical_root, &raw_target, &evidence_target)?;

    ensure_existing_workspace_ancestors(&canonical_root, &raw_target)?;
    ensure_existing_workspace_ancestors(&canonical_root, &evidence_target)?;
    if target_is_occupied(&raw_target)? {
        return Err(format!(
            "refusing to reuse existing raw output target {}",
            paths.raw_dir.display()
        ));
    }
    if target_is_occupied(&evidence_target)? {
        return Err(format!(
            "refusing to overwrite existing evidence target {}",
            paths.evidence_path.display()
        ));
    }

    let raw_parent = create_permitted_workspace_parents(&canonical_root, &raw_target)?;
    reject_nested_fixture_c_output_targets(&canonical_root, &raw_target, &evidence_target)?;
    let raw_leaf = raw_target
        .file_name()
        .ok_or_else(|| "raw output target has no directory leaf".to_owned())?;
    claim_fixture_c_raw_leaf(&raw_parent.join(raw_leaf))?;

    let evidence_parent = create_permitted_workspace_parents(&canonical_root, &evidence_target)?;
    reject_nested_fixture_c_output_targets(&canonical_root, &raw_target, &evidence_target)?;
    let evidence_leaf = evidence_target
        .file_name()
        .ok_or_else(|| "evidence target has no file leaf".to_owned())?;
    if target_is_occupied(&evidence_parent.join(evidence_leaf))? {
        return Err(format!(
            "refusing to overwrite existing evidence target {}",
            paths.evidence_path.display()
        ));
    }
    Ok(())
}

fn normalize_fixture_c_output_path(path: &Path) -> Result<PathBuf, String> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(component) => normalized.push(component),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("fixture-C output target must remain workspace-relative".to_owned())
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err("fixture-C output target must not be empty".to_owned());
    }
    Ok(normalized)
}

fn reject_nested_fixture_c_output_targets(
    canonical_root: &Path,
    raw_target: &Path,
    evidence_target: &Path,
) -> Result<(), String> {
    let resolved_raw_target = resolve_fixture_c_intended_target(canonical_root, raw_target)?;
    let resolved_evidence_target =
        resolve_fixture_c_intended_target(canonical_root, evidence_target)?;
    if resolved_raw_target.starts_with(&resolved_evidence_target) {
        return Err(
            "raw output target must not equal or be nested beneath evidence target".to_owned(),
        );
    }
    Ok(())
}

fn resolve_fixture_c_intended_target(
    canonical_root: &Path,
    target: &Path,
) -> Result<PathBuf, String> {
    let components = target
        .strip_prefix(canonical_root)
        .map_err(|_| "fixture-C output target escaped canonical workspace root".to_owned())?
        .components()
        .map(|component| match component {
            Component::Normal(component) => Ok(component),
            _ => Err("fixture-C output target is not safely normalized".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut current = canonical_root.to_owned();
    for (index, component) in components.iter().enumerate() {
        let candidate = current.join(component);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() || metadata.is_dir() => {
                let resolved = fs::canonicalize(&candidate)
                    .map_err(|error| format!("could not resolve output ancestor: {error}"))?;
                if !resolved.starts_with(canonical_root) {
                    return Err(
                        "fixture-C output ancestor escapes canonical workspace root".to_owned()
                    );
                }
                current = resolved;
            }
            Ok(_) if index + 1 == components.len() => return Ok(candidate),
            Ok(_) => return Err("fixture-C output ancestor is not a directory".to_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let mut intended = current;
                for missing_component in &components[index..] {
                    intended.push(missing_component);
                }
                return Ok(intended);
            }
            Err(error) => return Err(format!("could not inspect output ancestor: {error}")),
        }
    }
    Ok(current)
}

fn target_is_occupied(target: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(target) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("could not inspect output target: {error}")),
    }
}

fn ensure_existing_workspace_ancestors(canonical_root: &Path, target: &Path) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "fixture-C output target has no parent".to_owned())?;
    let relative_parent = parent
        .strip_prefix(canonical_root)
        .map_err(|_| "fixture-C output target escaped canonical workspace root".to_owned())?;
    let mut current = canonical_root.to_owned();
    for component in relative_parent.components() {
        let Component::Normal(component) = component else {
            return Err("fixture-C output target is not safely normalized".to_owned());
        };
        let candidate = current.join(component);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) => {
                if !metadata.file_type().is_symlink() && !metadata.is_dir() {
                    return Err("fixture-C output ancestor is not a directory".to_owned());
                }
                let resolved = fs::canonicalize(&candidate)
                    .map_err(|error| format!("could not resolve output ancestor: {error}"))?;
                if !resolved.starts_with(canonical_root) {
                    return Err(
                        "fixture-C output ancestor escapes canonical workspace root".to_owned()
                    );
                }
                current = resolved;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("could not inspect output ancestor: {error}")),
        }
    }
    Ok(())
}

fn create_permitted_workspace_parents(
    canonical_root: &Path,
    target: &Path,
) -> Result<PathBuf, String> {
    let parent = target
        .parent()
        .ok_or_else(|| "fixture-C output target has no parent".to_owned())?;
    let relative_parent = parent
        .strip_prefix(canonical_root)
        .map_err(|_| "fixture-C output target escaped canonical workspace root".to_owned())?;
    let mut current = canonical_root.to_owned();
    for component in relative_parent.components() {
        let Component::Normal(component) = component else {
            return Err("fixture-C output target is not safely normalized".to_owned());
        };
        let candidate = current.join(component);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) => {
                if !metadata.file_type().is_symlink() && !metadata.is_dir() {
                    return Err("fixture-C output ancestor is not a directory".to_owned());
                }
                let resolved = fs::canonicalize(&candidate)
                    .map_err(|error| format!("could not resolve output ancestor: {error}"))?;
                if !resolved.starts_with(canonical_root) {
                    return Err(
                        "fixture-C output ancestor escapes canonical workspace root".to_owned()
                    );
                }
                current = resolved;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&candidate)
                    .map_err(|error| format!("could not create output parent: {error}"))?;
                current = fs::canonicalize(&candidate)
                    .map_err(|error| format!("could not resolve created output parent: {error}"))?;
            }
            Err(error) => return Err(format!("could not inspect output ancestor: {error}")),
        }
    }
    Ok(current)
}

fn claim_fixture_c_raw_leaf(raw_target: &Path) -> Result<(), String> {
    fs::create_dir(raw_target).map_err(|error| {
        format!(
            "could not atomically claim raw output target {}: {error}",
            raw_target.display()
        )
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FixtureCPhase {
    OutputPreflight,
    HostIdentity,
    ContainerIdentity,
    OpenroadIdentity,
    Export,
    ExportValidation,
    Parse,
    Manifest,
    Benchmark,
    Comparison,
    Gate,
}

impl FixtureCPhase {
    const ALL: [Self; 11] = [
        Self::OutputPreflight,
        Self::HostIdentity,
        Self::ContainerIdentity,
        Self::OpenroadIdentity,
        Self::Export,
        Self::ExportValidation,
        Self::Parse,
        Self::Benchmark,
        Self::Manifest,
        Self::Comparison,
        Self::Gate,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::OutputPreflight => "output_preflight",
            Self::HostIdentity => "host_identity",
            Self::ContainerIdentity => "container_identity",
            Self::OpenroadIdentity => "openroad_identity",
            Self::Export => "export",
            Self::ExportValidation => "export_validation",
            Self::Parse => "parse",
            Self::Manifest => "manifest",
            Self::Benchmark => "benchmark",
            Self::Comparison => "comparison",
            Self::Gate => "gate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureCPhaseStatus {
    NotRun,
    Pass,
    Fail,
}

impl FixtureCPhaseStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::NotRun => "NOT_RUN",
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureCWinner {
    NotRun,
    NoWinner,
    Selected(BenchmarkMethod),
}

impl FixtureCWinner {
    fn as_str(self) -> &'static str {
        match self {
            Self::NotRun => "NOT_RUN",
            Self::NoWinner => "none",
            Self::Selected(method) => method.as_str(),
        }
    }

    fn from_selected_backend(selected_backend: Option<BenchmarkMethod>) -> Self {
        match selected_backend {
            Some(method) => Self::Selected(method),
            None => Self::NoWinner,
        }
    }
}

#[derive(Debug, Clone)]
struct FixtureCEvidenceState {
    paths: FixtureCOutputPaths,
    measured_commit_sha: String,
    input_hashes: BTreeMap<String, String>,
    output_hashes: BTreeMap<String, String>,
    tool_identities: BTreeMap<String, String>,
    container_identity: Option<String>,
    manifest_fields: BTreeMap<String, String>,
    benchmark_details: Option<String>,
    winner: FixtureCWinner,
    binding_gate: Option<bool>,
    phases: BTreeMap<FixtureCPhase, FixtureCPhaseStatus>,
}

impl FixtureCEvidenceState {
    fn new(paths: &FixtureCOutputPaths, measured_commit_sha: impl Into<String>) -> Self {
        Self {
            paths: paths.clone(),
            measured_commit_sha: measured_commit_sha.into(),
            input_hashes: BTreeMap::new(),
            output_hashes: BTreeMap::new(),
            tool_identities: BTreeMap::new(),
            container_identity: None,
            manifest_fields: BTreeMap::new(),
            benchmark_details: None,
            winner: FixtureCWinner::NotRun,
            binding_gate: None,
            phases: FixtureCPhase::ALL
                .into_iter()
                .map(|phase| (phase, FixtureCPhaseStatus::NotRun))
                .collect(),
        }
    }

    fn mark_passed(&mut self, phase: FixtureCPhase) {
        self.phases.insert(phase, FixtureCPhaseStatus::Pass);
    }

    fn mark_failed(&mut self, phase: FixtureCPhase) {
        self.phases.insert(phase, FixtureCPhaseStatus::Fail);
    }

    fn status(&self, phase: FixtureCPhase) -> FixtureCPhaseStatus {
        self.phases
            .get(&phase)
            .copied()
            .unwrap_or(FixtureCPhaseStatus::NotRun)
    }
}

#[derive(Debug, Clone)]
struct FixtureCRunFailure {
    phase: FixtureCPhase,
    reason: String,
    rendered_report: Option<String>,
}

impl FixtureCRunFailure {
    fn at(phase: FixtureCPhase, reason: impl Into<String>) -> Self {
        Self {
            phase,
            reason: reason.into(),
            rendered_report: None,
        }
    }

    fn with_report(
        phase: FixtureCPhase,
        reason: impl Into<String>,
        rendered_report: String,
    ) -> Self {
        Self {
            phase,
            reason: reason.into(),
            rendered_report: Some(rendered_report),
        }
    }
}

fn render_fixture_c_command(paths: &FixtureCOutputPaths) -> String {
    format!(
        "{FIXTURE_C_RAW_DIR_ENV}={} {FIXTURE_C_EVIDENCE_ENV}={} cargo test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture",
        shell_word(paths.raw_dir.to_str().expect("validated raw path is UTF-8")),
        shell_word(paths.evidence_path.to_str().expect("validated evidence path is UTF-8")),
    )
}

fn shell_word(value: &str) -> String {
    if !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/'))
    {
        return value.to_owned();
    }
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn render_evidence_map(output: &mut String, label: &str, values: &BTreeMap<String, String>) {
    if values.is_empty() {
        output.push_str(&format!("# {label}=NOT_RECORDED\n"));
        return;
    }
    for (key, value) in values {
        output.push_str(&format!(
            "# {label}_{key}={}\n",
            sanitize_fixture_c_detail(value)
        ));
    }
}

fn stable_fixture_c_reason_category(reason: &str) -> &'static str {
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

fn stable_fixture_c_failure_code(phase: FixtureCPhase, reason: &str) -> String {
    format!(
        "{}_{}",
        phase.as_str().to_ascii_uppercase(),
        stable_fixture_c_reason_category(reason)
    )
}

fn sanitize_fixture_c_detail(value: &str) -> String {
    let single_line = value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>();
    redact_labeled_fixture_c_identifiers(&redact_absolute_fixture_c_paths(&single_line))
}

fn sanitize_fixture_c_detail_block(value: &str) -> String {
    let mut lines = value
        .split('\n')
        .map(sanitize_fixture_c_detail)
        .collect::<Vec<_>>();
    if value.ends_with('\n') {
        lines.pop();
        format!("{}\n", lines.join("\n"))
    } else {
        lines.join("\n")
    }
}

fn redact_absolute_fixture_c_paths(value: &str) -> String {
    let characters = value.chars().collect::<Vec<_>>();
    let mut output = String::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        let begins_absolute_path =
            character == '/' && (index == 0 || !is_fixture_c_path_character(characters[index - 1]));
        if !begins_absolute_path {
            output.push(character);
            index += 1;
            continue;
        }

        let mut end = index + 1;
        while end < characters.len() && is_fixture_c_path_character(characters[end]) {
            end += 1;
        }
        output.push_str("<REDACTED_PATH>");
        index = end;
    }
    output
}

fn is_fixture_c_path_character(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(character, '/' | '.' | '_' | '-' | '~' | '%' | '+' | '@')
}

fn redact_labeled_fixture_c_identifiers(value: &str) -> String {
    const LABELS: [&str; 27] = [
        "process=",
        "process_group=",
        "process_group ",
        "process-group=",
        "process-group ",
        "process group=",
        "process group ",
        "process_id=",
        "process-id=",
        "process id=",
        "process id ",
        "session_id=",
        "session-id=",
        "session id=",
        "session id ",
        "session=",
        "session:",
        "session ",
        "pgid=",
        "pgid ",
        "pgrp=",
        "pgrp ",
        "pid=",
        "pid:",
        "pid ",
        "group=",
        "group ",
    ];
    let lower = value.to_ascii_lowercase();
    let mut output = String::new();
    let mut cursor = 0;
    while cursor < value.len() {
        let mut next = None;
        for label in LABELS {
            if let Some((offset, _)) = lower[cursor..].match_indices(label).find(|(offset, _)| {
                let start = cursor + *offset;
                start == 0
                    || !value[..start]
                        .chars()
                        .next_back()
                        .is_some_and(is_fixture_c_identifier_character)
            }) {
                let start = cursor + offset;
                if next
                    .as_ref()
                    .is_none_or(|(earliest, _): &(usize, &str)| start < *earliest)
                {
                    next = Some((start, label));
                }
            }
        }
        let Some((start, label)) = next else {
            output.push_str(&value[cursor..]);
            break;
        };
        let identifier_start = start + label.len();
        output.push_str(&value[cursor..identifier_start]);
        let mut identifier_end = identifier_start;
        while identifier_end < value.len() {
            let character = value[identifier_end..]
                .chars()
                .next()
                .expect("identifier cursor remains in bounds");
            if !is_fixture_c_identifier_character(character) {
                break;
            }
            identifier_end += character.len_utf8();
        }
        if identifier_end == identifier_start {
            cursor = identifier_start;
            continue;
        }
        output.push_str("<REDACTED_ID>");
        cursor = identifier_end;
    }
    output
}

fn is_fixture_c_identifier_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
}

fn render_fixture_c_evidence_context(output: &mut String, state: &FixtureCEvidenceState) {
    output.push_str(&format!(
        "# run_suffix={}\n",
        sanitize_fixture_c_detail(&state.paths.run_suffix)
    ));
    output.push_str(&format!(
        "# measured_commit_sha={}\n",
        sanitize_fixture_c_detail(&state.measured_commit_sha)
    ));
    output.push_str(&format!(
        "# exact_command={}\n",
        render_fixture_c_command(&state.paths)
    ));
    render_evidence_map(output, "input_hashes", &state.input_hashes);
    render_evidence_map(output, "output_hashes", &state.output_hashes);
    render_evidence_map(output, "tool_identity", &state.tool_identities);
    output.push_str(&format!(
        "# container_identity={}\n",
        state
            .container_identity
            .as_deref()
            .map(sanitize_fixture_c_detail)
            .unwrap_or_else(|| "NOT_RECORDED".to_owned())
    ));
    render_evidence_map(output, "manifest", &state.manifest_fields);
    for phase in FixtureCPhase::ALL {
        output.push_str(&format!(
            "# phase_{}={}\n",
            phase.as_str(),
            state.status(phase).as_str()
        ));
    }
    output.push_str(&format!("# winner={}\n", state.winner.as_str(),));
    output.push_str(&format!(
        "# binding_gate={}\n",
        match state.binding_gate {
            Some(true) => "PASS",
            Some(false) => "FAIL",
            None => "NOT_RUN",
        }
    ));
    output.push_str(&sanitize_fixture_c_detail_block(
        state
            .benchmark_details
            .as_deref()
            .unwrap_or("# candidate_results=NOT_RUN\n"),
    ));
}

fn render_fixture_c_prior_attempts_and_caveats(output: &mut String) {
    output.push_str("# prior_attempt count=3\n");
    output.push_str("# prior_attempt suffix=preliminary-1 result=ZERO_TEST_MATCH compact_report=NOT_WRITTEN raw_artifacts=NOT_CREATED\n");
    output.push_str("# prior_attempt suffix=preliminary-2 result=OPENROAD_LAUNCHER_FAILURE compact_report=NOT_WRITTEN raw_artifacts=NOT_CREATED\n");
    output.push_str("# prior_attempt suffix=preliminary-3 result=DUPLICATE_TERMINAL_COORDINATE compact_report=NOT_WRITTEN selection_and_gate_row=NOT_WRITTEN raw_export_and_candidate_artifacts=RETAINED\n");
    output.push_str("# shared_extraction_caveat=PDNSim and PowerScope share OpenROAD write_pg_spice extraction; this comparison does not independently validate physical extraction.\n");
    output.push_str("# faer_continuing_role=faer remains the existing MNA and transient solver dependency regardless of the fixture-C backend decision.\n");
}

fn render_fixture_c_failure_evidence(
    state: &FixtureCEvidenceState,
    failure_phase: FixtureCPhase,
    failure_reason: &str,
    rendered_report: Option<&str>,
) -> String {
    let mut output = String::from("# PowerScope fixture-C static cross-check\n");
    output.push_str("# status=FAIL\n");
    output.push_str(&format!("# failure_phase={}\n", failure_phase.as_str()));
    output.push_str(&format!(
        "# failure_code={}\n",
        stable_fixture_c_failure_code(failure_phase, failure_reason)
    ));
    output.push_str(&format!(
        "# failure_reason={}\n",
        sanitize_fixture_c_detail(failure_reason)
    ));
    render_fixture_c_evidence_context(&mut output, state);
    if let Some(rendered_report) = rendered_report {
        output.push_str(&sanitize_fixture_c_detail_block(rendered_report));
    }
    render_fixture_c_prior_attempts_and_caveats(&mut output);
    output
}

fn render_fixture_c_success_evidence(
    state: &FixtureCEvidenceState,
    rendered_report: &str,
) -> String {
    let mut output = String::from("# PowerScope fixture-C static cross-check\n");
    output.push_str("# status=PASS\n");
    render_fixture_c_evidence_context(&mut output, state);
    output.push_str(&sanitize_fixture_c_detail_block(rendered_report));
    render_fixture_c_prior_attempts_and_caveats(&mut output);
    output
}

fn record_fixture_c_failure(
    root: &Path,
    state: &mut FixtureCEvidenceState,
    phase: FixtureCPhase,
    reason: impl AsRef<str>,
    rendered_report: Option<&str>,
) -> Result<(), String> {
    let reason = reason.as_ref();
    state.mark_failed(phase);
    let evidence = render_fixture_c_failure_evidence(state, phase, reason, rendered_report);
    write_new_evidence_atomically(&state.paths.evidence_target(root), |file| {
        file.write_all(evidence.as_bytes())
    })
    .map_err(|error| format!("could not write fixture-C failure evidence: {error}"))
}

fn fail_fixture_c_run(
    root: &Path,
    state: &mut FixtureCEvidenceState,
    phase: FixtureCPhase,
    reason: impl AsRef<str>,
    rendered_report: Option<&str>,
) -> Result<(), String> {
    let reason = reason.as_ref();
    record_fixture_c_failure(root, state, phase, reason, rendered_report)?;
    Err(reason.to_owned())
}

fn finalize_rendered_fixture_c_gate(
    root: &Path,
    state: &mut FixtureCEvidenceState,
    rendered_report: &str,
    gate_passes: bool,
) -> Result<(), String> {
    state.binding_gate = Some(gate_passes);
    if gate_passes {
        state.mark_passed(FixtureCPhase::Gate);
        return Ok(());
    }
    fail_fixture_c_run(
        root,
        state,
        FixtureCPhase::Gate,
        "rendered binding gate exceeds the frozen 2 percent tolerance",
        Some(rendered_report),
    )
}

const BENCHMARK_POLL_INTERVAL: Duration = Duration::from_millis(50);
const BENCHMARK_TIMEOUT: Duration = Duration::from_secs(120);
const MEMORY_LIMIT_BYTES: u64 = 24_u64 * 1024 * 1024 * 1024;
const VOLTAGE_AGREEMENT_LIMIT_VOLTS: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BenchmarkMethod {
    FaerCholesky,
    FaerLu,
    FullMna,
}

impl BenchmarkMethod {
    fn as_str(self) -> &'static str {
        match self {
            Self::FaerCholesky => "faer-cholesky",
            Self::FaerLu => "faer-lu",
            Self::FullMna => "full-mna",
        }
    }

    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "faer-cholesky" => Ok(Self::FaerCholesky),
            "faer-lu" => Ok(Self::FaerLu),
            "full-mna" => Ok(Self::FullMna),
            _ => Err(format!("unknown benchmark method `{value}`")),
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::FaerCholesky => 0,
            Self::FaerLu => 1,
            Self::FullMna => 2,
        }
    }

    fn is_reduced(self) -> bool {
        !matches!(self, Self::FullMna)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SelectionInput {
    method: BenchmarkMethod,
    eligible: bool,
    median_memory_bytes: u64,
    median_factor_plus_solve_seconds: f64,
}

impl SelectionInput {
    fn eligible(
        method: BenchmarkMethod,
        median_memory_bytes: u64,
        median_factor_plus_solve_seconds: f64,
    ) -> Self {
        Self {
            method,
            eligible: true,
            median_memory_bytes,
            median_factor_plus_solve_seconds,
        }
    }

    fn ineligible(method: BenchmarkMethod) -> Self {
        Self {
            method,
            eligible: false,
            median_memory_bytes: 0,
            median_factor_plus_solve_seconds: 0.0,
        }
    }
}

fn compare_low_memory_choice(left: &SelectionInput, right: &SelectionInput) -> std::cmp::Ordering {
    left.median_memory_bytes
        .cmp(&right.median_memory_bytes)
        .then_with(|| {
            left.median_factor_plus_solve_seconds
                .total_cmp(&right.median_factor_plus_solve_seconds)
        })
        .then_with(|| left.method.priority().cmp(&right.method.priority()))
}

fn compare_speed_exception_choice(
    left: &SelectionInput,
    right: &SelectionInput,
) -> std::cmp::Ordering {
    left.median_factor_plus_solve_seconds
        .total_cmp(&right.median_factor_plus_solve_seconds)
        .then_with(|| left.median_memory_bytes.cmp(&right.median_memory_bytes))
        .then_with(|| left.method.priority().cmp(&right.method.priority()))
}

fn select_backend(candidates: &[SelectionInput]) -> Result<BenchmarkMethod, String> {
    let eligible: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|candidate| candidate.eligible && candidate.method.is_reduced())
        .collect();
    if eligible.is_empty() {
        return Err("no reduced candidate is selection-eligible".to_owned());
    }
    if let Some(invalid) = eligible.iter().find(|candidate| {
        !candidate.median_factor_plus_solve_seconds.is_finite()
            || candidate.median_factor_plus_solve_seconds < 0.0
    }) {
        return Err(format!(
            "selection candidate {} has an invalid median time",
            invalid.method.as_str()
        ));
    }
    let lowest_memory = eligible
        .iter()
        .min_by(|left, right| compare_low_memory_choice(left, right))
        .expect("nonempty eligible set has a lowest-memory candidate");
    let speed_exceptions: Vec<_> = eligible
        .iter()
        .filter(|candidate| {
            candidate.method != lowest_memory.method
                && candidate.median_factor_plus_solve_seconds
                    <= lowest_memory.median_factor_plus_solve_seconds / 2.0
                && u128::from(candidate.median_memory_bytes) * 4
                    <= u128::from(lowest_memory.median_memory_bytes) * 5
        })
        .collect();
    Ok(speed_exceptions
        .into_iter()
        .min_by(|left, right| compare_speed_exception_choice(left, right))
        .unwrap_or(lowest_memory)
        .method)
}

fn one_thread_hashes_match(hashes: &[String]) -> bool {
    matches!(hashes, [first, second, third] if first == second && second == third)
}

fn binding_cholesky_after_hash_gate(
    one_thread_runs: &[CandidateRun],
) -> Result<&CandidateRun, String> {
    if one_thread_runs.len() != 3 {
        return Err(format!(
            "binding faer-Cholesky needs exactly three one-thread runs, got {}",
            one_thread_runs.len()
        ));
    }
    if one_thread_runs.iter().enumerate().any(|(repetition, run)| {
        run.method != BenchmarkMethod::FaerCholesky
            || run.threads != 1
            || run.repetition != repetition
            || !run.completed
    }) {
        return Err(
            "binding faer-Cholesky has an incomplete or misidentified one-thread run".to_owned(),
        );
    }
    let hashes = one_thread_runs
        .iter()
        .map(|run| {
            run.voltage_hash
                .clone()
                .ok_or_else(|| "completed binding run lacks a stable voltage hash".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !one_thread_hashes_match(&hashes) {
        return Err(
            "binding faer-Cholesky one-thread stable voltage hashes do not all match".to_owned(),
        );
    }
    Ok(&one_thread_runs[0])
}

fn maximum_voltage_difference(left: &[f64], right: &[f64]) -> Result<f64, String> {
    if left.len() != right.len() {
        return Err(format!(
            "voltage vector lengths differ ({} versus {})",
            left.len(),
            right.len()
        ));
    }
    left.iter()
        .zip(right)
        .enumerate()
        .try_fold(0.0_f64, |maximum, (index, (left, right))| {
            if !left.is_finite() || !right.is_finite() {
                return Err(format!("voltage vector row {index} is non-finite"));
            }
            Ok(maximum.max((left - right).abs()))
        })
}

fn one_vs_eight_threads_passes(maximum_difference_volts: f64) -> bool {
    maximum_difference_volts.is_finite()
        && maximum_difference_volts <= VOLTAGE_AGREEMENT_LIMIT_VOLTS
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct GridCrossMethodDiagnostics {
    worst_drop_difference_volts: f64,
    maximum_grid_vector_difference_volts: f64,
}

fn grid_cross_method_diagnostics(
    pdn: &StaticPdn,
    binding: &[f64],
    candidate: &[f64],
) -> Result<GridCrossMethodDiagnostics, String> {
    if binding.len() != pdn.node_names.len() || candidate.len() != pdn.node_names.len() {
        return Err("cross-method voltage vector does not cover every PDN node".to_owned());
    }
    let rail = pdn
        .fixed_voltages
        .iter()
        .find(|source| source.node != 0)
        .ok_or_else(|| "cross-method check has no non-ground fixed rail".to_owned())?
        .volts;
    if !rail.is_finite() {
        return Err("cross-method fixed rail is non-finite".to_owned());
    }
    let mut binding_minimum = f64::INFINITY;
    let mut candidate_minimum = f64::INFINITY;
    let mut maximum_vector_difference = 0.0_f64;
    let mut grid_count = 0usize;
    for node in 0..pdn.node_names.len() {
        if pdn.node_class(node) != Some(NodeClass::Grid) {
            continue;
        }
        let binding_voltage = binding[node];
        let candidate_voltage = candidate[node];
        if !binding_voltage.is_finite() || !candidate_voltage.is_finite() {
            return Err(format!(
                "cross-method grid node {} is non-finite",
                pdn.node_names[node]
            ));
        }
        grid_count = grid_count
            .checked_add(1)
            .ok_or_else(|| "cross-method grid count overflowed".to_owned())?;
        binding_minimum = binding_minimum.min(binding_voltage);
        candidate_minimum = candidate_minimum.min(candidate_voltage);
        maximum_vector_difference =
            maximum_vector_difference.max((binding_voltage - candidate_voltage).abs());
    }
    if grid_count == 0 {
        return Err("cross-method check has no grid nodes".to_owned());
    }
    let worst_drop_difference_volts = ((rail - binding_minimum) - (rail - candidate_minimum)).abs();
    Ok(GridCrossMethodDiagnostics {
        worst_drop_difference_volts,
        maximum_grid_vector_difference_volts: maximum_vector_difference,
    })
}

fn grid_cross_method_check(
    pdn: &StaticPdn,
    binding: &[f64],
    candidate: &[f64],
) -> Result<GridCrossMethodDiagnostics, String> {
    let diagnostics = grid_cross_method_diagnostics(pdn, binding, candidate)?;
    if diagnostics.worst_drop_difference_volts > VOLTAGE_AGREEMENT_LIMIT_VOLTS {
        return Err(format!(
            "cross-method grid worst-drop difference {:.9e} V exceeds {VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e} V",
            diagnostics.worst_drop_difference_volts,
        ));
    }
    Ok(diagnostics)
}

#[derive(Debug, Clone, PartialEq)]
struct BenchmarkMetrics {
    method: BenchmarkMethod,
    threads: usize,
    baseline_only: bool,
    unknowns: usize,
    matrix_nonzeros: usize,
    max_matrix_row_width: usize,
    assemble_seconds: f64,
    symbolic_analysis_seconds: f64,
    numeric_factorization_seconds: f64,
    solve_seconds: f64,
    binding_combined_factor_seconds: f64,
    max_abs_residual: f64,
    componentwise_backward_error: f64,
    max_abs_error_estimate: f64,
    source_current_amps: f64,
    current_balance_amps: f64,
    source_power_watts: f64,
    signed_sink_power_watts: f64,
    resistor_loss_watts: f64,
    power_balance_watts: f64,
    symbolic_builds: usize,
    numeric_factorizations: usize,
    symbolic_reuse: bool,
    canonical_sparsity_fingerprint: Option<String>,
    numerical_verdict: bool,
}

fn parse_hex_f64(field: &str, value: &str) -> Result<f64, String> {
    if value.len() != 16 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "benchmark field `{field}` must be 16 hexadecimal f64 bits"
        ));
    }
    let value = f64::from_bits(
        u64::from_str_radix(value, 16)
            .map_err(|_| format!("benchmark field `{field}` is not hexadecimal"))?,
    );
    if !value.is_finite() {
        return Err(format!("benchmark field `{field}` must be finite"));
    }
    Ok(value)
}

fn parse_nonnegative_hex_f64(field: &str, value: &str) -> Result<f64, String> {
    let value = parse_hex_f64(field, value)?;
    if value < 0.0 {
        return Err(format!("benchmark field `{field}` must be nonnegative"));
    }
    Ok(value)
}

fn parse_benchmark_usize(field: &str, value: &str) -> Result<usize, String> {
    value
        .parse()
        .map_err(|_| format!("benchmark field `{field}` is not an unsigned integer"))
}

fn parse_benchmark_metrics(text: &str) -> Result<BenchmarkMetrics, String> {
    const REQUIRED: [&str; 26] = [
        "assembly_seconds",
        "baseline_only",
        "binding_combined_factor_seconds",
        "canonical_sparsity_fingerprint",
        "componentwise_backward_error",
        "current_balance_amps",
        "format_version",
        "max_matrix_row_width",
        "matrix_nonzeros",
        "max_abs_error_estimate",
        "max_abs_residual",
        "method",
        "numeric_factorization_seconds",
        "numeric_factorizations",
        "numerical_verdict",
        "power_balance_watts",
        "resistor_loss_watts",
        "solve_seconds",
        "signed_sink_power_watts",
        "symbolic_analysis_seconds",
        "symbolic_builds",
        "symbolic_reuse",
        "source_current_amps",
        "source_power_watts",
        "threads",
        "unknowns",
    ];
    let mut fields = BTreeMap::new();
    for (line_number, line) in text.lines().enumerate() {
        let (key, value) = line.split_once('\t').ok_or_else(|| {
            format!(
                "benchmark metrics line {} is not tab-separated",
                line_number + 1
            )
        })?;
        if key.is_empty() || value.is_empty() {
            return Err(format!(
                "benchmark metrics line {} is empty",
                line_number + 1
            ));
        }
        if fields.insert(key, value).is_some() {
            return Err(format!("benchmark metrics duplicate field `{key}`"));
        }
    }
    let allowed: BTreeSet<_> = REQUIRED.iter().copied().collect();
    if let Some(unexpected) = fields.keys().find(|key| !allowed.contains(**key)) {
        return Err(format!("benchmark metrics unexpected field `{unexpected}`"));
    }
    let value = |field: &str| -> Result<&str, String> {
        fields
            .get(field)
            .copied()
            .ok_or_else(|| format!("benchmark metrics missing field `{field}`"))
    };
    for field in REQUIRED {
        let _ = value(field)?;
    }
    if value("format_version")? != "1" {
        return Err("unsupported benchmark metrics format".to_owned());
    }
    let baseline_only = match value("baseline_only")? {
        "true" => true,
        "false" => false,
        other => return Err(format!("invalid baseline-only marker `{other}`")),
    };
    let symbolic_reuse = match value("symbolic_reuse")? {
        "PASS" => true,
        "NOT_APPLICABLE" => false,
        other => return Err(format!("invalid symbolic-reuse marker `{other}`")),
    };
    let numerical_verdict = match value("numerical_verdict")? {
        "PASS" => true,
        "NOT_APPLICABLE" => false,
        other => return Err(format!("invalid numerical-verdict marker `{other}`")),
    };
    let canonical_sparsity_fingerprint = match value("canonical_sparsity_fingerprint")? {
        "NOT_APPLICABLE" => None,
        fingerprint
            if fingerprint.len() == 16
                && fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            Some(fingerprint.to_owned())
        }
        other => return Err(format!("invalid canonical sparsity fingerprint `{other}`")),
    };
    let metrics = BenchmarkMetrics {
        method: BenchmarkMethod::parse(value("method")?)?,
        threads: parse_benchmark_usize("threads", value("threads")?)?,
        baseline_only,
        unknowns: parse_benchmark_usize("unknowns", value("unknowns")?)?,
        matrix_nonzeros: parse_benchmark_usize("matrix_nonzeros", value("matrix_nonzeros")?)?,
        max_matrix_row_width: parse_benchmark_usize(
            "max_matrix_row_width",
            value("max_matrix_row_width")?,
        )?,
        assemble_seconds: parse_nonnegative_hex_f64(
            "assembly_seconds",
            value("assembly_seconds")?,
        )?,
        symbolic_analysis_seconds: parse_nonnegative_hex_f64(
            "symbolic_analysis_seconds",
            value("symbolic_analysis_seconds")?,
        )?,
        numeric_factorization_seconds: parse_nonnegative_hex_f64(
            "numeric_factorization_seconds",
            value("numeric_factorization_seconds")?,
        )?,
        solve_seconds: parse_nonnegative_hex_f64("solve_seconds", value("solve_seconds")?)?,
        binding_combined_factor_seconds: parse_nonnegative_hex_f64(
            "binding_combined_factor_seconds",
            value("binding_combined_factor_seconds")?,
        )?,
        max_abs_residual: parse_nonnegative_hex_f64(
            "max_abs_residual",
            value("max_abs_residual")?,
        )?,
        componentwise_backward_error: parse_nonnegative_hex_f64(
            "componentwise_backward_error",
            value("componentwise_backward_error")?,
        )?,
        max_abs_error_estimate: parse_nonnegative_hex_f64(
            "max_abs_error_estimate",
            value("max_abs_error_estimate")?,
        )?,
        source_current_amps: parse_hex_f64("source_current_amps", value("source_current_amps")?)?,
        current_balance_amps: parse_hex_f64(
            "current_balance_amps",
            value("current_balance_amps")?,
        )?,
        source_power_watts: parse_hex_f64("source_power_watts", value("source_power_watts")?)?,
        signed_sink_power_watts: parse_hex_f64(
            "signed_sink_power_watts",
            value("signed_sink_power_watts")?,
        )?,
        resistor_loss_watts: parse_hex_f64("resistor_loss_watts", value("resistor_loss_watts")?)?,
        power_balance_watts: parse_hex_f64("power_balance_watts", value("power_balance_watts")?)?,
        symbolic_builds: parse_benchmark_usize("symbolic_builds", value("symbolic_builds")?)?,
        numeric_factorizations: parse_benchmark_usize(
            "numeric_factorizations",
            value("numeric_factorizations")?,
        )?,
        symbolic_reuse,
        canonical_sparsity_fingerprint,
        numerical_verdict,
    };
    if metrics.threads == 0 {
        return Err("benchmark metrics records zero threads".to_owned());
    }
    if metrics.baseline_only != matches!(metrics.method, BenchmarkMethod::FullMna) {
        return Err("benchmark method and baseline marker disagree".to_owned());
    }
    if !metrics.baseline_only
        && (!metrics.symbolic_reuse
            || !metrics.numerical_verdict
            || metrics.canonical_sparsity_fingerprint.is_none()
            || metrics.symbolic_builds != 1
            || metrics.numeric_factorizations != 2)
    {
        return Err("reduced benchmark record lacks the required reuse proof".to_owned());
    }
    Ok(metrics)
}

fn parse_stable_voltages(pdn: &StaticPdn, text: &str) -> Result<Vec<f64>, String> {
    let mut rows = BTreeMap::new();
    let mut previous = None::<String>;
    for (line_number, line) in text.lines().enumerate() {
        let (node, bits) = line
            .split_once('\t')
            .ok_or_else(|| format!("voltage line {} is not tab-separated", line_number + 1))?;
        if node.is_empty() {
            return Err(format!(
                "voltage line {} has an empty node",
                line_number + 1
            ));
        }
        if previous.as_deref().is_some_and(|previous| previous >= node) {
            return Err("stable voltage records are not strictly sorted by node".to_owned());
        }
        previous = Some(node.to_owned());
        let voltage = parse_hex_f64("stable voltage", bits)?;
        if rows.insert(node.to_owned(), voltage).is_some() {
            return Err(format!("duplicate stable voltage node `{node}`"));
        }
    }
    if rows.len() != pdn.node_names.len() {
        return Err(format!(
            "stable voltage file has {} rows for {} PDN nodes",
            rows.len(),
            pdn.node_names.len()
        ));
    }
    pdn.node_names
        .iter()
        .map(|node| {
            rows.get(node)
                .copied()
                .ok_or_else(|| format!("stable voltage file is missing `{node}`"))
        })
        .collect()
}

fn stable_voltage_sha256(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn reconstruct_reduced_result(
    pdn: &StaticPdn,
    metrics: &BenchmarkMetrics,
    stable_voltages: &str,
) -> Result<ReducedDcResult, String> {
    if metrics.method != BenchmarkMethod::FaerCholesky || metrics.baseline_only {
        return Err("only a reduced faer-Cholesky record can bind the fixture-C gate".to_owned());
    }
    if !metrics.symbolic_reuse
        || !metrics.numerical_verdict
        || metrics.symbolic_builds != 1
        || metrics.numeric_factorizations != 2
    {
        return Err("binding record does not carry a passing reuse preflight".to_owned());
    }
    if metrics.binding_combined_factor_seconds
        != metrics.symbolic_analysis_seconds + metrics.numeric_factorization_seconds
    {
        return Err("binding factor time does not equal symbolic plus numeric time".to_owned());
    }
    let voltages = parse_stable_voltages(pdn, stable_voltages)?;
    for source in &pdn.fixed_voltages {
        if voltages[source.node].to_bits() != source.volts.to_bits() {
            return Err(format!(
                "stable voltage record does not restore fixed source `{}` exactly",
                source.name
            ));
        }
    }
    Ok(ReducedDcResult {
        voltages,
        unknowns: metrics.unknowns,
        matrix_nonzeros: metrics.matrix_nonzeros,
        max_abs_residual: metrics.max_abs_residual,
        componentwise_backward_error: metrics.componentwise_backward_error,
        max_abs_error_estimate: metrics.max_abs_error_estimate,
        assemble_seconds: metrics.assemble_seconds,
        factor_seconds: metrics.binding_combined_factor_seconds,
        solve_seconds: metrics.solve_seconds,
    })
}

fn benchmark_metrics_text() -> String {
    [
        "assembly_seconds\t0000000000000000",
        "baseline_only\tfalse",
        "binding_combined_factor_seconds\t0000000000000000",
        "canonical_sparsity_fingerprint\t0123456789abcdef",
        "componentwise_backward_error\t0000000000000000",
        "current_balance_amps\t0000000000000000",
        "format_version\t1",
        "max_matrix_row_width\t1",
        "matrix_nonzeros\t1",
        "max_abs_error_estimate\t0000000000000000",
        "max_abs_residual\t0000000000000000",
        "method\tfaer-cholesky",
        "numeric_factorization_seconds\t0000000000000000",
        "numeric_factorizations\t2",
        "numerical_verdict\tPASS",
        "power_balance_watts\t0000000000000000",
        "resistor_loss_watts\t3f747ae147ae147b",
        "solve_seconds\t0000000000000000",
        "signed_sink_power_watts\t3fc6666666666666",
        "symbolic_analysis_seconds\t0000000000000000",
        "symbolic_builds\t1",
        "symbolic_reuse\tPASS",
        "source_current_amps\t3fb999999999999a",
        "source_power_watts\t3fc70a3d70a3d70a",
        "threads\t1",
        "unknowns\t1",
    ]
    .join("\n")
        + "\n"
}

fn parse_macos_time_l_peak_resident_bytes(text: &str) -> Result<Option<u64>, String> {
    let mut peak = None;
    for line in text.lines() {
        let trimmed = line.trim();
        let Some(prefix) = trimmed.strip_suffix("maximum resident set size") else {
            continue;
        };
        let fields: Vec<_> = prefix.split_whitespace().collect();
        if fields.len() != 1 {
            return Err("macOS time -l peak-resident line is malformed".to_owned());
        }
        let parsed = fields[0]
            .parse::<u64>()
            .map_err(|_| "macOS time -l peak-resident value is not bytes".to_owned())?;
        if peak.replace(parsed).is_some() {
            return Err("macOS time -l reported more than one peak resident size".to_owned());
        }
    }
    Ok(peak)
}

fn classify_time_l_measurement(text: &str, requires_time_l: bool) -> (Option<u64>, bool) {
    match parse_macos_time_l_peak_resident_bytes(text) {
        Ok(peak) => (peak, requires_time_l && peak.is_none()),
        Err(_) => (None, true),
    }
}

fn rss_kib_to_bytes(kibibytes: u64) -> Result<u64, String> {
    kibibytes
        .checked_mul(1024)
        .ok_or_else(|| "ps RSS KiB-to-byte conversion overflowed".to_owned())
}

fn sum_group_rss_kib_to_bytes(text: &str) -> Result<Option<u64>, String> {
    let mut total_kibibytes = 0_u64;
    let mut has_rss_row = false;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        has_rss_row = true;
        let value = line
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("ps RSS row `{line}` is not an unsigned KiB value"))?;
        total_kibibytes = total_kibibytes
            .checked_add(value)
            .ok_or_else(|| "summed ps RSS KiB values overflowed".to_owned())?;
    }
    has_rss_row
        .then(|| rss_kib_to_bytes(total_kibibytes))
        .transpose()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ConservativePeak {
    peak_bytes: Option<u64>,
    sampling_miss_bytes: Option<u64>,
}

fn conservative_peak_memory_bytes(
    sampled_bytes: Option<u64>,
    time_l_bytes: Option<u64>,
) -> ConservativePeak {
    ConservativePeak {
        peak_bytes: match (sampled_bytes, time_l_bytes) {
            (Some(sampled), Some(time_l)) => Some(sampled.max(time_l)),
            (Some(sampled), None) => Some(sampled),
            (None, Some(time_l)) => Some(time_l),
            (None, None) => None,
        },
        sampling_miss_bytes: match (sampled_bytes, time_l_bytes) {
            (Some(sampled), Some(time_l)) => Some(sampled.abs_diff(time_l)),
            (Some(_), None) | (None, Some(_)) | (None, None) => None,
        },
    }
}

fn completed_run_peak_is_within_limit(peak_bytes: Option<u64>) -> bool {
    peak_bytes.is_some_and(|peak_bytes| peak_bytes <= MEMORY_LIMIT_BYTES)
}

#[derive(Debug, Clone, Copy)]
struct ProcessLimits {
    poll_interval: Duration,
    timeout: Duration,
    cleanup_timeout: Duration,
    memory_limit_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProcessMeasurement {
    timed_out: bool,
    memory_limit_exceeded: bool,
    sampled_group_peak_bytes: Option<u64>,
    time_l_peak_resident_bytes: Option<u64>,
    conservative_peak: ConservativePeak,
    sampling_miss_bytes: Option<u64>,
    termination_signal: Option<String>,
    nonzero_exit: bool,
    timing_malformed: bool,
    stderr: String,
}

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

fn signal_name(signal: i32) -> String {
    match signal {
        1 => "SIGHUP".to_owned(),
        2 => "SIGINT".to_owned(),
        6 => "SIGABRT".to_owned(),
        9 => "SIGKILL".to_owned(),
        11 => "SIGSEGV".to_owned(),
        15 => "SIGTERM".to_owned(),
        other => format!("SIG{other}"),
    }
}

fn is_absent_process_error(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(3)
}

fn kill_process_group(pgid: i32) -> Result<(), String> {
    // SAFETY: POSIX kill with a negative process-group ID targets exactly the
    // child group created by CommandExt::process_group(0); no arbitrary PID is
    // derived from input text.
    let result = unsafe { kill(-pgid, 9) };
    if result == 0 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    if is_absent_process_error(&error) {
        return Ok(());
    }
    Err(format!("could not kill process group {pgid}: {error}"))
}

fn process_group_pids(pgid: i32) -> Result<Vec<i32>, String> {
    let output = Command::new("/bin/ps")
        .args(["-o", "pid=", "-g", &pgid.to_string()])
        .output()
        .map_err(|error| format!("could not poll process group {pgid}: {error}"))?;
    if !output.status.success() {
        if output.stdout.iter().all(u8::is_ascii_whitespace)
            && output.stderr.iter().all(u8::is_ascii_whitespace)
        {
            // macOS ps reports an exited process group as status 1 with no
            // output. That is the successful terminal condition for the
            // whole-group cleanup loop, not a failed poll.
            return Ok(Vec::new());
        }
        return Err(format!(
            "ps failed while polling process group {pgid}: {}",
            captured_text(&output.stderr)
        ));
    }
    output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.iter().all(u8::is_ascii_whitespace))
        .map(|line| {
            std::str::from_utf8(line)
                .map_err(|_| "ps process ID output is not UTF-8".to_owned())?
                .trim()
                .parse::<i32>()
                .map_err(|_| "ps process ID output is not numeric".to_owned())
        })
        .collect()
}

fn process_group_rss_bytes(pgid: i32) -> Result<Option<u64>, String> {
    let output = Command::new("/bin/ps")
        .args(["-o", "rss=", "-g", &pgid.to_string()])
        .output()
        .map_err(|error| format!("could not poll process-group RSS {pgid}: {error}"))?;
    if !output.status.success() {
        if output.stdout.iter().all(u8::is_ascii_whitespace)
            && output.stderr.iter().all(u8::is_ascii_whitespace)
        {
            // Match the process-ID poll: macOS reports an exited group as an
            // empty status-1 result. No row means no RSS sample.
            return Ok(None);
        }
        return Err(format!(
            "ps failed while sampling process-group RSS {pgid}: {}",
            captured_text(&output.stderr)
        ));
    }
    let text =
        std::str::from_utf8(&output.stdout).map_err(|_| "ps RSS output is not UTF-8".to_owned())?;
    sum_group_rss_kib_to_bytes(text)
}

fn record_sampled_group_peak(peak: Option<u64>, sample: Option<u64>) -> Option<u64> {
    match (peak, sample) {
        (Some(peak), Some(sample)) => Some(peak.max(sample)),
        (Some(peak), None) => Some(peak),
        (None, Some(sample)) => Some(sample),
        (None, None) => None,
    }
}

fn process_group_is_gone(pgid: i32) -> Result<bool, String> {
    // SAFETY: signal zero performs no action. A negative process-group ID
    // probes exactly the isolated child group created above.
    let result = unsafe { kill(-pgid, 0) };
    if result == 0 {
        return Ok(false);
    }
    let error = io::Error::last_os_error();
    if is_absent_process_error(&error) {
        return Ok(true);
    }
    Err(format!(
        "could not confirm process group {pgid} is gone: {error}"
    ))
}

fn wait_for_process_group_exit(
    pgid: i32,
    poll_interval: Duration,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        match process_group_pids(pgid) {
            Ok(pids) if pids.is_empty() && process_group_is_gone(pgid)? => return Ok(()),
            Ok(_) => {}
            Err(error) => {
                if process_group_is_gone(pgid)? {
                    return Ok(());
                }
                return Err(error);
            }
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "process group {pgid} did not exit before the cleanup timeout"
            ));
        }
        thread::sleep(poll_interval);
    }
}

struct SpawnedProcessGroup {
    child: Child,
    pgid: i32,
    limits: ProcessLimits,
    direct_child_reaped: bool,
    finished: bool,
}

impl SpawnedProcessGroup {
    fn new(child: Child, limits: ProcessLimits) -> Self {
        // On the Unix platforms supported by this harness, the OS pid_t used
        // by Child is a signed 32-bit process ID. Keep this invariant local so
        // no recoverable path exists between spawn and ownership of the group.
        let pgid = i32::try_from(child.id()).expect("Unix child process ID fits i32");
        Self {
            child,
            pgid,
            limits,
            direct_child_reaped: false,
            finished: false,
        }
    }

    fn kill_group(&self) -> Result<(), String> {
        kill_process_group(self.pgid)
    }

    fn mark_direct_child_reaped(&mut self) {
        self.direct_child_reaped = true;
    }

    fn finish(&mut self) {
        self.finished = true;
    }

    fn cleanup_after_error(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();
        if let Err(error) = self.kill_group() {
            errors.push(error);
        }
        if !self.direct_child_reaped {
            match self.child.wait() {
                Ok(_) => self.direct_child_reaped = true,
                Err(error) => {
                    errors.push(format!("could not reap direct benchmark child: {error}"))
                }
            }
        }
        if let Err(error) = wait_for_process_group_exit(
            self.pgid,
            self.limits.poll_interval,
            self.limits.cleanup_timeout,
        ) {
            errors.push(error);
        }
        if errors.is_empty() {
            self.finished = true;
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    fn fail<T>(&mut self, error: String) -> Result<T, String> {
        match self.cleanup_after_error() {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!(
                "{error}; process-group cleanup also failed: {cleanup_error}"
            )),
        }
    }
}

impl Drop for SpawnedProcessGroup {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.cleanup_after_error();
        }
    }
}

trait ProcessMonitor {
    fn sample_group_rss(&mut self, child: &mut Child, pgid: i32) -> Result<Option<u64>, String>;
    fn inspect_direct_child(&mut self, child: &mut Child) -> Result<Option<ExitStatus>, String>;
    fn wait_for_direct_child(&mut self, child: &mut Child) -> Result<ExitStatus, String>;
    fn wait_for_group_exit(
        &mut self,
        pgid: i32,
        poll_interval: Duration,
        timeout: Duration,
    ) -> Result<(), String>;
    fn read_stderr(&mut self, stderr: &mut ChildStderr) -> Result<Vec<u8>, String>;
}

struct SystemProcessMonitor;

impl ProcessMonitor for SystemProcessMonitor {
    fn sample_group_rss(&mut self, _child: &mut Child, pgid: i32) -> Result<Option<u64>, String> {
        process_group_rss_bytes(pgid)
    }

    fn inspect_direct_child(&mut self, child: &mut Child) -> Result<Option<ExitStatus>, String> {
        child
            .try_wait()
            .map_err(|error| format!("could not inspect benchmark process: {error}"))
    }

    fn wait_for_direct_child(&mut self, child: &mut Child) -> Result<ExitStatus, String> {
        child
            .wait()
            .map_err(|error| format!("could not wait for benchmark process: {error}"))
    }

    fn wait_for_group_exit(
        &mut self,
        pgid: i32,
        poll_interval: Duration,
        timeout: Duration,
    ) -> Result<(), String> {
        wait_for_process_group_exit(pgid, poll_interval, timeout)
    }

    fn read_stderr(&mut self, stderr: &mut ChildStderr) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        stderr
            .read_to_end(&mut bytes)
            .map_err(|error| format!("could not read benchmark stderr: {error}"))?;
        Ok(bytes)
    }
}

fn run_monitored_process_group_with_monitor<M: ProcessMonitor>(
    mut command: Command,
    arguments: &[&str],
    limits: ProcessLimits,
    requires_time_l: bool,
    monitor: &mut M,
) -> Result<ProcessMeasurement, String> {
    if limits.poll_interval.is_zero()
        || limits.timeout.is_zero()
        || limits.cleanup_timeout.is_zero()
    {
        return Err(
            "process monitor needs positive polling, timeout, and cleanup durations".to_owned(),
        );
    }
    command
        .args(arguments)
        .process_group(0)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let child = command
        .spawn()
        .map_err(|error| format!("could not start benchmark process group: {error}"))?;
    let mut group = SpawnedProcessGroup::new(child, limits);
    let mut stderr_pipe = match group.child.stderr.take() {
        Some(stderr) => stderr,
        None => return group.fail("benchmark process has no stderr pipe".to_owned()),
    };
    let started = Instant::now();
    let mut sampled_group_peak_bytes = None;
    let mut timed_out = false;
    let mut memory_limit_exceeded = false;
    let mut termination_signal = None;
    let mut direct_status = None;

    loop {
        let sampled = match monitor.sample_group_rss(&mut group.child, group.pgid) {
            Ok(sampled) => sampled,
            Err(error) => return group.fail(error),
        };
        sampled_group_peak_bytes = record_sampled_group_peak(sampled_group_peak_bytes, sampled);
        if let Some(sampled) = sampled {
            if sampled > group.limits.memory_limit_bytes {
                memory_limit_exceeded = true;
                if let Err(error) = group.kill_group() {
                    return group.fail(error);
                }
                termination_signal = Some(signal_name(9));
                break;
            }
        }
        if started.elapsed() >= group.limits.timeout {
            timed_out = true;
            if let Err(error) = group.kill_group() {
                return group.fail(error);
            }
            termination_signal = Some(signal_name(9));
            break;
        }
        match monitor.inspect_direct_child(&mut group.child) {
            Ok(Some(status)) => {
                group.mark_direct_child_reaped();
                direct_status = Some(status);
                break;
            }
            Ok(None) => {}
            Err(error) => return group.fail(error),
        }
        thread::sleep(group.limits.poll_interval);
    }

    let status = match direct_status {
        Some(status) => status,
        None => match monitor.wait_for_direct_child(&mut group.child) {
            Ok(status) => {
                group.mark_direct_child_reaped();
                status
            }
            Err(error) => return group.fail(error),
        },
    };
    if let Err(error) = monitor.wait_for_group_exit(
        group.pgid,
        group.limits.poll_interval,
        group.limits.cleanup_timeout,
    ) {
        return group.fail(error);
    }
    let stderr_bytes = match monitor.read_stderr(&mut stderr_pipe) {
        Ok(stderr_bytes) => stderr_bytes,
        Err(error) => return group.fail(error),
    };
    if termination_signal.is_none() {
        termination_signal = status.signal().map(signal_name);
    }
    let stderr = captured_text(&stderr_bytes);
    let (time_l_peak_resident_bytes, timing_malformed) =
        classify_time_l_measurement(&stderr, requires_time_l);
    let conservative_peak =
        conservative_peak_memory_bytes(sampled_group_peak_bytes, time_l_peak_resident_bytes);
    group.finish();
    Ok(ProcessMeasurement {
        timed_out,
        memory_limit_exceeded,
        sampled_group_peak_bytes,
        time_l_peak_resident_bytes,
        conservative_peak,
        sampling_miss_bytes: conservative_peak.sampling_miss_bytes,
        termination_signal,
        nonzero_exit: !status.success(),
        timing_malformed,
        stderr,
    })
}

fn run_monitored_process_group(
    command: Command,
    arguments: &[&str],
    limits: ProcessLimits,
    requires_time_l: bool,
) -> Result<ProcessMeasurement, String> {
    run_monitored_process_group_with_monitor(
        command,
        arguments,
        limits,
        requires_time_l,
        &mut SystemProcessMonitor,
    )
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ForcedPostSpawnOperation {
    RssPoll,
    ChildStatus,
    DirectChildWait,
    GroupExitWait,
    StderrRead,
}

#[cfg(test)]
struct ForcedPostSpawnErrorMonitor {
    operation: ForcedPostSpawnOperation,
    ready_path: PathBuf,
    injected: bool,
}

#[cfg(test)]
impl ForcedPostSpawnErrorMonitor {
    fn force(&mut self, operation: ForcedPostSpawnOperation) -> Result<(), String> {
        if self.injected || self.operation != operation {
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_secs(1);
        while !self.ready_path.is_file() {
            if Instant::now() >= deadline {
                return Err(format!(
                    "forced post-spawn {operation:?} error could not observe the helper ready file"
                ));
            }
            thread::sleep(Duration::from_millis(1));
        }
        self.injected = true;
        Err(format!("forced post-spawn {operation:?} error"))
    }
}

#[cfg(test)]
impl ProcessMonitor for ForcedPostSpawnErrorMonitor {
    fn sample_group_rss(&mut self, _child: &mut Child, pgid: i32) -> Result<Option<u64>, String> {
        self.force(ForcedPostSpawnOperation::RssPoll)?;
        process_group_rss_bytes(pgid)
    }

    fn inspect_direct_child(&mut self, child: &mut Child) -> Result<Option<ExitStatus>, String> {
        self.force(ForcedPostSpawnOperation::ChildStatus)?;
        child
            .try_wait()
            .map_err(|error| format!("could not inspect benchmark process: {error}"))
    }

    fn wait_for_direct_child(&mut self, child: &mut Child) -> Result<ExitStatus, String> {
        self.force(ForcedPostSpawnOperation::DirectChildWait)?;
        child
            .wait()
            .map_err(|error| format!("could not wait for benchmark process: {error}"))
    }

    fn wait_for_group_exit(
        &mut self,
        pgid: i32,
        poll_interval: Duration,
        timeout: Duration,
    ) -> Result<(), String> {
        self.force(ForcedPostSpawnOperation::GroupExitWait)?;
        wait_for_process_group_exit(pgid, poll_interval, timeout)
    }

    fn read_stderr(&mut self, stderr: &mut ChildStderr) -> Result<Vec<u8>, String> {
        self.force(ForcedPostSpawnOperation::StderrRead)?;
        let mut bytes = Vec::new();
        stderr
            .read_to_end(&mut bytes)
            .map_err(|error| format!("could not read benchmark stderr: {error}"))?;
        Ok(bytes)
    }
}

#[cfg(test)]
#[derive(Default)]
struct ExitBeforeFirstSampleMonitor {
    direct_child_reaped_for_first_sample: bool,
}

#[cfg(test)]
impl ProcessMonitor for ExitBeforeFirstSampleMonitor {
    fn sample_group_rss(&mut self, child: &mut Child, pgid: i32) -> Result<Option<u64>, String> {
        if !self.direct_child_reaped_for_first_sample {
            child
                .wait()
                .map_err(|error| format!("could not prepare exited child for RSS poll: {error}"))?;
            self.direct_child_reaped_for_first_sample = true;
        }
        process_group_rss_bytes(pgid)
    }

    fn inspect_direct_child(&mut self, child: &mut Child) -> Result<Option<ExitStatus>, String> {
        child
            .try_wait()
            .map_err(|error| format!("could not inspect benchmark process: {error}"))
    }

    fn wait_for_direct_child(&mut self, child: &mut Child) -> Result<ExitStatus, String> {
        child
            .wait()
            .map_err(|error| format!("could not wait for benchmark process: {error}"))
    }

    fn wait_for_group_exit(
        &mut self,
        pgid: i32,
        poll_interval: Duration,
        timeout: Duration,
    ) -> Result<(), String> {
        wait_for_process_group_exit(pgid, poll_interval, timeout)
    }

    fn read_stderr(&mut self, stderr: &mut ChildStderr) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        stderr
            .read_to_end(&mut bytes)
            .map_err(|error| format!("could not read benchmark stderr: {error}"))?;
        Ok(bytes)
    }
}

#[cfg(test)]
fn run_monitored_process_group_with_forced_post_spawn_error(
    command: Command,
    arguments: &[&str],
    limits: ProcessLimits,
    operation: ForcedPostSpawnOperation,
    ready_path: &Path,
) -> Result<ProcessMeasurement, String> {
    let mut monitor = ForcedPostSpawnErrorMonitor {
        operation,
        ready_path: ready_path.to_owned(),
        injected: false,
    };
    run_monitored_process_group_with_monitor(command, arguments, limits, false, &mut monitor)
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

#[derive(Debug, Clone)]
struct CandidateRun {
    method: BenchmarkMethod,
    threads: usize,
    repetition: usize,
    completed: bool,
    failure: Option<String>,
    process: ProcessMeasurement,
    metrics_path: PathBuf,
    voltages_path: PathBuf,
    metrics: Option<BenchmarkMetrics>,
    voltages: Option<Vec<f64>>,
    voltage_hash: Option<String>,
}

fn unavailable_process_measurement() -> ProcessMeasurement {
    ProcessMeasurement {
        timed_out: false,
        memory_limit_exceeded: false,
        sampled_group_peak_bytes: None,
        time_l_peak_resident_bytes: None,
        conservative_peak: ConservativePeak {
            peak_bytes: None,
            sampling_miss_bytes: None,
        },
        sampling_miss_bytes: None,
        termination_signal: None,
        nonzero_exit: false,
        timing_malformed: false,
        stderr: String::new(),
    }
}

#[cfg(test)]
fn completed_candidate_for_test(
    method: BenchmarkMethod,
    threads: usize,
    repetition: usize,
    voltage_hash: &str,
) -> CandidateRun {
    let metrics_text = benchmark_metrics_text()
        .replacen(
            "method\tfaer-cholesky",
            &format!("method\t{}", method.as_str()),
            1,
        )
        .replacen("threads\t1", &format!("threads\t{threads}"), 1);
    let metrics_text = if method == BenchmarkMethod::FullMna {
        metrics_text.replacen("baseline_only\tfalse", "baseline_only\ttrue", 1)
    } else {
        metrics_text
    };
    let metrics =
        parse_benchmark_metrics(&metrics_text).expect("test benchmark metrics are complete");
    CandidateRun {
        method,
        threads,
        repetition,
        completed: true,
        failure: None,
        process: ProcessMeasurement {
            timed_out: false,
            memory_limit_exceeded: false,
            sampled_group_peak_bytes: Some(1),
            time_l_peak_resident_bytes: Some(1),
            conservative_peak: ConservativePeak {
                peak_bytes: Some(1),
                sampling_miss_bytes: Some(0),
            },
            sampling_miss_bytes: Some(0),
            termination_signal: None,
            nonzero_exit: false,
            timing_malformed: false,
            stderr: String::new(),
        },
        metrics_path: PathBuf::new(),
        voltages_path: PathBuf::new(),
        metrics: Some(metrics),
        voltages: Some(vec![0.0, 1.8, 1.75]),
        voltage_hash: Some(voltage_hash.to_owned()),
    }
}

fn default_process_limits() -> ProcessLimits {
    ProcessLimits {
        poll_interval: BENCHMARK_POLL_INTERVAL,
        timeout: BENCHMARK_TIMEOUT,
        cleanup_timeout: Duration::from_secs(5),
        memory_limit_bytes: MEMORY_LIMIT_BYTES,
    }
}

fn run_fixture_c_candidate(
    binary: &Path,
    input: &Path,
    method: BenchmarkMethod,
    threads: usize,
    repetition: usize,
    output_directory: &Path,
) -> Result<CandidateRun, String> {
    if threads == 0 {
        return Err("fixture-C candidate needs a positive thread count".to_owned());
    }
    let prefix = format!("{}-{}-{repetition}", method.as_str(), threads);
    let metrics_path = output_directory.join(format!("{prefix}.metrics"));
    let voltages_path = output_directory.join(format!("{prefix}.voltages"));
    let mut command = Command::new("/usr/bin/time");
    command
        .arg("-l")
        .arg(binary)
        .arg("--input")
        .arg(input)
        .arg("--method")
        .arg(method.as_str())
        .arg("--threads")
        .arg(threads.to_string())
        .arg("--metrics")
        .arg(&metrics_path)
        .arg("--voltages")
        .arg(&voltages_path);
    let process = match run_monitored_process_group(command, &[], default_process_limits(), true) {
        Ok(process) => process,
        Err(error) => {
            return Ok(CandidateRun {
                method,
                threads,
                repetition,
                completed: false,
                failure: Some(format!("candidate monitor failure: {error}")),
                process: unavailable_process_measurement(),
                metrics_path,
                voltages_path,
                metrics: None,
                voltages: None,
                voltage_hash: None,
            });
        }
    };
    let missing_conservative_peak = process.conservative_peak.peak_bytes.is_none();
    let conservative_peak_exceeds_limit = process
        .conservative_peak
        .peak_bytes
        .is_some_and(|peak| peak > MEMORY_LIMIT_BYTES);
    let resource_failure = process.timed_out
        || process.memory_limit_exceeded
        || missing_conservative_peak
        || conservative_peak_exceeds_limit
        || process.timing_malformed;
    if resource_failure || process.nonzero_exit {
        let failure = if process.timed_out {
            format!(
                "resource failure: timeout after {} seconds",
                BENCHMARK_TIMEOUT.as_secs()
            )
        } else if process.memory_limit_exceeded || conservative_peak_exceeds_limit {
            format!(
                "resource failure: conservative peak {} bytes exceeds {} bytes",
                process
                    .conservative_peak
                    .peak_bytes
                    .map(|peak| peak.to_string())
                    .unwrap_or_else(|| "NOT_RECORDED".to_owned()),
                MEMORY_LIMIT_BYTES
            )
        } else if missing_conservative_peak {
            "resource failure: no conservative memory peak was measured".to_owned()
        } else if process.timing_malformed {
            "resource failure: malformed or absent macOS time -l record".to_owned()
        } else {
            "candidate exited nonzero".to_owned()
        };
        return Ok(CandidateRun {
            method,
            threads,
            repetition,
            completed: false,
            failure: Some(failure),
            process,
            metrics_path,
            voltages_path,
            metrics: None,
            voltages: None,
            voltage_hash: None,
        });
    }

    let result = (|| -> Result<(BenchmarkMetrics, Vec<f64>, String), String> {
        let metrics_text = fs::read_to_string(&metrics_path)
            .map_err(|error| format!("candidate metrics output is missing: {error}"))?;
        let metrics = parse_benchmark_metrics(&metrics_text)?;
        if metrics.method != method || metrics.threads != threads {
            return Err(
                "candidate output method or thread count does not match its invocation".to_owned(),
            );
        }
        let voltage_text = fs::read_to_string(&voltages_path)
            .map_err(|error| format!("candidate voltage output is missing: {error}"))?;
        let pdn_text = fs::read_to_string(input)
            .map_err(|error| format!("candidate input is no longer readable: {error}"))?;
        let pdn = parse_openroad_spice(&pdn_text)
            .map_err(|error| format!("candidate input no longer parses: {error}"))?;
        let voltages = parse_stable_voltages(&pdn, &voltage_text)?;
        Ok((metrics, voltages, stable_voltage_sha256(&voltage_text)))
    })();
    match result {
        Ok((metrics, voltages, voltage_hash)) => Ok(CandidateRun {
            method,
            threads,
            repetition,
            completed: true,
            failure: None,
            process,
            metrics_path,
            voltages_path,
            metrics: Some(metrics),
            voltages: Some(voltages),
            voltage_hash: Some(voltage_hash),
        }),
        Err(failure) => Ok(CandidateRun {
            method,
            threads,
            repetition,
            completed: false,
            failure: Some(format!("malformed candidate output: {failure}")),
            process,
            metrics_path,
            voltages_path,
            metrics: None,
            voltages: None,
            voltage_hash: None,
        }),
    }
}

const FIXED_THREAD_COUNT: usize = 1;
const EIGHT_THREAD_COUNT: usize = 8;
const FIXED_THREAD_REPETITIONS: usize = 3;

#[derive(Debug, Clone)]
struct ReducedCandidateAssessment {
    method: BenchmarkMethod,
    one_thread_runs: Vec<CandidateRun>,
    eight_thread_run: CandidateRun,
    numerical_survivor: bool,
    reusable_factors: bool,
    deterministic: bool,
    thread_stable: bool,
    one_vs_eight_maximum_difference_volts: Option<f64>,
    median_memory_bytes: Option<u64>,
    median_factor_plus_solve_seconds: Option<f64>,
    selection_eligible: bool,
}

#[derive(Debug, Clone, Copy)]
struct CrossMethodRecord {
    left_method: BenchmarkMethod,
    left_threads: usize,
    left_repetition: usize,
    right_method: BenchmarkMethod,
    right_threads: usize,
    right_repetition: usize,
    diagnostics: GridCrossMethodDiagnostics,
}

#[derive(Debug, Clone)]
struct FixtureCBenchmarkHarness {
    binding: Option<ReducedDcResult>,
    selected_backend: Option<BenchmarkMethod>,
    failure_reasons: Vec<String>,
    reduced: Vec<ReducedCandidateAssessment>,
    full_mna: CandidateRun,
    cross_method_records: Vec<CrossMethodRecord>,
    full_mna_diagnostics: Option<GridCrossMethodDiagnostics>,
    full_mna_diagnostic_error: Option<String>,
}

fn reduced_run_is_numerical_survivor(run: &CandidateRun) -> bool {
    run.method.is_reduced()
        && run.completed
        && run
            .metrics
            .as_ref()
            .is_some_and(|metrics| !metrics.baseline_only && metrics.numerical_verdict)
        && run
            .voltages
            .as_ref()
            .is_some_and(|voltages| voltages.iter().all(|voltage| voltage.is_finite()))
}

fn reduced_run_proves_reuse(run: &CandidateRun) -> bool {
    run.metrics.as_ref().is_some_and(|metrics| {
        !metrics.baseline_only
            && metrics.symbolic_reuse
            && metrics.canonical_sparsity_fingerprint.is_some()
            && metrics.symbolic_builds == 1
            && metrics.numeric_factorizations == 2
    })
}

fn factor_plus_solve_seconds(metrics: &BenchmarkMetrics) -> Result<f64, String> {
    let seconds = metrics.symbolic_analysis_seconds
        + metrics.numeric_factorization_seconds
        + metrics.solve_seconds;
    if !seconds.is_finite() || seconds < 0.0 {
        return Err("factor-plus-solve benchmark time is non-finite or negative".to_owned());
    }
    Ok(seconds)
}

fn median_u64(values: impl IntoIterator<Item = u64>) -> Result<u64, String> {
    let mut values = values.into_iter().collect::<Vec<_>>();
    if values.len() != FIXED_THREAD_REPETITIONS {
        return Err(format!(
            "median needs exactly {FIXED_THREAD_REPETITIONS} samples, got {}",
            values.len()
        ));
    }
    values.sort_unstable();
    Ok(values[FIXED_THREAD_REPETITIONS / 2])
}

fn median_f64(values: impl IntoIterator<Item = f64>) -> Result<f64, String> {
    let mut values = values.into_iter().collect::<Vec<_>>();
    if values.len() != FIXED_THREAD_REPETITIONS {
        return Err(format!(
            "median needs exactly {FIXED_THREAD_REPETITIONS} samples, got {}",
            values.len()
        ));
    }
    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err("median benchmark samples must be finite and nonnegative".to_owned());
    }
    values.sort_by(|left, right| left.total_cmp(right));
    Ok(values[FIXED_THREAD_REPETITIONS / 2])
}

fn assess_reduced_candidate(
    method: BenchmarkMethod,
    one_thread_runs: Vec<CandidateRun>,
    eight_thread_run: CandidateRun,
) -> Result<ReducedCandidateAssessment, String> {
    if !method.is_reduced() {
        return Err("the full-MNA baseline cannot receive a reduced assessment".to_owned());
    }
    if one_thread_runs.len() != FIXED_THREAD_REPETITIONS {
        return Err(format!(
            "{} needs exactly {FIXED_THREAD_REPETITIONS} fixed-thread runs",
            method.as_str()
        ));
    }
    if one_thread_runs.iter().enumerate().any(|(repetition, run)| {
        run.method != method || run.threads != FIXED_THREAD_COUNT || run.repetition != repetition
    }) {
        return Err(format!(
            "{} fixed-thread run identity is inconsistent",
            method.as_str()
        ));
    }
    if eight_thread_run.method != method
        || eight_thread_run.threads != EIGHT_THREAD_COUNT
        || eight_thread_run.repetition != 0
    {
        return Err(format!(
            "{} eight-thread run identity is inconsistent",
            method.as_str()
        ));
    }

    let numerical_survivor = one_thread_runs
        .iter()
        .all(reduced_run_is_numerical_survivor);
    let reusable_factors = one_thread_runs.iter().all(reduced_run_proves_reuse);
    let deterministic = one_thread_runs.iter().all(|run| run.completed)
        && one_thread_hashes_match(
            &one_thread_runs
                .iter()
                .map(|run| run.voltage_hash.clone())
                .collect::<Option<Vec<_>>>()
                .unwrap_or_default(),
        );
    let one_vs_eight_maximum_difference_volts = one_thread_runs
        .first()
        .and_then(|one_thread| one_thread.voltages.as_ref())
        .zip(eight_thread_run.voltages.as_ref())
        .map(|(one_thread, eight_thread)| maximum_voltage_difference(one_thread, eight_thread))
        .transpose()?;
    let thread_stable = reduced_run_is_numerical_survivor(&eight_thread_run)
        && one_vs_eight_maximum_difference_volts.is_some_and(one_vs_eight_threads_passes);

    let medians = if one_thread_runs.iter().all(|run| run.completed) {
        let memory = median_u64(
            one_thread_runs
                .iter()
                .map(|run| {
                    run.process.conservative_peak.peak_bytes.ok_or_else(|| {
                        "completed reduced run has no conservative memory peak".to_owned()
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        )?;
        let time = median_f64(
            one_thread_runs
                .iter()
                .map(|run| {
                    run.metrics
                        .as_ref()
                        .ok_or_else(|| "completed reduced run has no benchmark metrics".to_owned())
                        .and_then(factor_plus_solve_seconds)
                })
                .collect::<Result<Vec<_>, _>>()?,
        )?;
        Some((memory, time))
    } else {
        None
    };
    let selection_eligible = numerical_survivor
        && reusable_factors
        && deterministic
        && thread_stable
        && medians.is_some();
    Ok(ReducedCandidateAssessment {
        method,
        one_thread_runs,
        eight_thread_run,
        numerical_survivor,
        reusable_factors,
        deterministic,
        thread_stable,
        one_vs_eight_maximum_difference_volts,
        median_memory_bytes: medians.map(|(memory, _)| memory),
        median_factor_plus_solve_seconds: medians.map(|(_, time)| time),
        selection_eligible,
    })
}

fn prebuild_release_fixture_c_bench(root: &Path) -> Result<PathBuf, String> {
    let output = Command::new("cargo")
        .args(["build", "--release", "--bin", "fixture_c_bench"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("could not start release benchmark build: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "release benchmark build failed: {}",
            captured_text(&output.stderr)
        ));
    }
    let binary = root.join("target/release/fixture_c_bench");
    if !binary.is_file() {
        return Err(format!(
            "release benchmark build did not produce {}",
            binary.display()
        ));
    }
    Ok(binary)
}

fn run_reduced_candidate_repetitions(
    binary: &Path,
    input: &Path,
    method: BenchmarkMethod,
    output_directory: &Path,
) -> Result<ReducedCandidateAssessment, String> {
    let mut one_thread_runs = Vec::with_capacity(FIXED_THREAD_REPETITIONS);
    for repetition in 0..FIXED_THREAD_REPETITIONS {
        one_thread_runs.push(run_fixture_c_candidate(
            binary,
            input,
            method,
            FIXED_THREAD_COUNT,
            repetition,
            output_directory,
        )?);
    }
    let eight_thread_run = run_fixture_c_candidate(
        binary,
        input,
        method,
        EIGHT_THREAD_COUNT,
        0,
        output_directory,
    )?;
    assess_reduced_candidate(method, one_thread_runs, eight_thread_run)
}

fn reconstruct_checked_binding_result(
    pdn: &StaticPdn,
    run: &CandidateRun,
) -> Result<ReducedDcResult, String> {
    if run.method != BenchmarkMethod::FaerCholesky
        || run.threads != FIXED_THREAD_COUNT
        || run.repetition != 0
        || !run.completed
    {
        return Err(
            "binding record is not the completed first one-thread faer-Cholesky run".to_owned(),
        );
    }
    let expected_metrics = run
        .metrics
        .as_ref()
        .ok_or_else(|| "binding record lacks parsed metrics".to_owned())?;
    let metrics_text = fs::read_to_string(&run.metrics_path)
        .map_err(|error| format!("could not reread binding metrics output: {error}"))?;
    let metrics = parse_benchmark_metrics(&metrics_text)?;
    if &metrics != expected_metrics {
        return Err("binding metrics changed after candidate validation".to_owned());
    }
    let expected_hash = run
        .voltage_hash
        .as_deref()
        .ok_or_else(|| "binding record lacks a stable voltage hash".to_owned())?;
    let stable_voltages = fs::read_to_string(&run.voltages_path)
        .map_err(|error| format!("could not reread binding stable voltages: {error}"))?;
    if stable_voltage_sha256(&stable_voltages) != expected_hash {
        return Err("binding stable voltage file changed after hash validation".to_owned());
    }
    reconstruct_reduced_result(pdn, &metrics, &stable_voltages)
}

fn all_reduced_runs(
    assessment: &ReducedCandidateAssessment,
) -> impl Iterator<Item = &CandidateRun> {
    assessment
        .one_thread_runs
        .iter()
        .chain(std::iter::once(&assessment.eight_thread_run))
}

fn cross_check_all_reduced_survivor_pairs(
    pdn: &StaticPdn,
    survivors: &[&CandidateRun],
) -> Result<Vec<CrossMethodRecord>, String> {
    let mut records = Vec::new();
    for (left_index, left) in survivors.iter().enumerate() {
        let left_voltages = left
            .voltages
            .as_ref()
            .ok_or_else(|| "reduced numerical survivor has no stable voltages".to_owned())?;
        for right in survivors.iter().skip(left_index + 1) {
            let right_voltages = right
                .voltages
                .as_ref()
                .ok_or_else(|| "reduced numerical survivor has no stable voltages".to_owned())?;
            let diagnostics = grid_cross_method_check(pdn, left_voltages, right_voltages).map_err(
                |error| {
                    format!(
                        "cross-method reduced survivors {} threads={} repetition={} and {} threads={} repetition={} disagree: {error}",
                        left.method.as_str(),
                        left.threads,
                        left.repetition,
                        right.method.as_str(),
                        right.threads,
                        right.repetition,
                    )
                },
            )?;
            records.push(CrossMethodRecord {
                left_method: left.method,
                left_threads: left.threads,
                left_repetition: left.repetition,
                right_method: right.method,
                right_threads: right.threads,
                right_repetition: right.repetition,
                diagnostics,
            });
        }
    }
    Ok(records)
}

fn benchmark_row_for_reduced(
    assessment: &ReducedCandidateAssessment,
    selected_backend: Option<BenchmarkMethod>,
) -> FixtureCBenchmarkRow {
    let verdict = if Some(assessment.method) == selected_backend {
        "SELECTED"
    } else if assessment.selection_eligible && selected_backend.is_none() {
        "SELECTION_ELIGIBLE_NO_WINNER"
    } else if assessment.selection_eligible {
        "SELECTION_ELIGIBLE_NOT_SELECTED"
    } else if assessment.numerical_survivor {
        "NUMERICAL_SURVIVOR_NOT_SELECTION_ELIGIBLE"
    } else {
        "NOT_NUMERICAL_SURVIVOR"
    };
    FixtureCBenchmarkRow {
        method: assessment.method.as_str().to_owned(),
        verdict: verdict.to_owned(),
        median_peak_memory_bytes: assessment.median_memory_bytes,
        median_factor_plus_solve_seconds: assessment.median_factor_plus_solve_seconds,
    }
}

fn benchmark_row_for_full_mna(run: &CandidateRun) -> FixtureCBenchmarkRow {
    FixtureCBenchmarkRow {
        method: BenchmarkMethod::FullMna.as_str().to_owned(),
        verdict: if run.completed {
            "BASELINE_COMPLETE_NON_GATING".to_owned()
        } else {
            "BASELINE_FAILURE_NON_GATING".to_owned()
        },
        median_peak_memory_bytes: run.process.conservative_peak.peak_bytes,
        median_factor_plus_solve_seconds: run
            .metrics
            .as_ref()
            .and_then(|metrics| factor_plus_solve_seconds(metrics).ok()),
    }
}

fn run_fixture_c_backend_benchmark(
    root: &Path,
    pdn: &StaticPdn,
    input: &Path,
    output_directory: &Path,
) -> Result<FixtureCBenchmarkHarness, String> {
    let binary = prebuild_release_fixture_c_bench(root)?;

    let full_mna = run_fixture_c_candidate(
        &binary,
        input,
        BenchmarkMethod::FullMna,
        FIXED_THREAD_COUNT,
        0,
        output_directory,
    )?;

    let mut reduced = Vec::new();
    for method in [BenchmarkMethod::FaerCholesky, BenchmarkMethod::FaerLu] {
        reduced.push(run_reduced_candidate_repetitions(
            &binary,
            input,
            method,
            output_directory,
        )?);
    }

    let binding_assessment = reduced
        .iter()
        .find(|assessment| assessment.method == BenchmarkMethod::FaerCholesky)
        .ok_or_else(|| "fixed reduced benchmark list omitted faer-Cholesky".to_owned())?;
    let mut failure_reasons = Vec::new();
    let binding = match binding_cholesky_after_hash_gate(&binding_assessment.one_thread_runs) {
        Ok(_binding_run) if !binding_assessment.numerical_survivor => {
            failure_reasons
                .push("binding faer-Cholesky is not a reduced numerical survivor".to_owned());
            None
        }
        Ok(_binding_run) if !binding_assessment.selection_eligible => {
            failure_reasons.push("binding faer-Cholesky is not selection-eligible".to_owned());
            None
        }
        Ok(binding_run) => match reconstruct_checked_binding_result(pdn, binding_run) {
            Ok(binding) => Some(binding),
            Err(error) => {
                failure_reasons.push(format!(
                    "binding faer-Cholesky reconstruction failed: {error}"
                ));
                None
            }
        },
        Err(error) => {
            failure_reasons.push(format!("binding faer-Cholesky hash gate failed: {error}"));
            None
        }
    };
    match reduced
        .iter()
        .find(|assessment| assessment.method == BenchmarkMethod::FaerLu)
    {
        Some(faer_lu) if !faer_lu.numerical_survivor => {
            failure_reasons
                .push("mandatory faer-LU is not a reduced numerical survivor".to_owned());
        }
        Some(_) => {}
        None => failure_reasons.push("fixed reduced benchmark list omitted faer-LU".to_owned()),
    }

    // The hash gate is deliberately complete before reconstruction: the first
    // monitored Cholesky process record is the only possible binding input.
    let reduced_survivors = reduced
        .iter()
        .flat_map(all_reduced_runs)
        .filter(|run| reduced_run_is_numerical_survivor(run))
        .collect::<Vec<_>>();
    let cross_method_records = match cross_check_all_reduced_survivor_pairs(pdn, &reduced_survivors)
    {
        Ok(records) => records,
        Err(error) => {
            failure_reasons.push(format!("reduced cross-method check failed: {error}"));
            Vec::new()
        }
    };

    let full_mna_diagnostic = if full_mna.completed {
        match binding.as_ref().zip(full_mna.voltages.as_ref()) {
            Some((binding, voltages)) => {
                grid_cross_method_diagnostics(pdn, &binding.voltages, voltages).ok()
            }
            None => None,
        }
    } else {
        None
    };
    let full_mna_diagnostic_error = if full_mna.completed && full_mna_diagnostic.is_none() {
        match binding.as_ref().zip(full_mna.voltages.as_ref()) {
            Some((binding, voltages)) => {
                grid_cross_method_diagnostics(pdn, &binding.voltages, voltages)
                    .err()
                    .or_else(|| Some("full-MNA produced no diagnostic".to_owned()))
            }
            None if binding.is_none() => {
                Some("binding faer-Cholesky result is unavailable".to_owned())
            }
            None => Some("full-MNA completed without a parsed voltage vector".to_owned()),
        }
    } else {
        None
    };

    let selected_backend = match select_backend(
        &reduced
            .iter()
            .map(|assessment| SelectionInput {
                method: assessment.method,
                eligible: assessment.selection_eligible,
                median_memory_bytes: assessment.median_memory_bytes.unwrap_or(0),
                median_factor_plus_solve_seconds: assessment
                    .median_factor_plus_solve_seconds
                    .unwrap_or(0.0),
            })
            .collect::<Vec<_>>(),
    ) {
        Ok(selected) => Some(selected),
        Err(error) => {
            failure_reasons.push(format!("backend selection has no winner: {error}"));
            None
        }
    };

    Ok(FixtureCBenchmarkHarness {
        binding,
        selected_backend,
        failure_reasons,
        reduced,
        full_mna,
        cross_method_records,
        full_mna_diagnostics: full_mna_diagnostic,
        full_mna_diagnostic_error,
    })
}

fn benchmark_rows(harness: &FixtureCBenchmarkHarness) -> Vec<FixtureCBenchmarkRow> {
    let mut rows = harness
        .reduced
        .iter()
        .map(|assessment| benchmark_row_for_reduced(assessment, harness.selected_backend))
        .collect::<Vec<_>>();
    rows.push(benchmark_row_for_full_mna(&harness.full_mna));
    rows
}

fn render_optional_bytes(bytes: Option<u64>) -> String {
    bytes
        .map(|bytes| bytes.to_string())
        .unwrap_or_else(|| "NOT_RECORDED".to_owned())
}

fn render_benchmark_harness_details(harness: &FixtureCBenchmarkHarness) -> String {
    let mut output = format!(
        "# benchmark_limits poll_interval_ms={} timeout_seconds={} memory_limit_bytes={} cross_method_limit_V={VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e}\n",
        BENCHMARK_POLL_INTERVAL.as_millis(),
        BENCHMARK_TIMEOUT.as_secs(),
        MEMORY_LIMIT_BYTES,
    );
    let mut runs = harness
        .reduced
        .iter()
        .flat_map(all_reduced_runs)
        .chain(std::iter::once(&harness.full_mna))
        .collect::<Vec<_>>();
    runs.sort_by(|left, right| {
        left.method
            .cmp(&right.method)
            .then_with(|| left.threads.cmp(&right.threads))
            .then_with(|| left.repetition.cmp(&right.repetition))
    });
    for run in runs {
        output.push_str(&format!(
            "# benchmark_run method={} threads={} repetition={} verdict={} timed_out={} memory_limit_exceeded={} termination_signal={} nonzero_exit={} timing_malformed={} sampled_group_peak_bytes={} time_l_peak_resident_bytes={} conservative_peak_bytes={} sampling_miss_bytes={} failure_code={} failure={}\n",
            run.method.as_str(),
            run.threads,
            run.repetition,
            if run.completed { "COMPLETE" } else { "FAILURE" },
            run.process.timed_out,
            run.process.memory_limit_exceeded,
            run.process.termination_signal.as_deref().unwrap_or("NONE"),
            run.process.nonzero_exit,
            run.process.timing_malformed,
            render_optional_bytes(run.process.sampled_group_peak_bytes),
            render_optional_bytes(run.process.time_l_peak_resident_bytes),
            render_optional_bytes(run.process.conservative_peak.peak_bytes),
            render_optional_bytes(run.process.sampling_miss_bytes),
            run.failure
                .as_deref()
                .map(stable_fixture_c_reason_category)
                .unwrap_or("NONE"),
            run.failure
                .as_deref()
                .map(sanitize_fixture_c_detail)
                .unwrap_or_else(|| "NONE".to_owned()),
        ));
    }
    for assessment in &harness.reduced {
        output.push_str(&format!(
            "# reduced_candidate method={} numerical_survivor={} reusable_factors={} deterministic={} thread_stable={} one_vs_eight_maximum_difference_V={} selection_eligible={} median_peak_memory_bytes={} median_factor_plus_solve_seconds={}\n",
            assessment.method.as_str(),
            assessment.numerical_survivor,
            assessment.reusable_factors,
            assessment.deterministic,
            assessment.thread_stable,
            assessment
                .one_vs_eight_maximum_difference_volts
                .map(|difference| format!("{difference:.9e}"))
                .unwrap_or_else(|| "NOT_RECORDED".to_owned()),
            assessment.selection_eligible,
            assessment
                .median_memory_bytes
                .map(|bytes| bytes.to_string())
                .unwrap_or_else(|| "NOT_RECORDED".to_owned()),
            assessment
                .median_factor_plus_solve_seconds
                .map(|seconds| format!("{seconds:.9e}"))
                .unwrap_or_else(|| "NOT_RECORDED".to_owned()),
        ));
    }
    for record in &harness.cross_method_records {
        output.push_str(&format!(
            "# reduced_cross_method left_method={} left_threads={} left_repetition={} right_method={} right_threads={} right_repetition={} worst_grid_drop_difference_V={:.9e} maximum_grid_vector_difference_V={:.9e} limit_V={VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e} verdict=PASS\n",
            record.left_method.as_str(),
            record.left_threads,
            record.left_repetition,
            record.right_method.as_str(),
            record.right_threads,
            record.right_repetition,
            record.diagnostics.worst_drop_difference_volts,
            record.diagnostics.maximum_grid_vector_difference_volts,
        ));
    }
    match harness.full_mna_diagnostics {
        Some(diagnostics) => output.push_str(&format!(
            "# full_mna_non_gating worst_grid_drop_difference_V={:.9e} maximum_grid_vector_difference_V={:.9e} reduced_limit_V={VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e} verdict=DIAGNOSTIC_ONLY\n",
            diagnostics.worst_drop_difference_volts,
            diagnostics.maximum_grid_vector_difference_volts,
        )),
        None => output.push_str(&format!(
            "# full_mna_non_gating worst_grid_drop_difference_V=NOT_RECORDED maximum_grid_vector_difference_V=NOT_RECORDED reduced_limit_V={VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e} verdict=DIAGNOSTIC_UNAVAILABLE reason_code={} reason={}\n",
            harness
                .full_mna_diagnostic_error
                .as_deref()
                .map(stable_fixture_c_reason_category)
                .unwrap_or("BASELINE_DID_NOT_COMPLETE"),
            harness
                .full_mna_diagnostic_error
                .as_deref()
                .map(sanitize_fixture_c_detail)
                .unwrap_or_else(|| "BASELINE_DID_NOT_COMPLETE".to_owned()),
        )),
    }
    output.push_str(&format!(
        "# benchmark_selection selected_backend={} binding_method=faer-cholesky failure_codes={} failure_reasons={}\n",
        harness
            .selected_backend
            .map(BenchmarkMethod::as_str)
            .unwrap_or("none"),
        if harness.failure_reasons.is_empty() {
            "NONE".to_owned()
        } else {
            harness
                .failure_reasons
                .iter()
                .map(|reason| stable_fixture_c_reason_category(reason))
                .collect::<Vec<_>>()
                .join(",")
        },
        if harness.failure_reasons.is_empty() {
            "NONE".to_owned()
        } else {
            harness
                .failure_reasons
                .iter()
                .map(|reason| sanitize_fixture_c_detail(reason))
                .collect::<Vec<_>>()
                .join(" | ")
        },
    ));
    output
}

fn render_unstarted_benchmark_details(reason: &str) -> String {
    let reason_code = stable_fixture_c_reason_category(reason);
    let reason = sanitize_fixture_c_detail(reason);
    let mut output = format!(
        "# benchmark_limits poll_interval_ms={} timeout_seconds={} memory_limit_bytes={} cross_method_limit_V={VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e}\n",
        BENCHMARK_POLL_INTERVAL.as_millis(),
        BENCHMARK_TIMEOUT.as_secs(),
        MEMORY_LIMIT_BYTES,
    );
    for method in [BenchmarkMethod::FaerCholesky, BenchmarkMethod::FaerLu] {
        for repetition in 0..FIXED_THREAD_REPETITIONS {
            output.push_str(&format!(
                "# benchmark_run method={} threads={} repetition={} verdict=NOT_RUN timed_out=NOT_RUN memory_limit_exceeded=NOT_RUN termination_signal=NOT_RUN nonzero_exit=NOT_RUN timing_malformed=NOT_RUN sampled_group_peak_bytes=NOT_RECORDED time_l_peak_resident_bytes=NOT_RECORDED conservative_peak_bytes=NOT_RECORDED sampling_miss_bytes=NOT_RECORDED failure_code={} failure={}\n",
                method.as_str(),
                FIXED_THREAD_COUNT,
                repetition,
                reason_code,
                reason,
            ));
        }
        output.push_str(&format!(
            "# benchmark_run method={} threads={} repetition=0 verdict=NOT_RUN timed_out=NOT_RUN memory_limit_exceeded=NOT_RUN termination_signal=NOT_RUN nonzero_exit=NOT_RUN timing_malformed=NOT_RUN sampled_group_peak_bytes=NOT_RECORDED time_l_peak_resident_bytes=NOT_RECORDED conservative_peak_bytes=NOT_RECORDED sampling_miss_bytes=NOT_RECORDED failure_code={} failure={}\n",
            method.as_str(), EIGHT_THREAD_COUNT, reason_code, reason,
        ));
        output.push_str(&format!(
            "# reduced_candidate method={} numerical_survivor=false reusable_factors=false deterministic=false thread_stable=false one_vs_eight_maximum_difference_V=NOT_RECORDED selection_eligible=false median_peak_memory_bytes=NOT_RECORDED median_factor_plus_solve_seconds=NOT_RECORDED\n",
            method.as_str(),
        ));
    }
    output.push_str(&format!(
        "# benchmark_run method={} threads={} repetition=0 verdict=NOT_RUN timed_out=NOT_RUN memory_limit_exceeded=NOT_RUN termination_signal=NOT_RUN nonzero_exit=NOT_RUN timing_malformed=NOT_RUN sampled_group_peak_bytes=NOT_RECORDED time_l_peak_resident_bytes=NOT_RECORDED conservative_peak_bytes=NOT_RECORDED sampling_miss_bytes=NOT_RECORDED failure_code={} failure={}\n",
        BenchmarkMethod::FullMna.as_str(), FIXED_THREAD_COUNT, reason_code, reason,
    ));
    output.push_str(&format!(
        "# full_mna_non_gating worst_grid_drop_difference_V=NOT_RECORDED maximum_grid_vector_difference_V=NOT_RECORDED reduced_limit_V={VOLTAGE_AGREEMENT_LIMIT_VOLTS:.9e} verdict=NOT_RUN reason_code={} reason={}\n",
        reason_code, reason,
    ));
    output.push_str(&format!(
        "# benchmark_selection selected_backend=none binding_method=faer-cholesky failure_codes={} failure_reasons={}\n",
        reason_code, reason,
    ));
    output
}

#[test]
fn literal_fixture_c_identities_are_complete_without_docker() {
    let root = repository_root();
    assert_eq!(
        sha256_file(&root.join(REFERENCE_PATH)).expect("frozen reference must be readable"),
        REFERENCE_SHA256
    );
    assert_eq!(
        sha256_file(&root.join(FROZEN_ANALYSIS_PATH)).expect("frozen analysis must be readable"),
        ANALYSIS_SHA256
    );
    for expected_hash in [
        REFERENCE_SHA256,
        ANALYSIS_SHA256,
        CPU_DEF_SHA256,
        TECH_LEF_SHA256,
        CELL_LEF_SHA256,
        LIBERTY_SHA256,
        SET_RC_SHA256,
    ] {
        assert!(
            expected_hash.len() == 64 && expected_hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "fixture-C hashes must be complete SHA-256 literals"
        );
    }
    assert_eq!(ORFS_DIGEST.len(), "sha256:".len() + 64);
    assert!(ORFS_DIGEST.starts_with("sha256:"));
    assert!(
        ORFS_DIGEST["sha256:".len()..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit()),
        "ORFS image digest must contain a complete hexadecimal SHA-256"
    );
    assert_eq!(OPENROAD_COMMIT.len(), 10);
    assert!(ORFS_IMAGE.ends_with(":latest"));
}

#[test]
fn benchmark_selection_uses_fixed_priority_for_exact_memory_and_time_ties() {
    let winner = select_backend(&[
        SelectionInput::eligible(BenchmarkMethod::FaerLu, 1_000, 2.0),
        SelectionInput::eligible(BenchmarkMethod::FaerCholesky, 1_000, 2.0),
    ])
    .expect("an eligible candidate exists");

    assert_eq!(winner, BenchmarkMethod::FaerCholesky);
}

#[test]
fn benchmark_selection_uses_the_retained_faer_lu_speed_exception() {
    let winner = select_backend(&[
        SelectionInput::eligible(BenchmarkMethod::FaerCholesky, 100, 100.0),
        SelectionInput::eligible(BenchmarkMethod::FaerLu, 120, 40.0),
    ])
    .expect("an eligible candidate exists");

    assert_eq!(
        winner,
        BenchmarkMethod::FaerLu,
        "the retained faer-LU candidate can win on the frozen speed exception"
    );
}

#[test]
fn benchmark_selection_includes_exact_speed_exception_boundaries() {
    let winner = select_backend(&[
        SelectionInput::eligible(BenchmarkMethod::FaerCholesky, 100, 10.0),
        SelectionInput::eligible(BenchmarkMethod::FaerLu, 125, 5.0),
    ])
    .expect("an eligible candidate exists");

    assert_eq!(
        winner,
        BenchmarkMethod::FaerLu,
        "half the time and 1.25 times the memory are inclusive speed-exception bounds"
    );

    let no_exception = select_backend(&[
        SelectionInput::eligible(BenchmarkMethod::FaerCholesky, 100, 10.0),
        SelectionInput::eligible(BenchmarkMethod::FaerLu, 126, 5.0),
    ])
    .expect("the low-memory candidate remains eligible");
    assert_eq!(no_exception, BenchmarkMethod::FaerCholesky);
}

#[test]
fn benchmark_selection_rejects_when_no_reduced_candidate_is_eligible() {
    let result = select_backend(&[
        SelectionInput::ineligible(BenchmarkMethod::FaerCholesky),
        SelectionInput::ineligible(BenchmarkMethod::FaerLu),
        SelectionInput::eligible(BenchmarkMethod::FullMna, 1, 0.0),
    ]);

    assert!(
        result.is_err(),
        "the baseline is never a selection candidate"
    );
}

#[test]
fn benchmark_selection_excludes_a_nondeterministic_reduced_candidate() {
    let winner = select_backend(&[
        SelectionInput::ineligible(BenchmarkMethod::FaerCholesky),
        SelectionInput::eligible(BenchmarkMethod::FaerLu, 200, 10.0),
    ])
    .expect("a deterministic reduced alternative remains");

    assert_eq!(winner, BenchmarkMethod::FaerLu);
}

#[test]
fn one_thread_voltage_hashes_require_all_three_runs_to_match() {
    assert!(one_thread_hashes_match(&[
        "a".to_owned(),
        "a".to_owned(),
        "a".to_owned(),
    ]));
    assert!(
        !one_thread_hashes_match(&["a".to_owned(), "b".to_owned(), "a".to_owned()]),
        "a nondeterministic candidate cannot become selection-eligible"
    );
}

#[test]
fn binding_gate_result_is_unavailable_until_three_cholesky_hashes_match() {
    let mismatched = vec![
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 0, "a"),
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 1, "b"),
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 2, "a"),
    ];
    assert!(
        binding_cholesky_after_hash_gate(&mismatched).is_err(),
        "the first process result cannot be reconstructed or compared before all hashes match"
    );

    let matched = vec![
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 0, "a"),
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 1, "a"),
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 2, "a"),
    ];
    assert_eq!(
        binding_cholesky_after_hash_gate(&matched)
            .expect("the three matching runs release the binding result")
            .repetition,
        0,
        "the first one-thread Cholesky process is the binding execution"
    );
}

#[test]
fn benchmark_details_keep_no_winner_and_resource_failures_visible() {
    let mut resource_failure =
        completed_candidate_for_test(BenchmarkMethod::FaerCholesky, FIXED_THREAD_COUNT, 0, "a");
    resource_failure.completed = false;
    resource_failure.failure = Some("resource failure: timeout after 120 seconds".to_owned());
    resource_failure.metrics = None;
    resource_failure.voltages = None;
    resource_failure.voltage_hash = None;
    resource_failure.process.timed_out = true;

    let assessment = ReducedCandidateAssessment {
        method: BenchmarkMethod::FaerCholesky,
        one_thread_runs: vec![
            resource_failure.clone(),
            CandidateRun {
                repetition: 1,
                ..resource_failure.clone()
            },
            CandidateRun {
                repetition: 2,
                ..resource_failure.clone()
            },
        ],
        eight_thread_run: CandidateRun {
            threads: EIGHT_THREAD_COUNT,
            repetition: 0,
            ..resource_failure.clone()
        },
        numerical_survivor: false,
        reusable_factors: false,
        deterministic: false,
        thread_stable: false,
        one_vs_eight_maximum_difference_volts: None,
        median_memory_bytes: None,
        median_factor_plus_solve_seconds: None,
        selection_eligible: false,
    };
    let mut full_mna = completed_candidate_for_test(BenchmarkMethod::FullMna, 1, 0, "baseline");
    full_mna.completed = false;
    full_mna.failure =
        Some("resource failure: no conservative memory peak was measured".to_owned());
    full_mna.metrics = None;
    full_mna.voltages = None;
    full_mna.voltage_hash = None;

    let details = render_benchmark_harness_details(&FixtureCBenchmarkHarness {
        binding: None,
        selected_backend: None,
        failure_reasons: vec![
            "backend selection has no winner: no reduced candidate is selection-eligible"
                .to_owned(),
        ],
        reduced: vec![assessment],
        full_mna,
        cross_method_records: Vec::new(),
        full_mna_diagnostics: None,
        full_mna_diagnostic_error: Some("binding faer-Cholesky result is unavailable".to_owned()),
    });

    assert!(details.contains("selected_backend=none"));
    assert!(details.contains("verdict=FAILURE"));
    assert!(details.contains("failure_code=RESOURCE_FAILURE"));
    assert!(details.contains("timeout after 120 seconds"));
    assert!(details.contains("backend selection has no winner"));
}

#[test]
fn unavailable_benchmark_detail_lists_every_not_run_candidate_and_no_winner() {
    let details = render_unstarted_benchmark_details("release benchmark build failed");

    assert_eq!(
        details.matches("# benchmark_run method=").count(),
        9,
        "the full-MNA baseline plus both retained faer candidate schedules remain visible"
    );
    assert!(details.contains("verdict=NOT_RUN"));
    assert!(
        !details.contains("sprs-ldl"),
        "the removed backend must not reappear in new harness output"
    );
    assert!(details.contains("selected_backend=none"));
    assert!(details.contains("failure_code=UNCLASSIFIED_FAILURE"));
    assert!(details.contains("release benchmark build failed"));
}

#[test]
fn one_vs_eight_thread_check_includes_the_exact_one_microvolt_limit_and_rejects_its_successor() {
    assert!(
        one_vs_eight_threads_passes(VOLTAGE_AGREEMENT_LIMIT_VOLTS),
        "the frozen threshold itself is inclusive"
    );
    let immediately_above_limit = f64::from_bits(
        VOLTAGE_AGREEMENT_LIMIT_VOLTS
            .to_bits()
            .checked_add(1)
            .expect("the positive threshold has a next representable value"),
    );
    assert!(
        !one_vs_eight_threads_passes(immediately_above_limit),
        "the very next representable value above the frozen threshold must fail"
    );
}

#[test]
fn reduced_assessment_uses_only_three_one_thread_runs_for_selection_medians() {
    let mut one_thread_runs = vec![
        completed_candidate_for_test(BenchmarkMethod::FaerLu, 1, 0, "stable"),
        completed_candidate_for_test(BenchmarkMethod::FaerLu, 1, 1, "stable"),
        completed_candidate_for_test(BenchmarkMethod::FaerLu, 1, 2, "stable"),
    ];
    for (run, (peak_bytes, factor_plus_solve)) in
        one_thread_runs
            .iter_mut()
            .zip([(300_u64, 4.0_f64), (100, 2.0), (200, 3.0)])
    {
        run.process.conservative_peak.peak_bytes = Some(peak_bytes);
        let metrics = run
            .metrics
            .as_mut()
            .expect("completed test run has metrics");
        metrics.symbolic_analysis_seconds = factor_plus_solve;
        metrics.numeric_factorization_seconds = 0.0;
        metrics.solve_seconds = 0.0;
        metrics.binding_combined_factor_seconds = factor_plus_solve;
    }
    let mut eight_thread_run =
        completed_candidate_for_test(BenchmarkMethod::FaerLu, 8, 0, "different-hash-is-allowed");
    eight_thread_run.process.conservative_peak.peak_bytes = Some(1);
    let eight_metrics = eight_thread_run
        .metrics
        .as_mut()
        .expect("completed test run has metrics");
    eight_metrics.symbolic_analysis_seconds = 0.1;
    eight_metrics.numeric_factorization_seconds = 0.0;
    eight_metrics.solve_seconds = 0.0;
    eight_metrics.binding_combined_factor_seconds = 0.1;

    let assessment =
        assess_reduced_candidate(BenchmarkMethod::FaerLu, one_thread_runs, eight_thread_run)
            .expect("well-identified repetitions assess");
    assert_eq!(assessment.median_memory_bytes, Some(200));
    assert_eq!(assessment.median_factor_plus_solve_seconds, Some(3.0));
    assert!(
        assessment.deterministic,
        "only one-thread hashes govern determinism"
    );
    assert!(assessment.thread_stable);
    assert!(assessment.selection_eligible);
}

#[test]
fn grid_cross_method_check_rejects_a_scalar_outlier() {
    let pdn = parse_openroad_spice(
        "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
         Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=1\n\
         .END\n",
    )
    .expect("small grid parses");
    let binding = vec![0.0, 1.8, 1.7];
    let outlier = vec![0.0, 1.8, 1.699_998_999];

    assert!(
        grid_cross_method_check(&pdn, &binding, &outlier).is_err(),
        "a reduced numerical survivor outside the scalar limit rejects the whole run"
    );
}

#[test]
fn cross_method_check_covers_the_two_retained_faer_survivors() {
    let pdn = parse_openroad_spice(
        "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
         Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=1\n\
         .END\n",
    )
    .expect("small grid parses");
    let mut binding = completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 0, "a");
    let mut diagnostic = completed_candidate_for_test(BenchmarkMethod::FaerLu, 1, 0, "b");
    binding.voltages = Some(vec![0.0, 1.8, 1.7]);
    diagnostic.voltages = Some(vec![0.0, 1.8, 1.700_000_9]);

    let records = cross_check_all_reduced_survivor_pairs(&pdn, &[&binding, &diagnostic])
        .expect("the two retained faer candidates agree within the frozen scalar limit");
    assert_eq!(records.len(), 1);
    assert!(grid_cross_method_check(
        &pdn,
        binding.voltages.as_ref().expect("binding has voltages"),
        diagnostic
            .voltages
            .as_ref()
            .expect("diagnostic survivor has voltages"),
    )
    .is_ok());
}

#[test]
fn reconstructed_binding_result_requires_complete_unique_finite_stable_records() {
    let pdn = parse_openroad_spice(
        "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
         Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=0.5\n\
         Iload Node_met5_10_0 0 DC 0.1\n\
         .END\n",
    )
    .expect("small PDN parses");
    let metrics = benchmark_metrics_text();
    let voltages = "0\t0000000000000000\nBPinNode_met5_0_0\t3ffccccccccccccd\nNode_met5_10_0\t3ffc000000000000\n";

    let reconstructed = reconstruct_reduced_result(
        &pdn,
        &parse_benchmark_metrics(&metrics).expect("complete metrics parse"),
        voltages,
    )
    .expect("complete records reconstruct the binding result");
    assert_eq!(reconstructed.unknowns, 1);
    assert_eq!(reconstructed.matrix_nonzeros, 1);
    assert_eq!(reconstructed.voltages[2], 1.75);

    assert!(
        reconstruct_reduced_result(
            &pdn,
            &parse_benchmark_metrics(&metrics).expect("metrics still parse"),
            &voltages.replacen("3ffccccccccccccd", "3ffccccccccccccc", 1),
        )
        .is_err(),
        "reconstruction restores each fixed voltage with its exact f64 bits"
    );

    assert!(
        parse_benchmark_metrics(&metrics.replacen("unknowns\t1\n", "", 1)).is_err(),
        "a missing binding-result field fails closed"
    );
    assert!(
        reconstruct_reduced_result(
            &pdn,
            &parse_benchmark_metrics(&metrics).expect("metrics still parse"),
            &(voltages.to_owned() + "Node_met5_10_0\t3ffc000000000000\n"),
        )
        .is_err(),
        "duplicate stable voltages fail closed"
    );
    assert!(
        reconstruct_reduced_result(
            &pdn,
            &parse_benchmark_metrics(&metrics).expect("metrics still parse"),
            &voltages.replacen("3ffc000000000000", "7ff8000000000000", 1),
        )
        .is_err(),
        "non-finite stable voltages fail closed"
    );
}

#[test]
fn stable_voltage_parser_preserves_any_finite_hex_f64_value() {
    let pdn = parse_openroad_spice(
        "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
         Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=1\n\
         .END\n",
    )
    .expect("small PDN parses");
    let voltages = parse_stable_voltages(
        &pdn,
        "0\t0000000000000000\nBPinNode_met5_0_0\t3ffccccccccccccd\nNode_met5_10_0\tbff0000000000000\n",
    )
    .expect("the stable artifact preserves finite IEEE-754 values exactly");

    assert_eq!(voltages[2], -1.0);
}

#[test]
fn macos_time_l_parser_uses_reported_peak_resident_bytes() {
    assert_eq!(
        parse_macos_time_l_peak_resident_bytes(
            "        4096  maximum resident set size\n         0  page reclaims\n"
        )
        .expect("macOS time output parses"),
        Some(4_096)
    );
    assert!(
        parse_macos_time_l_peak_resident_bytes(
            "        4096  maximum resident set size\n        8192  maximum resident set size\n"
        )
        .is_err(),
        "duplicate timing lines are malformed rather than silently choosing one"
    );
    assert_eq!(
        parse_macos_time_l_peak_resident_bytes("child stdout without a time record\n")
            .expect("an absent record is distinguishable from a malformed one"),
        None
    );
}

#[test]
fn malformed_time_l_output_becomes_a_recorded_resource_failure() {
    let (peak, malformed) = classify_time_l_measurement(
        "4096 maximum resident set size\n8192 maximum resident set size\n",
        true,
    );
    assert_eq!(peak, None);
    assert!(
        malformed,
        "a malformed timing wrapper is a candidate resource failure, not a harness crash"
    );
}

#[test]
fn conservative_peak_uses_the_larger_of_sampling_and_time_l() {
    let peak = conservative_peak_memory_bytes(Some(10_000), Some(20_000));
    assert_eq!(peak.peak_bytes, Some(20_000));
    assert_eq!(peak.sampling_miss_bytes, Some(10_000));

    let sampled = conservative_peak_memory_bytes(Some(20_000), Some(10_000));
    assert_eq!(sampled.peak_bytes, Some(20_000));
    assert_eq!(sampled.sampling_miss_bytes, Some(10_000));
}

#[test]
fn conservative_peak_keeps_missing_and_single_source_memory_measurements_distinct() {
    let absent = conservative_peak_memory_bytes(None, None);
    assert_eq!(absent.peak_bytes, None);
    assert_eq!(absent.sampling_miss_bytes, None);

    let sampled_only = conservative_peak_memory_bytes(Some(10_000), None);
    assert_eq!(sampled_only.peak_bytes, Some(10_000));
    assert_eq!(sampled_only.sampling_miss_bytes, None);

    let time_l_only = conservative_peak_memory_bytes(None, Some(20_000));
    assert_eq!(time_l_only.peak_bytes, Some(20_000));
    assert_eq!(time_l_only.sampling_miss_bytes, None);
}

#[test]
fn failed_full_mna_row_keeps_an_absent_memory_peak_unreported() {
    let mut run = completed_candidate_for_test(BenchmarkMethod::FullMna, 1, 0, "baseline");
    run.completed = false;
    run.process.sampled_group_peak_bytes = None;
    run.process.time_l_peak_resident_bytes = None;
    run.process.conservative_peak = ConservativePeak {
        peak_bytes: None,
        sampling_miss_bytes: None,
    };
    run.process.sampling_miss_bytes = None;

    let row = benchmark_row_for_full_mna(&run);
    assert_eq!(row.verdict, "BASELINE_FAILURE_NON_GATING");
    assert_eq!(row.median_peak_memory_bytes, None);
}

#[test]
fn ps_rss_kib_conversion_and_checked_group_sum_use_bytes() {
    assert_eq!(rss_kib_to_bytes(1).expect("one KiB converts"), 1_024);
    assert_eq!(
        sum_group_rss_kib_to_bytes("10\n20\n").expect("RSS rows sum"),
        Some(30 * 1_024)
    );
    assert!(
        sum_group_rss_kib_to_bytes("18446744073709551615\n").is_err(),
        "RSS aggregation checks the KiB-to-byte conversion overflow"
    );
    assert!(
        sum_group_rss_kib_to_bytes("18446744073709551615\n1\n").is_err(),
        "RSS aggregation checks addition before unit conversion"
    );
}

#[test]
fn group_rss_rows_distinguish_no_row_from_zero_and_positive_measurements() {
    assert_eq!(
        sum_group_rss_kib_to_bytes("").expect("an empty ps result is not an RSS measurement"),
        None
    );
    assert_eq!(
        sum_group_rss_kib_to_bytes("0\n").expect("a zero RSS row is a real measurement"),
        Some(0)
    );
    assert_eq!(
        sum_group_rss_kib_to_bytes("10\n20\n").expect("positive RSS rows sum in bytes"),
        Some(30 * 1_024)
    );
}

#[test]
fn completed_run_memory_boundary_is_inclusive_at_24_gib() {
    let limit = MEMORY_LIMIT_BYTES;
    assert!(completed_run_peak_is_within_limit(Some(limit)));
    assert!(
        !completed_run_peak_is_within_limit(Some(limit + 1)),
        "a completed process over the limit is still a resource failure"
    );
    assert!(completed_run_peak_is_within_limit(Some(limit - 1)));
    assert!(
        !completed_run_peak_is_within_limit(None),
        "an incomplete memory measurement cannot pass the completed-run limit check"
    );
}

#[test]
fn process_monitor_records_a_child_termination_signal() {
    let measurement = run_monitored_process_group(
        Command::new("/bin/sh"),
        &["-c", "kill -TERM $$"],
        ProcessLimits {
            poll_interval: Duration::from_millis(10),
            timeout: Duration::from_secs(1),
            cleanup_timeout: Duration::from_secs(1),
            memory_limit_bytes: MEMORY_LIMIT_BYTES,
        },
        false,
    )
    .expect("the signaled child process is observed");
    assert_eq!(measurement.termination_signal.as_deref(), Some("SIGTERM"));
    assert!(measurement.nonzero_exit);
}

#[test]
fn process_group_cleanup_kills_a_spawned_grandchild_before_the_next_candidate() {
    let directory = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-process-group-{}-{}",
        process::id(),
        TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&directory).expect("temporary process directory is new");
    let grandchild_pid = directory.join("grandchild.pid");
    let script = format!("sleep 30 & echo $! > '{}' ; wait", grandchild_pid.display());
    let measurement = run_monitored_process_group(
        Command::new("/bin/sh"),
        &["-c", script.as_str()],
        ProcessLimits {
            poll_interval: Duration::from_millis(10),
            timeout: Duration::from_millis(40),
            cleanup_timeout: Duration::from_secs(1),
            memory_limit_bytes: MEMORY_LIMIT_BYTES,
        },
        false,
    )
    .expect("the helper starts and kills its process group");
    assert_eq!(measurement.termination_signal.as_deref(), Some("SIGKILL"));
    let grandchild = fs::read_to_string(&grandchild_pid)
        .expect("helper recorded its grandchild PID")
        .trim()
        .parse::<i32>()
        .expect("grandchild PID is numeric");
    assert!(
        !process_exists(grandchild),
        "the grandchild has exited before a later candidate may start"
    );
    fs::remove_dir_all(&directory).expect("temporary process directory is removed");
}

#[test]
fn every_forced_post_spawn_monitor_error_kills_and_reaps_the_entire_group() {
    for operation in [
        ForcedPostSpawnOperation::RssPoll,
        ForcedPostSpawnOperation::ChildStatus,
        ForcedPostSpawnOperation::DirectChildWait,
        ForcedPostSpawnOperation::GroupExitWait,
        ForcedPostSpawnOperation::StderrRead,
    ] {
        let directory = std::env::temp_dir().join(format!(
            "powerscope-fixture-c-post-spawn-cleanup-{}-{}",
            process::id(),
            TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&directory).expect("temporary process directory is new");
        let direct_pid = directory.join("direct.pid");
        let grandchild_pid = directory.join("grandchild.pid");
        let ready = directory.join("ready");
        let script = format!(
            "echo $$ > '{direct}' ; sleep 30 & echo $! > '{grandchild}' ; : > '{ready}' ; wait",
            direct = direct_pid.display(),
            grandchild = grandchild_pid.display(),
            ready = ready.display(),
        );
        let error = run_monitored_process_group_with_forced_post_spawn_error(
            Command::new("/bin/sh"),
            &["-c", script.as_str()],
            ProcessLimits {
                poll_interval: Duration::from_millis(10),
                timeout: Duration::from_millis(40),
                cleanup_timeout: Duration::from_secs(1),
                memory_limit_bytes: MEMORY_LIMIT_BYTES,
            },
            operation,
            &ready,
        )
        .expect_err("the test monitor injects a post-spawn error");
        assert!(error.contains("forced post-spawn"));
        let direct = fs::read_to_string(&direct_pid)
            .expect("helper recorded its direct child PID")
            .trim()
            .parse::<i32>()
            .expect("direct child PID is numeric");
        let grandchild = fs::read_to_string(&grandchild_pid)
            .expect("helper recorded its grandchild PID")
            .trim()
            .parse::<i32>()
            .expect("grandchild PID is numeric");
        assert!(
            !process_exists(direct),
            "{operation:?}: the direct child is reaped before the error returns"
        );
        assert!(
            !process_exists(grandchild),
            "{operation:?}: the grandchild is gone before the error returns"
        );
        fs::remove_dir_all(&directory).expect("temporary process directory is removed");
    }
}

#[test]
fn wrapper_exit_with_live_descendant_times_out_then_cleans_the_whole_group() {
    let directory = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-wrapper-exit-cleanup-{}-{}",
        process::id(),
        TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&directory).expect("temporary process directory is new");
    let direct_pid = directory.join("direct.pid");
    let grandchild_pid = directory.join("grandchild.pid");
    let script = format!(
        "echo $$ > '{direct}' ; sleep 30 & echo $! > '{grandchild}' ; exit 0",
        direct = direct_pid.display(),
        grandchild = grandchild_pid.display(),
    );
    let error = run_monitored_process_group(
        Command::new("/bin/sh"),
        &["-c", script.as_str()],
        ProcessLimits {
            poll_interval: Duration::from_millis(10),
            timeout: Duration::from_secs(1),
            cleanup_timeout: Duration::from_millis(40),
            memory_limit_bytes: MEMORY_LIMIT_BYTES,
        },
        false,
    )
    .expect_err("a wrapper that leaves a live descendant is not a complete measurement");
    assert!(error.contains("did not exit"));
    let direct = fs::read_to_string(&direct_pid)
        .expect("helper recorded its direct child PID")
        .trim()
        .parse::<i32>()
        .expect("direct child PID is numeric");
    let grandchild = fs::read_to_string(&grandchild_pid)
        .expect("helper recorded its grandchild PID")
        .trim()
        .parse::<i32>()
        .expect("grandchild PID is numeric");
    assert!(!process_exists(direct), "the wrapper is gone");
    assert!(
        !process_exists(grandchild),
        "the live descendant is killed and confirmed gone before return"
    );
    fs::remove_dir_all(&directory).expect("temporary process directory is removed");
}

#[test]
fn exit_before_first_rss_sample_without_time_l_keeps_memory_unrecorded() {
    let mut monitor = ExitBeforeFirstSampleMonitor::default();
    let measurement = run_monitored_process_group_with_monitor(
        Command::new("/usr/bin/true"),
        &[],
        ProcessLimits {
            poll_interval: Duration::from_millis(1),
            timeout: Duration::from_secs(1),
            cleanup_timeout: Duration::from_secs(1),
            memory_limit_bytes: MEMORY_LIMIT_BYTES,
        },
        true,
        &mut monitor,
    )
    .expect("the real monitor completes after its first poll sees an exited group");

    assert!(
        measurement.timing_malformed,
        "the timing record is deliberately absent"
    );
    assert_eq!(measurement.sampled_group_peak_bytes, None);
    assert_eq!(measurement.time_l_peak_resident_bytes, None);
    assert_eq!(measurement.conservative_peak.peak_bytes, None);
    assert_eq!(measurement.sampling_miss_bytes, None);
}

#[test]
fn actual_zero_rss_row_remains_a_recorded_zero() {
    let sample = sum_group_rss_kib_to_bytes("0\n").expect("a real zero-valued ps RSS row parses");
    let sampled_group_peak = record_sampled_group_peak(None, sample);
    let conservative_peak = conservative_peak_memory_bytes(sampled_group_peak, None);

    assert_eq!(sample, Some(0));
    assert_eq!(sampled_group_peak, Some(0));
    assert_eq!(conservative_peak.peak_bytes, Some(0));
    assert_eq!(conservative_peak.sampling_miss_bytes, None);
}

#[test]
fn actual_positive_rss_rows_remain_recorded_in_bytes() {
    let sample = sum_group_rss_kib_to_bytes("7\n11\n")
        .expect("two positive RSS rows sum in the real parser");
    let sampled_group_peak = record_sampled_group_peak(None, sample);

    assert_eq!(sample, Some(18 * 1_024));
    assert_eq!(sampled_group_peak, Some(18 * 1_024));
}

#[test]
fn nonexistent_process_group_is_confirmed_gone_when_kill_reports_esrch() {
    assert!(
        process_group_is_gone(i32::MAX)
            .expect("an impossible process group is a clean absent-group probe"),
        "ESRCH is the successful terminal state for the group-exit confirmation"
    );
}

#[test]
fn parent_candidate_hashes_only_the_stable_voltage_file() {
    let directory = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-candidate-{}-{}",
        process::id(),
        TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&directory).expect("temporary candidate directory is new");
    let input = directory.join("network.sp");
    fs::write(
        &input,
        "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
         Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=0.5\n\
         Iload Node_met5_10_0 0 DC 0.1\n\
         .END\n",
    )
    .expect("small candidate input is written");
    let run = run_fixture_c_candidate(
        Path::new(env!("CARGO_BIN_EXE_fixture_c_bench")),
        &input,
        BenchmarkMethod::FaerCholesky,
        1,
        0,
        &directory,
    )
    .expect("parent harness executes one candidate");
    assert!(run.completed, "the small candidate completes under time -l");
    let metrics = run
        .metrics
        .as_ref()
        .expect("completed child exposes parsed metrics to the parent");
    assert_eq!(metrics.max_matrix_row_width, 1);
    assert!(
        (metrics.source_current_amps - 0.1).abs() <= 1e-12,
        "the parent receives the child-only supply-current diagnostic"
    );
    assert!(
        metrics.current_balance_amps.abs() <= 1e-12,
        "the parent keeps current balance in amperes"
    );
    assert!((metrics.source_power_watts - 0.18).abs() <= 1e-12);
    assert!((metrics.signed_sink_power_watts - 0.175).abs() <= 1e-12);
    assert!((metrics.resistor_loss_watts - 0.005).abs() <= 1e-12);
    assert!(
        metrics.power_balance_watts.abs() <= 1e-12,
        "the parent receives a true watt balance"
    );
    let stable_voltages = fs::read_to_string(&run.voltages_path).expect("stable voltages exist");
    let expected_hash = stable_voltage_sha256(&stable_voltages);
    assert_eq!(
        run.voltage_hash.as_deref(),
        Some(expected_hash.as_str()),
        "the parent hashes the voltage file and nothing else"
    );
    let changed_metrics = fs::read_to_string(&run.metrics_path)
        .expect("metrics exist")
        .replace("unknowns\t1", "unknowns\t9");
    fs::write(&run.metrics_path, &changed_metrics)
        .expect("the test changes only the non-hash metrics artifact");
    assert_eq!(
        run.voltage_hash.as_deref(),
        Some(expected_hash.as_str()),
        "metrics changes cannot change the already computed voltage-file hash"
    );
    assert!(
        fs::read_to_string(&run.voltages_path)
            .map(|text| stable_voltage_sha256(&text) == expected_hash)
            .unwrap_or(false),
        "the test changes only the non-hash artifact"
    );
    fs::remove_dir_all(&directory).expect("temporary candidate directory is removed");
}

#[test]
fn parent_candidate_marks_missing_machine_output_as_a_failure() {
    let directory = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-missing-output-{}-{}",
        process::id(),
        TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&directory).expect("temporary candidate directory is new");
    let input = directory.join("network.sp");
    fs::write(&input, ".END\n").expect("minimal input is written");

    let run = run_fixture_c_candidate(
        Path::new("/usr/bin/true"),
        &input,
        BenchmarkMethod::FaerCholesky,
        1,
        0,
        &directory,
    )
    .expect("the timing wrapper itself runs");
    assert!(
        !run.completed,
        "missing metrics and voltage artifacts fail closed"
    );
    assert!(
        run.failure
            .as_deref()
            .is_some_and(|failure| failure.contains("malformed candidate output")),
        "missing artifacts are a recorded candidate failure"
    );
    fs::remove_dir_all(&directory).expect("temporary candidate directory is removed");
}

#[test]
fn small_fixture_harness_runs_separate_release_candidates_without_docker() {
    let directory = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-harness-{}-{}",
        process::id(),
        TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&directory).expect("temporary harness directory is new");
    let input = directory.join("network.sp");
    let input_text = "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
                      Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=0.5\n\
                      Iload Node_met5_10_0 0 DC 0.1\n\
                      .END\n";
    fs::write(&input, input_text).expect("small benchmark input is written");
    let pdn = parse_openroad_spice(input_text).expect("small benchmark PDN parses");

    let harness = run_fixture_c_backend_benchmark(&repository_root(), &pdn, &input, &directory)
        .expect("the release parent harness passes its own checked small network");
    assert_eq!(
        harness
            .binding
            .as_ref()
            .expect("small binding candidate survives")
            .voltages[2],
        1.75
    );
    assert!(
        harness.failure_reasons.is_empty(),
        "the small benchmark has a recorded winner and no gate-blocking benchmark failure"
    );
    assert!(
        harness
            .reduced
            .iter()
            .find(|assessment| assessment.method == BenchmarkMethod::FaerCholesky)
            .is_some_and(|assessment| assessment.selection_eligible),
        "the binding candidate completes all prewritten determinism and thread checks"
    );
    assert!(
        harness
            .reduced
            .iter()
            .find(|assessment| assessment.method == BenchmarkMethod::FaerLu)
            .is_some_and(|assessment| assessment.numerical_survivor),
        "the mandatory independent faer-LU diagnostic is a numerical survivor"
    );
    let details = render_benchmark_harness_details(&harness);
    assert!(details.contains("# full_mna_non_gating"));
    assert!(details.contains("reduced_limit_V=1.000000000e-6"));
    assert!(details.contains("# benchmark_selection selected_backend="));
    fs::remove_dir_all(&directory).expect("temporary harness directory is removed");
}

#[test]
fn fixture_c_static_gate_has_the_approved_ignored_cargo_filter_name() {
    const SOURCE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixture_c_openroad.rs"
    ));

    let approved_name = ["fixture_c_static_", "gate"].concat();
    let approved_ignored_test = format!(
        r#"#[test]
#[ignore = "requires frozen OpenROAD fixture C"]
fn {approved_name}()"#
    );
    assert_eq!(
        SOURCE.matches(approved_ignored_test.as_str()).count(),
        1,
        "the ignored fixture-C static gate must use the exact approved Cargo filter name"
    );

    let obsolete_name = [
        "fixture_c_static_export_is_complete_",
        "and_workaround_is_inert",
    ]
    .concat();
    assert!(
        !SOURCE.contains(&format!("fn {obsolete_name}()")),
        "the obsolete fixture-C static gate symbol must not remain"
    );
}

#[test]
#[ignore = "requires frozen OpenROAD fixture C"]
fn fixture_c_static_gate() {
    let root = repository_root();
    let paths = match FixtureCOutputPaths::from_environment() {
        Ok(paths) => paths,
        Err(error) => panic!("fixture-C output configuration is invalid: {error}"),
    };
    if let Err(error) = prepare_fixture_c_output_paths(&root, &paths) {
        // An occupied evidence target cannot be overwritten to record this
        // configuration failure. The preflight therefore stops before any
        // Docker/OpenROAD work rather than risking the existing evidence.
        panic!("fixture-C output preflight failed before external work: {error}");
    }

    let mut state = FixtureCEvidenceState::new(&paths, "NOT_RECORDED");
    state.mark_passed(FixtureCPhase::OutputPreflight);
    match run_fixture_c_static_gate_pipeline(&root, &mut state) {
        Ok(evidence) => {
            if let Err(error) =
                write_new_evidence_atomically(&paths.evidence_target(&root), |file| {
                    file.write_all(evidence.as_bytes())
                })
            {
                panic!("could not write fixture-C PASS evidence atomically: {error}");
            }
        }
        Err(failure) => {
            if let Err(error) = record_fixture_c_failure(
                &root,
                &mut state,
                failure.phase,
                &failure.reason,
                failure.rendered_report.as_deref(),
            ) {
                panic!("could not persist fixture-C failure evidence: {error}");
            }
            panic!(
                "fixture-C static gate failed in {} after writing failure evidence: {}",
                failure.phase.as_str(),
                failure.reason
            );
        }
    }
}

fn binding_metrics_for_harness(
    harness: &FixtureCBenchmarkHarness,
) -> Result<(&ReducedDcResult, &BenchmarkMetrics), String> {
    let binding = harness
        .binding
        .as_ref()
        .ok_or_else(|| "binding faer-Cholesky result is unavailable".to_owned())?;
    let metrics = harness
        .reduced
        .iter()
        .find(|assessment| assessment.method == BenchmarkMethod::FaerCholesky)
        .and_then(|assessment| assessment.one_thread_runs.first())
        .and_then(|run| run.metrics.as_ref())
        .ok_or_else(|| "binding faer-Cholesky metrics are unavailable".to_owned())?;
    if metrics.max_matrix_row_width == 0 {
        return Err("binding faer-Cholesky reported a zero matrix row width".to_owned());
    }
    Ok((binding, metrics))
}

fn run_fixture_c_static_gate_pipeline(
    root: &Path,
    state: &mut FixtureCEvidenceState,
) -> Result<String, FixtureCRunFailure> {
    state.measured_commit_sha = measured_commit_sha(root)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::HostIdentity, error))?;
    verify_measurement_checkout_is_clean(root)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::HostIdentity, error))?;
    state.input_hashes = verify_host_input_hashes(root)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::HostIdentity, error))?;
    state.mark_passed(FixtureCPhase::HostIdentity);

    let container_digest = verify_container_digest()
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ContainerIdentity, error))?;
    state.container_identity = Some(container_digest.clone());
    let container_hashes = verify_container_input_hashes()
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ContainerIdentity, error))?;
    state.input_hashes.extend(container_hashes);
    state.mark_passed(FixtureCPhase::ContainerIdentity);

    let openroad_version = verify_openroad_commit(root)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::OpenroadIdentity, error))?;
    state
        .tool_identities
        .insert("openroad_commit".to_owned(), openroad_version.clone());
    state.tool_identities.insert(
        "benchmark_binary".to_owned(),
        "fixture_c_bench_release".to_owned(),
    );
    state.mark_passed(FixtureCPhase::OpenroadIdentity);

    let raw_output_dir = state.paths.raw_target(root);
    let export = run_fixture_c_export(root, &raw_output_dir)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Export, error))?;
    state.mark_passed(FixtureCPhase::Export);

    let baseline_csv_path = export.output_dir.join("pdnsim-baseline.csv");
    let workaround_csv_path = export.output_dir.join("pdnsim-export.csv");
    let spice_path = export.output_dir.join("pdn.sp");
    let baseline_csv = fs::read(&baseline_csv_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("could not read PDNSim baseline CSV: {error}"),
        )
    })?;
    let baseline_hash = sha256_file(&baseline_csv_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("could not hash exported pdnsim_baseline_csv: {error}"),
        )
    })?;
    state
        .output_hashes
        .insert("pdnsim_baseline_csv".to_owned(), baseline_hash);
    let workaround_csv = fs::read(&workaround_csv_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("could not read PDNSim workaround CSV: {error}"),
        )
    })?;
    let workaround_hash = sha256_file(&workaround_csv_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("could not hash exported pdnsim_export_csv: {error}"),
        )
    })?;
    state
        .output_hashes
        .insert("pdnsim_export_csv".to_owned(), workaround_hash);
    let spice_hash = sha256_file(&spice_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("could not hash exported pdn_spice: {error}"),
        )
    })?;
    state
        .output_hashes
        .insert("pdn_spice".to_owned(), spice_hash);
    if baseline_csv != workaround_csv {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            "the zero-power workaround changed the PDNSim CSV",
        ));
    }
    let workaround_csv_text = std::str::from_utf8(&workaround_csv).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("PDNSim workaround CSV is not UTF-8: {error}"),
        )
    })?;
    let baseline_summary = parse_pdn_sim_summary(
        &marked_pdn_sim_region(
            &export.stdout,
            "FIXTURE_C_PDNSIM_BASELINE_BEGIN=1",
            "FIXTURE_C_PDNSIM_BASELINE_END=1",
        )
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?,
    )
    .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    let workaround_summary = parse_pdn_sim_summary(
        &marked_pdn_sim_region(
            &export.stdout,
            "FIXTURE_C_PDNSIM_EXPORT_BEGIN=1",
            "FIXTURE_C_PDNSIM_EXPORT_END=1",
        )
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?,
    )
    .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if baseline_summary != workaround_summary {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            "the zero-power workaround changed the PDNSim displayed summary",
        ));
    }
    let expected_worst_drop =
        canonical_decimal(Decimal::from_token("1.20e-3").map_err(|error| {
            FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error.to_string())
        })?)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if baseline_summary.worstcase_drop_volts != expected_worst_drop {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            "fresh PDNSim worst drop differs from the frozen 1.20e-3 V value",
        ));
    }
    let dbu_per_micron = parse_tagged_u32(&export.stdout, "FIXTURE_C_DBU_PER_MICRON")
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if dbu_per_micron != 1_000 {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("fixture-C DBU-per-micron must be 1000, got {dbu_per_micron}"),
        ));
    }
    let matched_count = parse_tagged_usize(&export.stdout, "FIXTURE_C_MATCHED_PHYSICAL_CELL_COUNT")
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if matched_count == 0 {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            "exporter matched no physical filler or tap cells",
        ));
    }
    let matched_masters = tagged_values(&export.stdout, "FIXTURE_C_MATCHED_MASTER")
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if matched_masters.is_empty() {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            "exporter named no matched physical-cell masters",
        ));
    }
    let analysis_corner = tagged_value(&export.stdout, "FIXTURE_C_ANALYSIS_CORNER")
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if analysis_corner != "default" {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("fixture-C analysis corner must be default, got {analysis_corner}"),
        ));
    }
    let export_complete = tagged_value(&export.stdout, "FIXTURE_C_EXPORT_COMPLETE")
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::ExportValidation, error))?;
    if export_complete != "1" {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::ExportValidation,
            format!("fixture-C exporter completion marker must be 1, got {export_complete}"),
        ));
    }
    state.mark_passed(FixtureCPhase::ExportValidation);

    let spice_text = fs::read_to_string(&spice_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::Parse,
            format!("could not read exported PDN SPICE: {error}"),
        )
    })?;
    let mut pdn = parse_openroad_spice(&spice_text)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Parse, error.to_string()))?;
    pdn.attach_dbu_per_micron(dbu_per_micron)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Parse, error.to_string()))?;
    validate_exported_network(&pdn)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Parse, error))?;
    state.mark_passed(FixtureCPhase::Parse);

    let benchmark =
        match run_fixture_c_backend_benchmark(root, &pdn, &spice_path, &export.output_dir) {
            Ok(benchmark) => benchmark,
            Err(error) => {
                state.benchmark_details = Some(render_unstarted_benchmark_details(&error));
                state.winner = FixtureCWinner::NoWinner;
                return Err(FixtureCRunFailure::at(FixtureCPhase::Benchmark, error));
            }
        };
    state.benchmark_details = Some(render_benchmark_harness_details(&benchmark));
    state.winner = FixtureCWinner::from_selected_backend(benchmark.selected_backend);
    if !benchmark.failure_reasons.is_empty() {
        return Err(FixtureCRunFailure::at(
            FixtureCPhase::Benchmark,
            benchmark.failure_reasons.join("; "),
        ));
    }
    let (binding, binding_metrics) = binding_metrics_for_harness(&benchmark)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Benchmark, error))?;
    state.mark_passed(FixtureCPhase::Benchmark);

    let manifest = render_export_manifest(ManifestFacts {
        input_hashes: &state.input_hashes,
        output_hashes: &state.output_hashes,
        openroad_version: &openroad_version,
        container_digest: &container_digest,
        analysis_corner: &analysis_corner,
        dbu_per_micron,
        matched_count,
        matched_masters: &matched_masters,
        baseline_summary: &baseline_summary,
        workaround_summary: &workaround_summary,
        pdn: &pdn,
        max_assembled_row_width: binding_metrics.max_matrix_row_width,
        binding_metrics,
    })
    .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Manifest, error))?;
    let manifest_path = export.output_dir.join("export-manifest.txt");
    write_new_evidence_atomically(&manifest_path, |file| file.write_all(manifest.as_bytes()))
        .map_err(|error| {
            FixtureCRunFailure::at(
                FixtureCPhase::Manifest,
                format!("could not write export manifest atomically: {error}"),
            )
        })?;
    let manifest_text = fs::read_to_string(&manifest_path).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::Manifest,
            format!("could not reread export manifest: {error}"),
        )
    })?;
    state.manifest_fields = parse_complete_manifest_fields(&manifest_text)
        .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Manifest, error))?;
    state.mark_passed(FixtureCPhase::Manifest);

    let frozen_reference = fs::read_to_string(root.join(REFERENCE_PATH)).map_err(|error| {
        FixtureCRunFailure::at(
            FixtureCPhase::Comparison,
            format!("could not read frozen fixture-C reference: {error}"),
        )
    })?;
    let report = compare_fixture_c_with_monitored_diagnostics(
        &pdn,
        binding,
        ReducedDcMonitoredDiagnostics {
            max_matrix_row_width: binding_metrics.max_matrix_row_width,
            max_abs_residual: binding_metrics.max_abs_residual,
            componentwise_backward_error: binding_metrics.componentwise_backward_error,
            max_abs_error_estimate: binding_metrics.max_abs_error_estimate,
            source_current_amps: binding_metrics.source_current_amps,
            current_balance_amps: binding_metrics.current_balance_amps,
            source_power_watts: binding_metrics.source_power_watts,
            signed_sink_power_watts: binding_metrics.signed_sink_power_watts,
            resistor_loss_watts: binding_metrics.resistor_loss_watts,
            power_balance_watts: binding_metrics.power_balance_watts,
        },
        workaround_csv_text,
        &frozen_reference,
    )
    .map_err(|error| FixtureCRunFailure::at(FixtureCPhase::Comparison, error.to_string()))?
    .with_provenance(FixtureCReportProvenance {
        measured_commit_sha: Some(state.measured_commit_sha.clone()),
        input_hashes: state.input_hashes.clone(),
        tool_identities: state.tool_identities.clone(),
        container_identity: state.container_identity.clone(),
        matched_physical_cell_count: Some(matched_count),
        matched_master_names: matched_masters,
        pdnsim_baseline_summary: Some(baseline_summary),
        pdnsim_export_summary: Some(workaround_summary),
        export_workaround_csvs_identical: Some(true),
        harness_telemetry: FixtureCHarnessTelemetry {
            max_matrix_row_width: Some(binding_metrics.max_matrix_row_width),
            symbolic_analysis_seconds: Some(binding_metrics.symbolic_analysis_seconds),
            numeric_factorization_seconds: Some(binding_metrics.numeric_factorization_seconds),
            source_current_amps: Some(binding_metrics.source_current_amps),
            current_balance_amps: Some(binding_metrics.current_balance_amps),
            source_power_watts: Some(binding_metrics.source_power_watts),
            signed_sink_power_watts: Some(binding_metrics.signed_sink_power_watts),
            resistor_loss_watts: Some(binding_metrics.resistor_loss_watts),
            power_balance_watts: Some(binding_metrics.power_balance_watts),
        },
        benchmark_rows: benchmark_rows(&benchmark),
    });
    state.mark_passed(FixtureCPhase::Comparison);

    let rendered_report = report.render_report();
    state.binding_gate = Some(report.gate_passes);
    if !report.gate_passes {
        return Err(FixtureCRunFailure::with_report(
            FixtureCPhase::Gate,
            "rendered binding gate exceeds the frozen 2 percent tolerance",
            rendered_report,
        ));
    }
    state.mark_passed(FixtureCPhase::Gate);
    Ok(render_fixture_c_success_evidence(state, &rendered_report))
}

#[test]
fn export_manifest_carries_current_and_watt_balance_diagnostics() {
    // Break caught: a manifest that retains the old ampere-labelled power
    // balance cannot independently show the binding solver's energy check.
    let pdn = parse_openroad_spice(
        "Rgrid Node_met5_0_0 ITermNode_met4_100_200 R=1\n\
         Rsource Node_met5_0_0 BPinNode_met5_0_0 R=1\n\
         Iload ITermNode_met4_100_200 0 DC 0.1\n\
         Vstrap BPinNode_met5_0_0 0 DC 1.8\n\
         .END\n",
    )
    .expect("compact manifest PDN parses");
    let input_hashes = INPUT_HASH_LABELS
        .iter()
        .map(|label| ((*label).to_owned(), "0".repeat(64)))
        .collect::<BTreeMap<_, _>>();
    let output_hashes = OUTPUT_HASH_LABELS
        .iter()
        .map(|label| ((*label).to_owned(), "1".repeat(64)))
        .collect::<BTreeMap<_, _>>();
    let matched_masters = BTreeSet::from(["CORE_SPACER".to_owned()]);
    let summary = PdnsimSummary {
        total_power_watts: "0.180".to_owned(),
        average_drop_volts: "0.001".to_owned(),
        worstcase_drop_volts: "0.002".to_owned(),
        percentage_drop: "0.1".to_owned(),
    };
    let metrics = parse_benchmark_metrics(&benchmark_metrics_text())
        .expect("complete compact binding metrics parse");

    let manifest = render_export_manifest(ManifestFacts {
        input_hashes: &input_hashes,
        output_hashes: &output_hashes,
        openroad_version: "OpenROAD v2.0",
        container_digest: "sha256:fixture-c-test",
        analysis_corner: "nom_tt_025C_1v80",
        dbu_per_micron: 1_000,
        matched_count: 1,
        matched_masters: &matched_masters,
        baseline_summary: &summary,
        workaround_summary: &summary,
        pdn: &pdn,
        max_assembled_row_width: metrics.max_matrix_row_width,
        binding_metrics: &metrics,
    })
    .expect("the complete manifest renders");
    let fields = parse_complete_manifest_fields(&manifest)
        .expect("the rendered manifest remains complete and machine-readable");

    for field in [
        "binding_current_balance_amps",
        "binding_source_power_watts",
        "binding_signed_sink_power_watts",
        "binding_resistor_loss_watts",
        "binding_power_balance_watts",
    ] {
        assert!(fields.contains_key(field), "manifest is missing `{field}`");
    }
    assert!(
        fields["binding_current_balance_amps"]
            .parse::<f64>()
            .expect("current balance is numeric")
            .abs()
            <= 1e-12
    );
    assert!(
        fields["binding_power_balance_watts"]
            .parse::<f64>()
            .expect("watt balance is numeric")
            .abs()
            <= 1e-12
    );
}

#[test]
fn exporter_contract() {
    let exporter = exporter_text();
    let frozen_analysis = fs::read_to_string(FROZEN_ANALYSIS_PATH)
        .unwrap_or_else(|error| panic!("could not read {FROZEN_ANALYSIS_PATH}: {error}"));

    assert!(
        exporter.contains("fixtures c_cpu analyze.tcl"),
        "exporter must source the frozen fixture-C analysis rather than copy it"
    );
    assert!(
        exporter.contains("source $frozen_analysis"),
        "exporter must source the frozen analysis through an explicit path"
    );
    for inherited_state in [
        "source $P/setRC.tcl",
        "create_clock -name core_clock -period 1.0",
        "set_power_activity -global -activity 0.5",
        "set_pdnsim_net_voltage -net VDD -voltage 1.8",
        "analyze_power_grid -net VDD -source_type STRAPS",
    ] {
        assert!(
            frozen_analysis.contains(inherited_state),
            "frozen analysis must declare `{inherited_state}`"
        );
    }
    for forbidden_override in [
        "read_lef",
        "read_def",
        "read_liberty",
        "setRC.tcl",
        "create_clock",
        "set_power_activity",
        "set_pdnsim_net_voltage",
        "-corner",
    ] {
        assert!(
            !exporter.contains(forbidden_override),
            "exporter must inherit rather than override `{forbidden_override}`"
        );
    }

    assert!(
        exporter.contains("CORE_SPACER") && exporter.contains("FILLER_*"),
        "only FILLER_* instances with CORE_SPACER masters may receive zero power"
    );
    assert!(
        exporter.contains("CORE_WELLTAP") && exporter.contains("TAP_*"),
        "only TAP_* instances with CORE_WELLTAP masters may receive zero power"
    );
    for required_guard in [
        "foreach instance [$block getInsts]",
        "if {($is_filler || $is_spacer) && !($is_filler && $is_spacer)}",
        "if {($is_tap || $is_welltap) && !($is_tap && $is_welltap)}",
        "if {$is_filler || $is_tap}",
    ] {
        assert!(
            exporter.contains(required_guard),
            "exporter must validate the exact physical-cell pair `{required_guard}`"
        );
    }
    assert_eq!(
        exporter.matches("set_pdnsim_inst_power").count(),
        1,
        "exporter must have one zero-power write site for matched physical cells"
    );
    assert!(
        exporter.contains("set_pdnsim_inst_power -inst $instance_name -power 0.0"),
        "writer workaround must set exactly 0.0 W"
    );
    assert!(
        exporter.contains("pdnsim-baseline.csv") && exporter.contains("pdnsim-export.csv"),
        "exporter must keep distinct baseline and workaround CSV outputs"
    );
    assert!(
        exporter.contains("write_pg_spice -net VDD -source_type STRAPS"),
        "exporter must write the VDD STRAPS-only SPICE network"
    );
    for required_metadata in [
        "FIXTURE_C_MATCHED_PHYSICAL_CELL_COUNT",
        "FIXTURE_C_MATCHED_MASTER",
        "FIXTURE_C_DBU_PER_MICRON",
    ] {
        assert!(
            exporter.contains(required_metadata),
            "exporter must print tagged `{required_metadata}` metadata"
        );
    }
    assert!(
        exporter.contains("$technology getDbUnitsPerMicron"),
        "exporter must obtain DBU-per-micron from the loaded OpenDB technology"
    );
    for required_output in ["pdnsim-baseline.csv", "pdnsim-export.csv", "pdn.sp"] {
        assert!(
            exporter.contains(&format!("file exists $output_dir/{required_output}")),
            "exporter must fail closed when `{required_output}` is missing"
        );
    }
}

#[test]
fn fixture_c_export_launcher_uses_one_cmd_file_and_path_safe_argv() {
    let exporter_path =
        PathBuf::from("/Users/bhrugusetlur/dev/powerscope/tools/export fixture_c.tcl");
    let output_dir = PathBuf::from(
        "/Users/bhrugusetlur/dev/powerscope/scratch/fixture-c/export {quoted};[path]",
    );
    let driver = render_fixture_c_export_driver(&exporter_path, &output_dir)
        .expect("launcher driver must render for paths containing Tcl syntax");

    assert_eq!(
        fixture_c_export_openroad_args(Path::new("scratch/fixture-c/export-driver.tcl")),
        vec![
            OsString::from("-no_init"),
            OsString::from("-exit"),
            OsString::from("scratch/fixture-c/export-driver.tcl"),
        ],
        "OpenROAD must receive exactly one command-file positional argument"
    );
    assert_eq!(
        driver.matches("set argc 1").count(),
        1,
        "the generated driver must present the exporter with one output argument"
    );
    assert!(
        driver.contains("set argv [list $powerscope_output_dir]"),
        "the output path must be passed as one Tcl list element"
    );
    assert!(
        driver.contains("source $powerscope_exporter_path"),
        "the generated driver must source the exporter"
    );
    assert!(
        driver.contains("binary format H*"),
        "paths must be encoded instead of interpolated as Tcl syntax"
    );
    assert!(
        !driver.contains(output_dir.to_str().expect("test path is UTF-8")),
        "raw output paths must not be interpolated into Tcl source"
    );
}

#[test]
fn evidence_writer_creates_only_new_files_and_cleans_temporary_files_on_failure() {
    let directory = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-evidence-{}-{}",
        process::id(),
        TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&directory).expect("temporary evidence directory must be new");

    let target = directory.join("export-manifest.txt");
    write_new_evidence_atomically(&target, |file| file.write_all(b"complete\n"))
        .expect("new evidence file must be written");
    assert_eq!(
        fs::read(&target).expect("new evidence file must be readable"),
        b"complete\n"
    );

    let existing = write_new_evidence_atomically(&target, |file| file.write_all(b"replace\n"));
    assert!(
        existing.is_err(),
        "writer must reject an existing evidence file"
    );
    assert_eq!(
        fs::read(&target).expect("existing evidence file must remain readable"),
        b"complete\n",
        "writer must never overwrite existing evidence"
    );

    let failed_target = directory.join("failed-manifest.txt");
    let failed = write_new_evidence_atomically(&failed_target, |file| -> io::Result<()> {
        file.write_all(b"partial\n")?;
        Err(io::Error::other("planned write failure"))
    });
    assert!(failed.is_err(), "writer must return the render failure");
    assert!(
        !failed_target.exists(),
        "failed evidence writes must not leave a target file"
    );
    let remaining_names: Vec<_> = fs::read_dir(&directory)
        .expect("temporary evidence directory must be readable")
        .map(|entry| {
            entry
                .expect("temporary directory entry must be readable")
                .file_name()
        })
        .collect();
    assert_eq!(
        remaining_names,
        vec![std::ffi::OsString::from("export-manifest.txt")],
        "failed evidence writes must clean up their temporary file"
    );

    fs::remove_dir_all(&directory).expect("temporary evidence directory must be removable");
}

#[test]
fn fixture_c_output_paths_honor_explicit_relative_values_without_process_environment_mutation() {
    let paths = FixtureCOutputPaths::from_values(
        Some(OsString::from("scratch/fixture-c/unit-output-paths")),
        Some(OsString::from(
            "docs/benchmarks/results/unit-output-paths.txt",
        )),
    )
    .expect("explicit relative output paths parse");

    assert_eq!(
        paths.raw_dir,
        PathBuf::from("scratch/fixture-c/unit-output-paths"),
        "the raw target is used exactly as supplied"
    );
    assert_eq!(
        paths.evidence_path,
        PathBuf::from("docs/benchmarks/results/unit-output-paths.txt"),
        "the evidence target is used exactly as supplied"
    );
    assert_eq!(paths.run_suffix, "unit-output-paths");
    assert!(
        FixtureCOutputPaths::from_values(None, Some(OsString::from("report.txt"))).is_err(),
        "both approved targets are required"
    );
    assert!(
        FixtureCOutputPaths::from_values(
            Some(OsString::from("scratch/fixture-c/final\n1")),
            Some(OsString::from("report.txt")),
        )
        .is_err(),
        "output paths that could inject a second evidence line are rejected"
    );
}

#[test]
fn fixture_c_output_preflight_rejects_existing_raw_or_evidence_target_before_external_work() {
    let root = repository_root();
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let raw_dir = PathBuf::from(format!(
        "scratch/fixture-c/output-preflight-raw-{}-{sequence}",
        process::id()
    ));
    fs::create_dir_all(root.join(&raw_dir)).expect("existing raw target is created");
    let raw_collision = FixtureCOutputPaths::from_values(
        Some(raw_dir.clone().into_os_string()),
        Some(OsString::from(format!(
            "scratch/fixture-c/output-preflight-evidence-{}-{sequence}/report.txt",
            process::id()
        ))),
    )
    .expect("collision paths parse before the filesystem preflight");
    assert!(
        prepare_fixture_c_output_paths(&root, &raw_collision).is_err(),
        "an existing raw target is rejected before the harness can launch a tool"
    );
    fs::remove_dir_all(root.join(&raw_dir)).expect("existing raw target is removed");

    let clean_raw_dir = PathBuf::from(format!(
        "scratch/fixture-c/output-preflight-clean-{}-{sequence}",
        process::id()
    ));
    let evidence_path = PathBuf::from(format!(
        "scratch/fixture-c/output-preflight-existing-{}-{sequence}/report.txt",
        process::id()
    ));
    let evidence_target = root.join(&evidence_path);
    fs::create_dir_all(
        evidence_target
            .parent()
            .expect("relative evidence path has a parent"),
    )
    .expect("existing evidence parent is created");
    fs::write(&evidence_target, b"existing evidence\n").expect("existing evidence is written");
    let evidence_collision = FixtureCOutputPaths::from_values(
        Some(clean_raw_dir.clone().into_os_string()),
        Some(evidence_path.clone().into_os_string()),
    )
    .expect("collision paths parse before the filesystem preflight");
    assert!(
        prepare_fixture_c_output_paths(&root, &evidence_collision).is_err(),
        "an existing evidence target is rejected before the raw directory is created"
    );
    assert!(
        !root.join(&clean_raw_dir).exists(),
        "the rejected evidence collision never starts raw-output preparation"
    );
    fs::remove_file(&evidence_target).expect("existing evidence is removed");
    fs::remove_dir_all(
        evidence_target
            .parent()
            .expect("relative evidence path has a parent"),
    )
    .expect("existing evidence parent is removed");
}

#[test]
fn fixture_c_output_preflight_rejects_equal_raw_and_evidence_targets() {
    let root = repository_root();
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let target = PathBuf::from(format!(
        "scratch/fixture-c/output-preflight-equal-{}-{sequence}",
        process::id()
    ));
    let paths = FixtureCOutputPaths::from_values(
        Some(target.clone().into_os_string()),
        Some(target.clone().into_os_string()),
    )
    .expect("equal workspace-relative paths parse before semantic preflight");

    assert!(
        prepare_fixture_c_output_paths(&root, &paths).is_err(),
        "the raw directory must never be the compact evidence target"
    );
    assert!(
        !root.join(&target).exists(),
        "a rejected equal target never creates raw output"
    );
}

#[test]
fn fixture_c_output_preflight_rejects_raw_target_below_evidence_target() {
    let root = repository_root();
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let evidence = PathBuf::from(format!(
        "scratch/fixture-c/output-preflight-evidence-ancestor-{}-{sequence}/report.txt",
        process::id()
    ));
    let raw = evidence.join("raw-output");
    let paths = FixtureCOutputPaths::from_values(
        Some(raw.clone().into_os_string()),
        Some(evidence.clone().into_os_string()),
    )
    .expect("nested workspace-relative paths parse before semantic preflight");

    assert!(
        prepare_fixture_c_output_paths(&root, &paths).is_err(),
        "the raw target must not be created beneath an evidence-file target"
    );
    assert!(
        !root.join(&evidence).exists(),
        "the rejected evidence target remains absent"
    );
    assert!(
        !root.join(&raw).exists(),
        "the rejected raw target remains absent"
    );
}

#[test]
fn fixture_c_output_preflight_rejects_a_symlink_parent_that_escapes_the_workspace() {
    let root = repository_root();
    fs::create_dir_all(root.join("scratch/fixture-c"))
        .expect("shared ignored fixture-C test parent is created");
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let workspace_link = root.join(format!(
        "scratch/fixture-c/output-preflight-symlink-{}-{sequence}",
        process::id()
    ));
    let external_parent = std::env::temp_dir().join(format!(
        "powerscope-fixture-c-external-parent-{}-{sequence}",
        process::id()
    ));
    fs::create_dir(&external_parent).expect("external test directory is new");
    symlink(&external_parent, &workspace_link).expect("workspace test symlink is created");

    let paths = FixtureCOutputPaths::from_values(
        Some(
            PathBuf::from("scratch/fixture-c")
                .join(workspace_link.file_name().expect("link has a file name"))
                .join("raw-output")
                .into_os_string(),
        ),
        Some(OsString::from(format!(
            "scratch/fixture-c/output-preflight-symlink-evidence-{}-{sequence}/report.txt",
            process::id()
        ))),
    )
    .expect("symlinked raw path parses before filesystem preflight");
    let escaped_raw = external_parent.join("raw-output");
    let result = prepare_fixture_c_output_paths(&root, &paths);
    let raw_was_created_outside_workspace = escaped_raw.exists();

    fs::remove_file(&workspace_link).expect("workspace symlink is removed");
    fs::remove_dir_all(&external_parent).expect("external test directory is removed");
    assert!(
        result.is_err(),
        "an existing symlink parent that resolves outside the workspace is rejected"
    );
    assert!(
        !raw_was_created_outside_workspace,
        "preflight must not create raw output through the escaped symlink"
    );
}

#[test]
fn fixture_c_output_preflight_rejects_an_in_workspace_symlink_alias_of_evidence() {
    let root = repository_root();
    fs::create_dir_all(root.join("scratch/fixture-c"))
        .expect("shared ignored fixture-C test parent is created");
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let real_directory = root.join(format!(
        "scratch/fixture-c/output-preflight-alias-real-{}-{sequence}",
        process::id()
    ));
    let alias = root.join(format!(
        "scratch/fixture-c/output-preflight-alias-link-{}-{sequence}",
        process::id()
    ));
    fs::create_dir(&real_directory).expect("real in-workspace directory is new");
    symlink(&real_directory, &alias).expect("in-workspace alias is created");

    let raw = PathBuf::from("scratch/fixture-c")
        .join(alias.file_name().expect("alias has a file name"))
        .join("report")
        .join("raw-output");
    let evidence = PathBuf::from("scratch/fixture-c")
        .join(
            real_directory
                .file_name()
                .expect("real directory has a file name"),
        )
        .join("report");
    let paths = FixtureCOutputPaths::from_values(
        Some(raw.into_os_string()),
        Some(evidence.into_os_string()),
    )
    .expect("aliased workspace-relative paths parse before filesystem preflight");
    let report_directory = real_directory.join("report");
    let raw_leaf = report_directory.join("raw-output");
    let result = prepare_fixture_c_output_paths(&root, &paths);
    let report_was_created = report_directory.exists();
    let raw_was_claimed = raw_leaf.exists();

    fs::remove_file(&alias).expect("in-workspace alias is removed");
    fs::remove_dir_all(&real_directory).expect("real in-workspace directory is removed");
    assert!(
        result.is_err(),
        "the resolved raw target must not be nested beneath the resolved evidence target"
    );
    assert!(
        !report_was_created && !raw_was_claimed,
        "the aliased collision is rejected before preflight creates or claims any leaf"
    );
}

#[test]
fn fixture_c_raw_leaf_claim_allows_only_one_competing_creator() {
    let root = repository_root();
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let parent = root.join(format!(
        "scratch/fixture-c/output-preflight-claim-{}-{sequence}",
        process::id()
    ));
    fs::create_dir(&parent).expect("new raw-output parent is created");
    let raw_target = parent.join("raw-output");

    claim_fixture_c_raw_leaf(&raw_target).expect("the first creator claims the raw leaf");
    assert!(
        claim_fixture_c_raw_leaf(&raw_target).is_err(),
        "a competing creator cannot reuse the claimed raw leaf"
    );

    fs::remove_dir_all(&parent).expect("raw-output test directory is removed");
}

#[test]
fn compact_failure_evidence_redacts_paths_identifiers_and_sessions_but_keeps_a_stable_code() {
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let paths = FixtureCOutputPaths::from_values(
        Some(OsString::from("scratch/fixture-c/redaction-compact")),
        Some(OsString::from(
            "scratch/fixture-c/redaction-compact/report.txt",
        )),
    )
    .expect("compact-redaction paths parse");
    let external_path = format!("/private/tmp/fixture-c-sensitive-{sequence}");
    let pid = 900_000 + sequence;
    let session = format!("fixture-session-{sequence}");
    let reason = format!(
        "candidate monitor failure: external path {external_path} PID={pid} PID {pid} process_group={pid} process group {pid} session_id={session}"
    );
    let mut state = FixtureCEvidenceState::new(&paths, "deadbeef");
    state.benchmark_details = Some(format!(
        "# benchmark_run method=faer-cholesky failure={reason}\n"
    ));

    let evidence =
        render_fixture_c_failure_evidence(&state, FixtureCPhase::Benchmark, &reason, None);
    assert!(
        evidence.contains("# failure_code=BENCHMARK_CANDIDATE_MONITOR_FAILURE"),
        "the stable failure category survives detail redaction"
    );
    let slash_replaced_path = external_path.trim_start_matches('/').replace('/', "_");
    let pid_text = pid.to_string();
    for sensitive in [
        external_path.as_str(),
        slash_replaced_path.as_str(),
        pid_text.as_str(),
        session.as_str(),
    ] {
        assert!(
            !evidence.contains(sensitive),
            "compact evidence redacts sensitive component `{sensitive}`"
        );
    }
    assert!(
        evidence.contains("candidate monitor failure: external path <REDACTED_PATH>"),
        "the clear reason text remains after targeted redaction"
    );
}

#[test]
fn benchmark_detail_redaction_removes_external_path_and_pid_without_token_disguise() {
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let external_path = format!("/private/tmp/fixture-c-benchmark-sensitive-{sequence}");
    let pid = 800_000 + sequence;
    let failure = format!("resource failure at {external_path}: pid={pid}");
    let mut run = completed_candidate_for_test(BenchmarkMethod::FaerCholesky, 1, 0, "a");
    run.completed = false;
    run.failure = Some(failure.clone());
    run.metrics = None;
    run.voltages = None;
    run.voltage_hash = None;
    let assessment = ReducedCandidateAssessment {
        method: BenchmarkMethod::FaerCholesky,
        one_thread_runs: vec![
            run.clone(),
            CandidateRun {
                repetition: 1,
                ..run.clone()
            },
            CandidateRun {
                repetition: 2,
                ..run.clone()
            },
        ],
        eight_thread_run: CandidateRun {
            threads: EIGHT_THREAD_COUNT,
            repetition: 0,
            ..run
        },
        numerical_survivor: false,
        reusable_factors: false,
        deterministic: false,
        thread_stable: false,
        one_vs_eight_maximum_difference_volts: None,
        median_memory_bytes: None,
        median_factor_plus_solve_seconds: None,
        selection_eligible: false,
    };
    let details = render_benchmark_harness_details(&FixtureCBenchmarkHarness {
        binding: None,
        selected_backend: None,
        failure_reasons: vec![failure.clone()],
        reduced: vec![assessment],
        full_mna: completed_candidate_for_test(BenchmarkMethod::FullMna, 1, 0, "baseline"),
        cross_method_records: Vec::new(),
        full_mna_diagnostics: None,
        full_mna_diagnostic_error: Some(failure.clone()),
    });

    assert!(
        details.contains("failure_code=RESOURCE_FAILURE"),
        "benchmark rows retain a stable failure category"
    );
    let slash_replaced_path = external_path.trim_start_matches('/').replace('/', "_");
    let pid_text = pid.to_string();
    for sensitive in [
        external_path.as_str(),
        slash_replaced_path.as_str(),
        pid_text.as_str(),
    ] {
        assert!(
            !details.contains(sensitive),
            "benchmark detail redacts sensitive component `{sensitive}`"
        );
    }
    assert!(
        details.contains("resource failure at <REDACTED_PATH>: pid=<REDACTED_ID>"),
        "benchmark detail retains a readable non-sensitive reason"
    );
}

#[test]
fn failed_scalar_gate_writes_complete_atomic_failure_evidence_before_returning_failure() {
    let root = repository_root();
    let sequence = TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let raw_dir = PathBuf::from(format!(
        "scratch/fixture-c/failure-evidence-{}-{sequence}",
        process::id()
    ));
    let evidence_path = raw_dir.join("report.txt");
    let paths = FixtureCOutputPaths::from_values(
        Some(raw_dir.clone().into_os_string()),
        Some(evidence_path.into_os_string()),
    )
    .expect("failure-evidence paths parse");
    prepare_fixture_c_output_paths(&root, &paths).expect("new output paths prepare");

    let mut state = FixtureCEvidenceState::new(&paths, "deadbeef");
    state.input_hashes.insert(
        "gate_reference".to_owned(),
        "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c".to_owned(),
    );
    state.output_hashes.insert(
        "pdn_spice".to_owned(),
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_owned(),
    );
    state
        .manifest_fields
        .insert("manifest_complete".to_owned(), "PASS".to_owned());
    state.benchmark_details = Some(
        "# benchmark_run method=faer-cholesky threads=1 repetition=0 verdict=COMPLETE failure=NONE\n\
         # benchmark_selection selected_backend=none binding_method=faer-cholesky failure_reasons=backend_selection_has_no_winner\n"
            .to_owned(),
    );
    state.mark_passed(FixtureCPhase::HostIdentity);
    let failure = finalize_rendered_fixture_c_gate(
        &root,
        &mut state,
        "# binding_gate=FAIL reference_drop_V=1.200000000e-3 powerscope_drop_V=1.250000000e-3\n",
        false,
    );
    assert!(
        failure.is_err(),
        "a rendered 2% gate failure returns nonzero"
    );

    let evidence = fs::read_to_string(root.join(&paths.evidence_path))
        .expect("the gate failure writes its evidence before returning");
    for expected in [
        "# status=FAIL",
        "# failure_phase=gate",
        "# run_suffix=failure-evidence-",
        "# measured_commit_sha=deadbeef",
        "# phase_host_identity=PASS",
        "# phase_export=NOT_RUN",
        "# phase_benchmark=NOT_RUN",
        "# phase_gate=FAIL",
        "# winner=NOT_RUN",
        "# output_hashes_pdn_spice=0123456789abcdef",
        "# manifest_manifest_complete=PASS",
        "# benchmark_selection selected_backend=none",
        "# shared_extraction_caveat=PDNSim and PowerScope share OpenROAD write_pg_spice extraction",
        "# binding_gate=FAIL",
    ] {
        assert!(
            evidence.contains(expected),
            "failure evidence includes `{expected}`"
        );
    }
    assert!(
        !evidence.contains("/Users/"),
        "failure evidence never exposes an absolute workspace path"
    );
    fs::remove_dir_all(root.join(&raw_dir)).expect("failure-evidence raw directory is removed");
}

#[test]
fn compact_success_evidence_carries_complete_provenance_without_local_paths_or_session_ids() {
    let paths = FixtureCOutputPaths::from_values(
        Some(OsString::from("scratch/fixture-c/final-1")),
        Some(OsString::from(
            "docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt",
        )),
    )
    .expect("approved relative output paths parse");
    let mut state = FixtureCEvidenceState::new(&paths, "b58748b96c71a0083de05711375bca0c07ba0083");
    state.input_hashes.insert(
        "gate_reference".to_owned(),
        "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c".to_owned(),
    );
    state.output_hashes.insert(
        "pdn_spice".to_owned(),
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_owned(),
    );
    state.tool_identities.insert(
        "openroad_commit".to_owned(),
        "OpenROAD_v2.0-20d2d5c16e".to_owned(),
    );
    state.container_identity = Some(ORFS_DIGEST.to_owned());
    state
        .manifest_fields
        .insert("manifest_complete".to_owned(), "PASS".to_owned());
    state.benchmark_details = Some(
        "# benchmark_run method=faer-cholesky threads=1 repetition=0 verdict=COMPLETE failure=NONE\n\
         # benchmark_selection selected_backend=faer-cholesky binding_method=faer-cholesky failure_reasons=NONE\n"
            .to_owned(),
    );
    state.winner = FixtureCWinner::Selected(BenchmarkMethod::FaerCholesky);
    state.binding_gate = Some(true);
    for phase in FixtureCPhase::ALL {
        state.mark_passed(phase);
    }

    let evidence = render_fixture_c_success_evidence(
        &state,
        "# binding_gate=PASS reference_drop_V=1.200000000e-3 powerscope_drop_V=1.200000000e-3\n",
    );
    for expected in [
        "# status=PASS",
        "# measured_commit_sha=b58748b96c71a0083de05711375bca0c07ba0083",
        "# exact_command=POWERSCOPE_FIXTURE_C_RAW_DIR=scratch/fixture-c/final-1",
        "# input_hashes_gate_reference=f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c",
        "# output_hashes_pdn_spice=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "# manifest_manifest_complete=PASS",
        "# winner=faer-cholesky",
        "# phase_gate=PASS",
        "# prior_attempt suffix=preliminary-3 result=DUPLICATE_TERMINAL_COORDINATE",
        "# faer_continuing_role=faer remains the existing MNA and transient solver dependency",
    ] {
        assert!(evidence.contains(expected), "success evidence includes `{expected}`");
    }
    assert!(!evidence.contains("/Users/"));
    assert!(!evidence.to_ascii_lowercase().contains("session"));
}

#[test]
fn pdnsim_summary_normalizes_displayed_units_to_exact_volts() {
    let summary = parse_pdn_sim_summary(
        "Total Power: 0.536 W\n\
         Average IR drop: 250 uV\n\
         Worstcase IR drop: 1.20 mV\n\
         Voltage drop: 0.07%\n",
    )
    .expect("summary fixture must parse");

    assert_eq!(summary.total_power_watts, "536e-3");
    assert_eq!(summary.average_drop_volts, "25e-5");
    assert_eq!(summary.worstcase_drop_volts, "12e-4");
    assert_eq!(summary.percentage_drop, "7e-2");
}

fn parse_pdn_sim_summary(text: &str) -> Result<PdnsimSummary, String> {
    let mut total_power_watts = None;
    let mut average_drop_volts = None;
    let mut worstcase_drop_volts = None;
    let mut percentage_drop = None;

    for line in text.lines() {
        let words = line.to_ascii_lowercase();
        if words.contains("total power") {
            set_summary_value(
                &mut total_power_watts,
                "total power",
                parse_quantity(line, &POWER_UNITS)?,
            )?;
        } else if (words.contains("worstcase") || words.contains("worst case"))
            && words.contains("drop")
        {
            set_summary_value(
                &mut worstcase_drop_volts,
                "worst-case IR drop",
                parse_quantity(line, &VOLT_UNITS)?,
            )?;
        } else if words.contains("average") && words.contains("drop") {
            set_summary_value(
                &mut average_drop_volts,
                "average IR drop",
                parse_quantity(line, &VOLT_UNITS)?,
            )?;
        } else if (words.contains("percentage") || words.contains("voltage drop"))
            && line.contains('%')
        {
            set_summary_value(
                &mut percentage_drop,
                "percentage drop",
                parse_quantity(line, &PERCENT_UNITS)?,
            )?;
        }
    }

    Ok(PdnsimSummary {
        total_power_watts: total_power_watts.ok_or_else(|| "missing total power".to_owned())?,
        average_drop_volts: average_drop_volts
            .ok_or_else(|| "missing average IR drop".to_owned())?,
        worstcase_drop_volts: worstcase_drop_volts
            .ok_or_else(|| "missing worst-case IR drop".to_owned())?,
        percentage_drop: percentage_drop.ok_or_else(|| "missing percentage drop".to_owned())?,
    })
}

fn set_summary_value(slot: &mut Option<String>, label: &str, value: Decimal) -> Result<(), String> {
    if slot.replace(canonical_decimal(value)?).is_some() {
        return Err(format!("duplicate PDNSim {label} field"));
    }
    Ok(())
}

fn parse_quantity(line: &str, units: &[(&str, Decimal)]) -> Result<Decimal, String> {
    let words: Vec<_> = line
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|character: char| {
                matches!(character, '(' | ')' | '[' | ']' | ',' | ':' | ';' | '.')
            })
        })
        .collect();
    let mut quantities = Vec::new();
    for (index, word) in words.iter().enumerate() {
        for (unit, scale) in units {
            if let Some(number) = word.strip_suffix(unit) {
                if !number.is_empty() {
                    if let Ok(value) = Decimal::from_token(number) {
                        quantities.push(exact_product(value, *scale)?);
                    }
                }
            }
        }
        if let Ok(value) = Decimal::from_token(word) {
            if let Some(next) = words.get(index + 1) {
                for (unit, scale) in units {
                    if next == unit {
                        quantities.push(exact_product(value, *scale)?);
                    }
                }
            }
        }
    }
    match quantities.as_slice() {
        [quantity] => Ok(*quantity),
        [] => Err(format!(
            "missing numeric quantity with a recognized unit in `{line}`"
        )),
        _ => Err(format!(
            "ambiguous numeric quantity with a recognized unit in `{line}`"
        )),
    }
}

fn exact_product(left: Decimal, right: Decimal) -> Result<Decimal, String> {
    let mantissa = left
        .mantissa
        .checked_mul(right.mantissa)
        .ok_or_else(|| "exact decimal multiplication overflowed".to_owned())?;
    let exponent = left
        .exponent
        .checked_add(right.exponent)
        .ok_or_else(|| "exact decimal multiplication exponent overflowed".to_owned())?;
    Ok(Decimal { mantissa, exponent })
}

fn canonical_decimal(mut value: Decimal) -> Result<String, String> {
    if value.mantissa == 0 {
        return Ok("0e0".to_owned());
    }
    while value.mantissa % 10 == 0 {
        value.mantissa /= 10;
        value.exponent = value
            .exponent
            .checked_add(1)
            .ok_or_else(|| "exact decimal canonicalization overflowed".to_owned())?;
    }
    Ok(format!("{}e{}", value.mantissa, value.exponent))
}

fn measured_commit_sha(root: &Path) -> Result<String, String> {
    let revision = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("could not read measured commit SHA: {error}"))?;
    if !revision.status.success() {
        return Err("git could not resolve the measured commit SHA".to_owned());
    }
    let sha = captured_text(&revision.stdout).trim().to_owned();
    if sha.len() != 40 || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("git returned an invalid measured commit SHA".to_owned());
    }

    Ok(sha)
}

fn verify_measurement_checkout_is_clean(root: &Path) -> Result<(), String> {
    let status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("could not inspect measurement checkout cleanliness: {error}"))?;
    if !status.status.success() {
        return Err("git could not inspect measurement checkout cleanliness".to_owned());
    }
    if !status.stdout.iter().all(u8::is_ascii_whitespace) {
        return Err("fixture-C measurement checkout is not clean".to_owned());
    }
    Ok(())
}

fn parse_complete_manifest_fields(text: &str) -> Result<BTreeMap<String, String>, String> {
    verify_manifest_completeness(text)?;
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("manifest line has no equals sign: `{line}`"))?;
        if fields.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(format!("manifest field `{key}` is duplicated"));
        }
    }
    Ok(fields)
}

fn verify_host_input_hashes(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let inputs = [
        (
            "gate_reference",
            root.join(REFERENCE_PATH),
            REFERENCE_SHA256,
        ),
        (
            "frozen_analysis",
            root.join(FROZEN_ANALYSIS_PATH),
            ANALYSIS_SHA256,
        ),
        ("cpu_def", PathBuf::from(CPU_DEF_PATH), CPU_DEF_SHA256),
    ];
    let mut hashes = BTreeMap::new();
    for (label, path, expected_hash) in inputs {
        let actual_hash = sha256_file(&path)
            .map_err(|error| format!("could not hash {label} at {}: {error}", path.display()))?;
        if actual_hash != expected_hash {
            return Err(format!(
                "{label} SHA-256 mismatch: expected {expected_hash}, got {actual_hash}"
            ));
        }
        hashes.insert(label.to_owned(), actual_hash);
    }
    let exporter_path = root.join(EXPORTER_PATH);
    hashes.insert(
        "exporter_tcl".to_owned(),
        sha256_file(&exporter_path).map_err(|error| {
            format!(
                "could not hash exporter Tcl at {}: {error}",
                exporter_path.display()
            )
        })?,
    );
    Ok(hashes)
}

fn verify_container_digest() -> Result<String, String> {
    let mut command = Command::new("docker");
    command.args([
        "image",
        "inspect",
        "--format",
        "{{index .RepoDigests 0}}",
        ORFS_IMAGE,
    ]);
    let output = run_command(&mut command, "Docker image inspection")?;
    let image_reference = captured_text(&output.stdout);
    let digest = image_reference
        .trim()
        .rsplit_once('@')
        .map_or(image_reference.trim(), |(_, digest)| digest);
    if digest != ORFS_DIGEST {
        return Err(format!(
            "ORFS image digest mismatch: expected {ORFS_DIGEST}, got {digest}"
        ));
    }
    Ok(digest.to_owned())
}

fn verify_container_input_hashes() -> Result<BTreeMap<String, String>, String> {
    let inputs = [
        ("technology_lef", TECH_LEF_PATH, TECH_LEF_SHA256),
        ("merged_cell_lef", CELL_LEF_PATH, CELL_LEF_SHA256),
        ("liberty", LIBERTY_PATH, LIBERTY_SHA256),
        ("set_rc", SET_RC_PATH, SET_RC_SHA256),
    ];
    let shell_command = format!(
        "set -eu; sha256sum {}",
        inputs
            .iter()
            .map(|(_, path, _)| *path)
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut command = Command::new("docker");
    command
        .args([
            "run",
            "--rm",
            "--platform",
            "linux/amd64",
            "--entrypoint",
            "/bin/sh",
            ORFS_IMAGE,
            "-c",
        ])
        .arg(shell_command);
    let output = run_command(&mut command, "container fixture-C input hashes")?;
    let mut hashes_by_path = BTreeMap::new();
    for line in captured_text(&output.stdout).lines() {
        let mut fields = line.split_whitespace();
        let hash = fields
            .next()
            .ok_or_else(|| format!("missing SHA-256 in container hash line `{line}`"))?;
        let path = fields
            .next()
            .ok_or_else(|| format!("missing path in container hash line `{line}`"))?;
        if fields.next().is_some()
            || hash.len() != 64
            || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(format!("invalid container hash line `{line}`"));
        }
        if hashes_by_path
            .insert(path.to_owned(), hash.to_owned())
            .is_some()
        {
            return Err(format!("duplicate container hash path `{path}`"));
        }
    }
    let mut hashes = BTreeMap::new();
    for (label, path, expected_hash) in inputs {
        let actual_hash = hashes_by_path
            .remove(path)
            .ok_or_else(|| format!("container did not hash {label} at {path}"))?;
        if actual_hash != expected_hash {
            return Err(format!(
                "{label} SHA-256 mismatch: expected {expected_hash}, got {actual_hash}"
            ));
        }
        hashes.insert(label.to_owned(), actual_hash);
    }
    if !hashes_by_path.is_empty() {
        return Err("container hash command produced unexpected paths".to_owned());
    }
    Ok(hashes)
}

fn verify_openroad_commit(root: &Path) -> Result<String, String> {
    let mut command = Command::new(root.join("tools/openroad"));
    command.current_dir(root).args(["-no_init", "-exit"]);
    let output = run_command(&mut command, "OpenROAD version probe")?;
    captured_text(&output.stdout)
        .lines()
        .find(|line| line.contains("OpenROAD") && line.contains(OPENROAD_COMMIT))
        .map(str::to_owned)
        .ok_or_else(|| format!("OpenROAD version does not contain commit {OPENROAD_COMMIT}"))
}

fn run_fixture_c_export(root: &Path, output_dir: &Path) -> Result<ExportRun, String> {
    if !output_dir.is_dir() {
        return Err(format!(
            "fixture-C output directory was not prepared before export: {}",
            output_dir.display()
        ));
    }
    let driver_path = output_dir.join(".powerscope-export-driver.tcl");
    let driver = render_fixture_c_export_driver(&root.join(EXPORTER_PATH), output_dir)?;
    fs::write(&driver_path, driver).map_err(|error| {
        format!(
            "could not write fixture-C OpenROAD launcher {}: {error}",
            driver_path.display()
        )
    })?;

    let mut command = Command::new(root.join("tools/openroad"));
    command
        .current_dir(root)
        .args(fixture_c_export_openroad_args(&driver_path));
    let run_result = run_command(&mut command, "fixture-C OpenROAD export");
    let cleanup_result = fs::remove_file(&driver_path);
    match (run_result, cleanup_result) {
        (Ok(output), Ok(())) => Ok(ExportRun {
            stdout: captured_text(&output.stdout),
            output_dir: output_dir.to_owned(),
        }),
        (Err(run_error), Ok(())) => Err(run_error),
        (Ok(_), Err(cleanup_error)) => Err(format!(
            "fixture-C OpenROAD export completed, but launcher cleanup failed for {}: {cleanup_error}",
            driver_path.display()
        )),
        (Err(run_error), Err(cleanup_error)) => Err(format!(
            "{run_error}\nfixture-C OpenROAD launcher cleanup failed for {}: {cleanup_error}",
            driver_path.display()
        )),
    }
}

fn fixture_c_export_openroad_args(driver_path: &Path) -> Vec<OsString> {
    vec![
        OsString::from("-no_init"),
        OsString::from("-exit"),
        driver_path.as_os_str().to_os_string(),
    ]
}

fn render_fixture_c_export_driver(
    exporter_path: &Path,
    output_dir: &Path,
) -> Result<String, String> {
    let exporter_hex = tcl_path_hex(exporter_path, "exporter")?;
    let output_hex = tcl_path_hex(output_dir, "output")?;
    Ok(format!(
        "# Generated only for this OpenROAD invocation; it is removed after launch.\n\
         set powerscope_exporter_path [binary format H* {exporter_hex}]\n\
         set powerscope_output_dir [binary format H* {output_hex}]\n\
         set argc 1\n\
         set argv [list $powerscope_output_dir]\n\
         source $powerscope_exporter_path\n"
    ))
}

fn tcl_path_hex(path: &Path, label: &str) -> Result<String, String> {
    let bytes = path.as_os_str().as_bytes();
    if bytes.is_empty() {
        return Err(format!("fixture-C {label} path must not be empty"));
    }
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn run_command(command: &mut Command, label: &str) -> Result<Output, String> {
    let output = command
        .output()
        .map_err(|error| format!("could not launch {label}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{label} failed with {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            captured_text(&output.stdout),
            captured_text(&output.stderr),
        ));
    }
    Ok(output)
}

fn captured_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| !line.to_ascii_lowercase().contains("session"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn marked_pdn_sim_region(text: &str, begin: &str, end: &str) -> Result<String, String> {
    let lines: Vec<_> = text.lines().collect();
    let begin_indices: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (*line == begin).then_some(index))
        .collect();
    let end_indices: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| (*line == end).then_some(index))
        .collect();
    let begin_index = match begin_indices.as_slice() {
        [index] => *index,
        _ => return Err(format!("expected exactly one `{begin}` marker")),
    };
    let end_index = match end_indices.as_slice() {
        [index] if *index > begin_index => *index,
        _ => return Err(format!("expected one `{end}` marker after `{begin}`")),
    };
    Ok(lines[begin_index + 1..end_index].join("\n"))
}

fn tagged_values(text: &str, tag: &str) -> Result<BTreeSet<String>, String> {
    let prefix = format!("{tag}=");
    let mut values = BTreeSet::new();
    for value in text.lines().filter_map(|line| line.strip_prefix(&prefix)) {
        if value.is_empty() {
            return Err(format!("tag `{tag}` has an empty value"));
        }
        if !values.insert(value.to_owned()) {
            return Err(format!("tag `{tag}` has a duplicate value `{value}`"));
        }
    }
    if values.is_empty() {
        return Err(format!("missing tag `{tag}`"));
    }
    Ok(values)
}

fn tagged_value(text: &str, tag: &str) -> Result<String, String> {
    match tagged_values(text, tag)?
        .into_iter()
        .collect::<Vec<_>>()
        .as_slice()
    {
        [value] => Ok(value.clone()),
        _ => Err(format!("tag `{tag}` must have exactly one value")),
    }
}

fn parse_tagged_usize(text: &str, tag: &str) -> Result<usize, String> {
    let value = tagged_value(text, tag)?;
    value
        .parse::<usize>()
        .map_err(|error| format!("tag `{tag}` must be an unsigned integer: {error}"))
}

fn parse_tagged_u32(text: &str, tag: &str) -> Result<u32, String> {
    let value = tagged_value(text, tag)?;
    value
        .parse::<u32>()
        .map_err(|error| format!("tag `{tag}` must fit in an unsigned 32-bit integer: {error}"))
}

fn validate_exported_network(pdn: &StaticPdn) -> Result<(), String> {
    let statistics = &pdn.statistics;
    for (label, count) in [
        ("grid nodes", statistics.grid_node_count),
        (
            "instance-terminal nodes",
            statistics.instance_terminal_node_count,
        ),
        ("boundary-pin nodes", statistics.boundary_pin_node_count),
        ("resistors", pdn.resistors.len()),
        ("sinks", pdn.sinks.len()),
        ("fixed sources", pdn.fixed_voltages.len()),
    ] {
        if count == 0 {
            return Err(format!("fixture-C export has no {label}"));
        }
    }
    if !statistics.signed_current_sum_amps.is_finite() || statistics.signed_current_sum_amps <= 0.0
    {
        return Err(format!(
            "fixture-C signed current must be finite and positive, got {} A",
            statistics.signed_current_sum_amps
        ));
    }
    if !statistics.absolute_current_sum_amps.is_finite()
        || statistics.absolute_current_sum_amps <= 0.0
    {
        return Err(format!(
            "fixture-C absolute current must be finite and positive, got {} A",
            statistics.absolute_current_sum_amps
        ));
    }
    if statistics.resistance_ohms.is_none() || statistics.conductance_siemens.is_none() {
        return Err("fixture-C export is missing resistance or conductance ranges".to_owned());
    }
    Ok(())
}

fn render_export_manifest(facts: ManifestFacts<'_>) -> Result<String, String> {
    let expected_input_labels: BTreeSet<_> = INPUT_HASH_LABELS
        .iter()
        .map(|label| (*label).to_owned())
        .collect();
    let expected_output_labels: BTreeSet<_> = OUTPUT_HASH_LABELS
        .iter()
        .map(|label| (*label).to_owned())
        .collect();
    if facts.input_hashes.keys().cloned().collect::<BTreeSet<_>>() != expected_input_labels {
        return Err("manifest input hashes are incomplete".to_owned());
    }
    if facts.output_hashes.keys().cloned().collect::<BTreeSet<_>>() != expected_output_labels {
        return Err("manifest output hashes are incomplete".to_owned());
    }
    if facts.dbu_per_micron != 1_000 {
        return Err(format!(
            "fixture-C DBU-per-micron must be 1000, got {}",
            facts.dbu_per_micron
        ));
    }
    if facts.matched_count == 0 || facts.matched_masters.is_empty() {
        return Err("manifest physical-cell metadata is incomplete".to_owned());
    }
    validate_exported_network(facts.pdn)?;
    let resistance = facts
        .pdn
        .statistics
        .resistance_ohms
        .ok_or_else(|| "manifest is missing resistance range".to_owned())?;
    let conductance = facts
        .pdn
        .statistics
        .conductance_siemens
        .ok_or_else(|| "manifest is missing conductance range".to_owned())?;
    let current_interval = facts
        .pdn
        .current_interval()
        .map_err(|error| format!("could not derive current rounding interval: {error}"))?;
    let mut fields = BTreeMap::new();
    add_manifest_field(
        &mut fields,
        "manifest_schema",
        "fixture-c-export-v1".to_owned(),
    )?;
    add_manifest_field(
        &mut fields,
        "openroad_version",
        facts.openroad_version.to_owned(),
    )?;
    add_manifest_field(
        &mut fields,
        "container_digest",
        facts.container_digest.to_owned(),
    )?;
    add_manifest_field(&mut fields, "operating_point_rail_volts", "1.8".to_owned())?;
    add_manifest_field(&mut fields, "operating_point_clock_ghz", "1".to_owned())?;
    add_manifest_field(&mut fields, "operating_point_activity", "0.5".to_owned())?;
    add_manifest_field(
        &mut fields,
        "analysis_corner",
        facts.analysis_corner.to_owned(),
    )?;
    add_manifest_field(
        &mut fields,
        "dbu_per_micron",
        facts.dbu_per_micron.to_string(),
    )?;
    for (label, hash) in facts.input_hashes {
        add_manifest_field(&mut fields, format!("input_sha256_{label}"), hash.clone())?;
    }
    for (label, hash) in facts.output_hashes {
        add_manifest_field(&mut fields, format!("output_sha256_{label}"), hash.clone())?;
    }
    add_manifest_field(
        &mut fields,
        "matched_physical_cell_count",
        facts.matched_count.to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "matched_master_names",
        facts
            .matched_masters
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(","),
    )?;
    add_manifest_field(
        &mut fields,
        "node_class_grid",
        facts.pdn.statistics.grid_node_count.to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "node_class_instance_terminal",
        facts
            .pdn
            .statistics
            .instance_terminal_node_count
            .to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "node_class_boundary_pin",
        facts.pdn.statistics.boundary_pin_node_count.to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "device_count_resistors",
        facts.pdn.resistors.len().to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "device_count_sinks",
        facts.pdn.sinks.len().to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "device_count_fixed_sources",
        facts.pdn.fixed_voltages.len().to_string(),
    )?;
    add_manifest_field(
        &mut fields,
        "signed_current_sum_amps",
        format!("{:.17e}", facts.pdn.statistics.signed_current_sum_amps),
    )?;
    add_manifest_field(
        &mut fields,
        "absolute_current_sum_amps",
        format!("{:.17e}", facts.pdn.statistics.absolute_current_sum_amps),
    )?;
    add_manifest_field(
        &mut fields,
        "current_rounding_interval_amps",
        format!(
            "[{},{}]",
            canonical_decimal(current_interval.lower)?,
            canonical_decimal(current_interval.upper)?,
        ),
    )?;
    add_pdn_sim_summary_fields(&mut fields, "pdnsim_baseline", facts.baseline_summary)?;
    add_pdn_sim_summary_fields(&mut fields, "pdnsim_export", facts.workaround_summary)?;
    add_manifest_field(
        &mut fields,
        "resistance_min_ohms",
        format!("{:.17e}", resistance.minimum),
    )?;
    add_manifest_field(
        &mut fields,
        "resistance_max_ohms",
        format!("{:.17e}", resistance.maximum),
    )?;
    add_manifest_field(
        &mut fields,
        "conductance_min_siemens",
        format!("{:.17e}", conductance.minimum),
    )?;
    add_manifest_field(
        &mut fields,
        "conductance_max_siemens",
        format!("{:.17e}", conductance.maximum),
    )?;
    add_manifest_field(
        &mut fields,
        "max_assembled_row_width",
        facts.max_assembled_row_width.to_string(),
    )?;
    for (label, value) in [
        (
            "binding_source_current_amps",
            facts.binding_metrics.source_current_amps,
        ),
        (
            "binding_current_balance_amps",
            facts.binding_metrics.current_balance_amps,
        ),
        (
            "binding_source_power_watts",
            facts.binding_metrics.source_power_watts,
        ),
        (
            "binding_signed_sink_power_watts",
            facts.binding_metrics.signed_sink_power_watts,
        ),
        (
            "binding_resistor_loss_watts",
            facts.binding_metrics.resistor_loss_watts,
        ),
        (
            "binding_power_balance_watts",
            facts.binding_metrics.power_balance_watts,
        ),
    ] {
        if !value.is_finite() {
            return Err(format!(
                "manifest benchmark diagnostic `{label}` is non-finite"
            ));
        }
        add_manifest_field(&mut fields, label, format!("{value:.17e}"))?;
    }
    add_manifest_field(&mut fields, "spice_complete_footer", "PASS".to_owned())?;
    add_manifest_field(&mut fields, "manifest_complete", "PASS".to_owned())?;

    let rendered = fields
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    verify_manifest_completeness(&rendered)?;
    Ok(rendered)
}

fn add_manifest_field(
    fields: &mut BTreeMap<String, String>,
    key: impl Into<String>,
    value: String,
) -> Result<(), String> {
    let key = key.into();
    if value.is_empty() || value.contains('\n') || value.contains('\r') {
        return Err(format!("manifest field `{key}` has an invalid value"));
    }
    if fields.insert(key.clone(), value).is_some() {
        return Err(format!("manifest field `{key}` was duplicated"));
    }
    Ok(())
}

fn add_pdn_sim_summary_fields(
    fields: &mut BTreeMap<String, String>,
    prefix: &str,
    summary: &PdnsimSummary,
) -> Result<(), String> {
    add_manifest_field(
        fields,
        format!("{prefix}_total_power_watts"),
        summary.total_power_watts.clone(),
    )?;
    add_manifest_field(
        fields,
        format!("{prefix}_average_drop_volts"),
        summary.average_drop_volts.clone(),
    )?;
    add_manifest_field(
        fields,
        format!("{prefix}_worstcase_drop_volts"),
        summary.worstcase_drop_volts.clone(),
    )?;
    add_manifest_field(
        fields,
        format!("{prefix}_percentage_drop"),
        summary.percentage_drop.clone(),
    )
}

fn verify_manifest_completeness(text: &str) -> Result<(), String> {
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("manifest line has no equals sign: `{line}`"))?;
        if key.is_empty() || value.is_empty() || fields.insert(key, value).is_some() {
            return Err(format!("manifest line is invalid or duplicated: `{line}`"));
        }
    }
    let mut required = vec![
        "manifest_schema".to_owned(),
        "openroad_version".to_owned(),
        "container_digest".to_owned(),
        "operating_point_rail_volts".to_owned(),
        "operating_point_clock_ghz".to_owned(),
        "operating_point_activity".to_owned(),
        "analysis_corner".to_owned(),
        "dbu_per_micron".to_owned(),
        "matched_physical_cell_count".to_owned(),
        "matched_master_names".to_owned(),
        "node_class_grid".to_owned(),
        "node_class_instance_terminal".to_owned(),
        "node_class_boundary_pin".to_owned(),
        "device_count_resistors".to_owned(),
        "device_count_sinks".to_owned(),
        "device_count_fixed_sources".to_owned(),
        "signed_current_sum_amps".to_owned(),
        "absolute_current_sum_amps".to_owned(),
        "current_rounding_interval_amps".to_owned(),
        "resistance_min_ohms".to_owned(),
        "resistance_max_ohms".to_owned(),
        "conductance_min_siemens".to_owned(),
        "conductance_max_siemens".to_owned(),
        "max_assembled_row_width".to_owned(),
        "binding_source_current_amps".to_owned(),
        "binding_current_balance_amps".to_owned(),
        "binding_source_power_watts".to_owned(),
        "binding_signed_sink_power_watts".to_owned(),
        "binding_resistor_loss_watts".to_owned(),
        "binding_power_balance_watts".to_owned(),
        "spice_complete_footer".to_owned(),
        "manifest_complete".to_owned(),
    ];
    for prefix in ["pdnsim_baseline", "pdnsim_export"] {
        for suffix in [
            "total_power_watts",
            "average_drop_volts",
            "worstcase_drop_volts",
            "percentage_drop",
        ] {
            required.push(format!("{prefix}_{suffix}"));
        }
    }
    required.extend(
        INPUT_HASH_LABELS
            .iter()
            .map(|label| format!("input_sha256_{label}")),
    );
    required.extend(
        OUTPUT_HASH_LABELS
            .iter()
            .map(|label| format!("output_sha256_{label}")),
    );
    for key in required {
        let value = fields
            .get(key.as_str())
            .ok_or_else(|| format!("manifest is missing `{key}`"))?;
        if value.is_empty() {
            return Err(format!("manifest field `{key}` is empty"));
        }
    }
    for (key, value) in &fields {
        if (key.starts_with("input_sha256_") || key.starts_with("output_sha256_"))
            && (value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            return Err(format!("manifest hash `{key}` is not SHA-256"));
        }
    }
    if fields.get("manifest_complete") != Some(&"PASS")
        || fields.get("spice_complete_footer") != Some(&"PASS")
    {
        return Err("manifest completion fields must both be PASS".to_owned());
    }
    Ok(())
}

fn write_new_evidence_atomically(
    target: &Path,
    render: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    if target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("refusing to overwrite evidence file {}", target.display()),
        ));
    }

    let parent = target.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "evidence target has no parent directory: {}",
                target.display()
            ),
        )
    })?;
    let filename = target.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("evidence target has no file name: {}", target.display()),
        )
    })?;
    let temporary = parent.join(format!(
        ".{}.tmp-{}-{}",
        filename.to_string_lossy(),
        process::id(),
        TEMPORARY_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;

    let write_result = render(&mut file).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }

    if let Err(error) = fs::hard_link(&temporary, target) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = fs::remove_file(&temporary) {
        let _ = fs::remove_file(target);
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}
