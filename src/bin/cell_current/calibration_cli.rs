use super::*;
use droop::cell_current::{
    publish_native_calibration, publish_native_refined_calibration,
    publish_native_uneven_calibration, publish_native_uneven_rerun, publish_refined_model_assembly,
    publish_uneven_model_assembly, AssemblyPublication, CalibrationPublication, RerunPublication,
};

pub(super) fn main(arguments: &[String]) -> ExitCode {
    match run(arguments) {
        Ok(result) => {
            println!(
                "{} {}",
                if result.is_candidate() {
                    "CANDIDATE"
                } else {
                    "BLOCKED"
                },
                result.attempt_label()
            );
            if let Some(detail) = result.failure_detail() {
                // This is a private operator diagnostic. JSON quoting prevents
                // tool text from injecting terminal controls or extra lines.
                eprintln!("{}", failure_diagnostic(detail));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            // All text remains controlled; the shared reader/parser never
            // exposes source paths or raw simulator output in these fields.
            eprintln!(
                "cell_current calibrate failed: stage={} code={}: {}",
                error.stage.name(),
                error.code,
                error.message
            );
            ExitCode::from(2)
        }
    }
}

fn failure_diagnostic(detail: &str) -> String {
    format!(
        "cell_current calibrate blocked: {}",
        serde_json::json!(detail)
    )
}

/// A run that finished with recorded failures was not blocked; its detail is
/// the first recorded failure.
fn recorded_failure_diagnostic(detail: &str) -> String {
    format!(
        "cell_current calibrate first recorded failure: {}",
        serde_json::json!(detail)
    )
}

fn parse(arguments: &[String]) -> Result<(ReadinessCli, PathBuf), CliError> {
    parse_for(arguments, "calibrate")
}

pub(super) fn parse_for(
    arguments: &[String],
    route: &str,
) -> Result<(ReadinessCli, PathBuf), CliError> {
    let required = || {
        CliError::new(Stage::Arguments, "calibration_records_required",
        "calibrate requires --readiness-summary, --attempt-issue-status and --implementation-review")
    };
    if arguments.get(1).map(String::as_str) != Some(route) {
        return Err(required());
    }
    // Reuse the closed common flag/label validation while keeping the
    // readiness command's accepted arguments and protocol unchanged.
    let mut common = vec![arguments[0].clone(), "readiness".to_owned()];
    let mut ready = None;
    for pair in arguments[2..].chunks(2) {
        if pair.len() != 2 || pair[1].is_empty() || pair[1].starts_with("--") {
            return Err(CliError::new(
                Stage::Arguments,
                "missing_value",
                "each flag requires a nonempty value",
            ));
        }
        if pair[0] == "--readiness-summary" {
            if ready.replace(PathBuf::from(&pair[1])).is_some() {
                return Err(CliError::new(
                    Stage::Arguments,
                    "duplicate_flag",
                    "each calibration flag may appear only once",
                ));
            }
        } else {
            common.extend_from_slice(pair);
        }
    }
    let command = parse_cli(&common)?;
    if command.implementation_review.is_none() || command.attempt_issue_status.is_none() {
        return Err(required());
    }
    Ok((command, ready.ok_or_else(required)?))
}

/// `calibrate-uneven-grid`: `--inputs` is the uneven-grid manifest and
/// `--base-inputs` the fine-grid manifest on which `--profile` (candidate54)
/// is parsed; both load from the same `--input-root`.
pub(super) fn uneven_main(arguments: &[String]) -> ExitCode {
    match run_uneven(arguments) {
        Ok(result) => {
            println!(
                "{} {}",
                if result.is_candidate() {
                    "UNEVEN_CALIBRATION_CANDIDATE"
                } else if result.is_finished_with_failures() {
                    "UNEVEN_CALIBRATION_FINISHED_WITH_FAILURES"
                } else {
                    "UNEVEN_CALIBRATION_BLOCKED"
                },
                result.attempt_label()
            );
            if let Some(detail) = result.failure_detail() {
                if result.is_finished_with_failures() {
                    eprintln!("{}", recorded_failure_diagnostic(detail));
                } else {
                    eprintln!("{}", failure_diagnostic(detail));
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "cell_current calibrate-uneven-grid failed: stage={} code={}: {}",
                error.stage.name(),
                error.code,
                error.message
            );
            ExitCode::from(2)
        }
    }
}

fn parse_uneven(arguments: &[String]) -> Result<(ReadinessCli, PathBuf, PathBuf), CliError> {
    let required = || {
        CliError::new(
            Stage::Arguments,
            "uneven_calibration_records_required",
            "calibrate-uneven-grid requires --base-inputs, --readiness-summary, --attempt-issue-status and --implementation-review",
        )
    };
    if arguments.get(1).map(String::as_str) != Some("calibrate-uneven-grid") {
        return Err(required());
    }
    let (rest, base) = take_flag(arguments, "--base-inputs")?;
    let (command, ready) = parse_for(&rest, "calibrate-uneven-grid")?;
    Ok((command, ready, base.ok_or_else(required)?))
}

/// Remove one flag that may appear at most once; the rest keep their order.
fn take_flag(arguments: &[String], flag: &str) -> Result<(Vec<String>, Option<PathBuf>), CliError> {
    let mut rest = arguments[..2].to_vec();
    let mut value = None;
    for pair in arguments[2..].chunks(2) {
        if pair.len() == 2 && pair[0] == flag {
            if pair[1].is_empty() || pair[1].starts_with("--") {
                return Err(CliError::new(
                    Stage::Arguments,
                    "missing_value",
                    "each flag requires a nonempty value",
                ));
            }
            if value.replace(PathBuf::from(&pair[1])).is_some() {
                return Err(CliError::new(
                    Stage::Arguments,
                    "duplicate_flag",
                    "each calibration flag may appear only once",
                ));
            }
        } else {
            rest.extend_from_slice(pair);
        }
    }
    Ok((rest, value))
}

/// `rerun-uneven-grid`: the uneven-grid flags plus `--source-summary`, the
/// finished calibration's terminal summary. With the refined-grid `--inputs`
/// it runs the refined ladder on the refined new-node run's summary. Each
/// rung prints one line, then the rerun's own outcome.
pub(super) fn rerun_main(arguments: &[String]) -> ExitCode {
    rerun_outcome(run_rerun(arguments), "rerun-uneven-grid")
}

/// `calibrate-refined-grid`: the uneven-grid flags with the refined-grid
/// `--inputs` and the new-node `--rerun-policy`, and no source summary. It
/// prints as the rerun route does.
pub(super) fn refined_main(arguments: &[String]) -> ExitCode {
    rerun_outcome(run_refined(arguments), "calibrate-refined-grid")
}

fn rerun_outcome(outcome: Result<(String, RerunPublication), CliError>, route: &str) -> ExitCode {
    match outcome {
        Ok((label, result)) => {
            for rung in result.rungs() {
                println!(
                    "{} {}",
                    if rung.is_rerun_complete() {
                        "UNEVEN_RERUN_RUNG_COMPLETE"
                    } else if rung.is_finished_with_failures() {
                        "UNEVEN_RERUN_RUNG_FINISHED_WITH_FAILURES"
                    } else {
                        "UNEVEN_RERUN_RUNG_BLOCKED"
                    },
                    rung.attempt_label()
                );
            }
            println!(
                "{} {label}",
                if result.is_complete() {
                    "UNEVEN_RERUN_COMPLETE"
                } else if result.is_finished_with_failures() {
                    "UNEVEN_RERUN_FINISHED_WITH_FAILURES"
                } else {
                    "UNEVEN_RERUN_BLOCKED"
                }
            );
            if let Some(rung) = result.rungs().last() {
                if let Some(detail) = rung.failure_detail() {
                    if rung.is_finished_with_failures() {
                        eprintln!("{}", recorded_failure_diagnostic(detail));
                    } else {
                        eprintln!("{}", failure_diagnostic(detail));
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "cell_current {route} failed: stage={} code={}: {}",
                error.stage.name(),
                error.code,
                error.message
            );
            ExitCode::from(2)
        }
    }
}

/// The rerun route's records beyond the shared readiness arguments.
struct RerunPaths {
    ready: PathBuf,
    base: PathBuf,
    source: Option<PathBuf>,
    policy: PathBuf,
}

/// The rerun route's flags; `calibrate-refined-grid` takes no
/// `--source-summary`, and `rerun-uneven-grid` requires one.
fn parse_rerun(arguments: &[String], route: &str) -> Result<(ReadinessCli, RerunPaths), CliError> {
    let refined = route == "calibrate-refined-grid";
    let required = || {
        CliError::new(
            Stage::Arguments,
            "uneven_rerun_records_required",
            if refined {
                "calibrate-refined-grid requires --rerun-policy, --base-inputs, --readiness-summary, --attempt-issue-status and --implementation-review, and takes no --source-summary"
            } else {
                "rerun-uneven-grid requires --rerun-policy, --source-summary, --base-inputs, --readiness-summary, --attempt-issue-status and --implementation-review"
            },
        )
    };
    if arguments.get(1).map(String::as_str) != Some(route) {
        return Err(required());
    }
    let (rest, source) = take_flag(arguments, "--source-summary")?;
    let (rest, base) = take_flag(&rest, "--base-inputs")?;
    let (rest, policy) = take_flag(&rest, "--rerun-policy")?;
    let (command, ready) = parse_for(&rest, route)?;
    if source.is_some() == refined {
        return Err(required());
    }
    Ok((
        command,
        RerunPaths {
            ready,
            base: base.ok_or_else(required)?,
            source,
            policy: policy.ok_or_else(required)?,
        },
    ))
}

fn run_rerun(arguments: &[String]) -> Result<(String, RerunPublication), CliError> {
    let (command, paths) = parse_rerun(arguments, "rerun-uneven-grid")?;
    let records = UnevenRecords::read(&command, &paths.ready, &paths.base)?;
    let policy = read_bounded_regular(&paths.policy, MAX_PROFILE_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Profile, error))?;
    let source = paths.source.as_deref().expect("required by parse_rerun");
    let result = publish_native_uneven_rerun(
        &records.inputs,
        &records.base_inputs,
        &records.profile,
        &policy,
        &command.attempt,
        &records.ready,
        &records.issue,
        &records.review,
        source,
    )
    .map_err(publication_error)?;
    Ok((command.attempt, result))
}

fn run_refined(arguments: &[String]) -> Result<(String, RerunPublication), CliError> {
    let (command, paths) = parse_rerun(arguments, "calibrate-refined-grid")?;
    let records = UnevenRecords::read(&command, &paths.ready, &paths.base)?;
    let policy = read_bounded_regular(&paths.policy, MAX_PROFILE_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Profile, error))?;
    let result = publish_native_refined_calibration(
        &records.inputs,
        &records.base_inputs,
        &records.profile,
        &policy,
        &command.attempt,
        &records.ready,
        &records.issue,
        &records.review,
    )
    .map_err(publication_error)?;
    Ok((command.attempt, result))
}

/// `assemble-uneven-model`: the uneven-grid model from the fixed assembly
/// policy's terminal source summaries (`--source-summary`, repeated in policy
/// order) plus `--base-inputs`. No simulator runs.
pub(super) fn assemble_main(arguments: &[String]) -> ExitCode {
    assemble_outcome(
        run_assemble(arguments),
        "assemble-uneven-model",
        "UNEVEN_MODEL_ASSEMBLED",
    )
}

/// `assemble-refined-model`: the refined model from its fixed assembly
/// policy. `--inputs` are the refined-grid inputs; `--uneven-inputs` and the
/// uneven assembly policy's five `--source-summary` flags give the carried
/// rows; the four `--refined-summary` flags, in policy order, the refined
/// runs. No simulator runs.
pub(super) fn assemble_refined_main(arguments: &[String]) -> ExitCode {
    assemble_outcome(
        run_assemble_refined(arguments, false),
        "assemble-refined-model",
        "REFINED_MODEL_ASSEMBLED",
    )
}

/// `assemble-refined-aligned-model`: the same records and rows as
/// `assemble-refined-model`, assembled as model format 7 under the aligned
/// assembly policy (`docs/development/uneven-grid-refined-miss-fix.md`). No
/// simulator runs.
pub(super) fn assemble_refined_aligned_main(arguments: &[String]) -> ExitCode {
    assemble_outcome(
        run_assemble_refined(arguments, true),
        "assemble-refined-aligned-model",
        "REFINED_ALIGNED_MODEL_ASSEMBLED",
    )
}

fn assemble_outcome(
    outcome: Result<AssemblyPublication, CliError>,
    route: &str,
    line: &str,
) -> ExitCode {
    match outcome {
        Ok(result) => {
            println!(
                "{line} {} model_sha256={} bytes={} fills={} summary_sha256={}",
                result.label(),
                result.model_sha256(),
                result.model_byte_len(),
                result.fill_count(),
                result.summary_sha256()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "cell_current {route} failed: stage={} code={}: {}",
                error.stage.name(),
                error.code,
                error.message
            );
            ExitCode::from(2)
        }
    }
}

/// An assembly route's records: the shared flags, `--base-inputs`, the
/// repeated `--source-summary` paths and, for the refined route only,
/// `--uneven-inputs` and the repeated `--refined-summary` paths.
struct AssemblePaths {
    base: PathBuf,
    sources: Vec<PathBuf>,
    uneven_inputs: Option<PathBuf>,
    refined: Vec<PathBuf>,
}

fn parse_assemble(arguments: &[String]) -> Result<(ReadinessCli, PathBuf, Vec<PathBuf>), CliError> {
    let (command, paths) = parse_assemble_route(arguments, "assemble-uneven-model")?;
    Ok((command, paths.base, paths.sources))
}

fn parse_assemble_route(
    arguments: &[String],
    route: &str,
) -> Result<(ReadinessCli, AssemblePaths), CliError> {
    let refined = matches!(
        route,
        "assemble-refined-model" | "assemble-refined-aligned-model"
    );
    let required = || {
        CliError::new(
            Stage::Arguments,
            "uneven_model_records_required",
            if refined {
                "the refined assembly routes require --base-inputs, --uneven-inputs, every --source-summary and every --refined-summary, and take no review or issue record"
            } else {
                "assemble-uneven-model requires --base-inputs and every --source-summary, and takes no review or issue record"
            },
        )
    };
    if arguments.get(1).map(String::as_str) != Some(route) {
        return Err(required());
    }
    let (rest, base) = take_flag(arguments, "--base-inputs")?;
    let (rest, uneven_inputs) = take_flag(&rest, "--uneven-inputs")?;
    let mut common = vec![rest[0].clone(), "readiness".to_owned()];
    let mut sources = Vec::new();
    let mut refined_sources = Vec::new();
    for pair in rest[2..].chunks(2) {
        if pair.len() != 2 || pair[1].is_empty() || pair[1].starts_with("--") {
            return Err(CliError::new(
                Stage::Arguments,
                "missing_value",
                "each flag requires a nonempty value",
            ));
        }
        if pair[0] == "--source-summary" {
            sources.push(PathBuf::from(&pair[1]));
        } else if pair[0] == "--refined-summary" {
            refined_sources.push(PathBuf::from(&pair[1]));
        } else {
            common.extend_from_slice(pair);
        }
    }
    let command = parse_cli(&common)?;
    if sources.is_empty()
        || command.implementation_review.is_some()
        || command.attempt_issue_status.is_some()
        || refined == refined_sources.is_empty()
        || refined != uneven_inputs.is_some()
    {
        return Err(required());
    }
    Ok((
        command,
        AssemblePaths {
            base: base.ok_or_else(required)?,
            sources,
            uneven_inputs,
            refined: refined_sources,
        },
    ))
}

/// The inputs, base inputs and base profile both assembly routes read.
fn assembly_records(
    command: &ReadinessCli,
    base_path: &Path,
) -> Result<
    (
        droop::cell_current::InputManifest,
        droop::cell_current::InputManifest,
        droop::cell_current::ReferenceProfile,
    ),
    CliError,
> {
    let manifest = read_bounded_regular(&command.inputs, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let inputs = load_inputs(&manifest, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let base = read_bounded_regular(base_path, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let base_inputs = load_inputs(&base, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let profile = read_bounded_regular(&command.profile, MAX_PROFILE_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Profile, error))?;
    let profile = parse_profile(&profile, &base_inputs)
        .map_err(|error| CliError::domain(Stage::Profile, error))?;
    Ok((inputs, base_inputs, profile))
}

fn assembly_error(error: Error) -> CliError {
    let (code, message) = match error {
        Error::Approval(_) => (
            "source_rejected",
            "a source summary, case record or row does not match the assembly policy",
        ),
        Error::Evidence(_) => (
            "evidence_failed",
            "could not publish the assembly; check label uniqueness and storage",
        ),
        _ => (
            "assembly_invalid",
            "model assembly input or rule check failed",
        ),
    };
    CliError::new(Stage::Publication, code, message)
}

/// `assemble-refined-model` writes model format 6;
/// `assemble-refined-aligned-model` the same rows as format 7, with the
/// run-consistent lobe-aligned blend.
fn run_assemble_refined(
    arguments: &[String],
    aligned: bool,
) -> Result<AssemblyPublication, CliError> {
    let name = if aligned {
        "assemble-refined-aligned-model"
    } else {
        "assemble-refined-model"
    };
    let (command, paths) = parse_assemble_route(arguments, name)?;
    let (inputs, base_inputs, profile) = assembly_records(&command, &paths.base)?;
    let uneven_path = paths
        .uneven_inputs
        .as_deref()
        .expect("required by the parser");
    let uneven = read_bounded_regular(uneven_path, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let uneven_inputs = load_inputs(&uneven, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let sources: Vec<&Path> = paths.sources.iter().map(PathBuf::as_path).collect();
    let refined: Vec<&Path> = paths.refined.iter().map(PathBuf::as_path).collect();
    publish_refined_model_assembly(
        &inputs,
        &uneven_inputs,
        &base_inputs,
        &profile,
        &command.attempt,
        &sources,
        &refined,
        aligned,
    )
    .map_err(assembly_error)
}

fn run_assemble(arguments: &[String]) -> Result<AssemblyPublication, CliError> {
    let (command, base_path, sources) = parse_assemble(arguments)?;
    let (inputs, base_inputs, profile) = assembly_records(&command, &base_path)?;
    let sources: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    publish_uneven_model_assembly(&inputs, &base_inputs, &profile, &command.attempt, &sources)
        .map_err(assembly_error)
}

/// The bounded records both uneven-grid routes read, in the same order.
struct UnevenRecords {
    ready: Vec<u8>,
    inputs: droop::cell_current::InputManifest,
    base_inputs: droop::cell_current::InputManifest,
    profile: droop::cell_current::ReferenceProfile,
    issue: Vec<u8>,
    review: Vec<u8>,
}

impl UnevenRecords {
    fn read(command: &ReadinessCli, ready_path: &Path, base_path: &Path) -> Result<Self, CliError> {
        let ready = read_bounded_regular(ready_path, 8 * 1024 * 1024)
            .map_err(|error| CliError::read(Stage::ReadinessEvidence, error))?;
        let manifest = read_bounded_regular(&command.inputs, MAX_MANIFEST_FILE_BYTES)
            .map_err(|error| CliError::read(Stage::Manifest, error))?;
        let inputs = load_inputs(&manifest, &command.input_root)
            .map_err(|error| CliError::domain(Stage::Manifest, error))?;
        let base = read_bounded_regular(base_path, MAX_MANIFEST_FILE_BYTES)
            .map_err(|error| CliError::read(Stage::Manifest, error))?;
        let base_inputs = load_inputs(&base, &command.input_root)
            .map_err(|error| CliError::domain(Stage::Manifest, error))?;
        let profile = read_bounded_regular(&command.profile, MAX_PROFILE_FILE_BYTES)
            .map_err(|error| CliError::read(Stage::Profile, error))?;
        let profile = parse_profile(&profile, &base_inputs)
            .map_err(|error| CliError::domain(Stage::Profile, error))?;
        let issue = read_bounded_regular(
            command.attempt_issue_status.as_ref().unwrap(),
            MAX_ATTEMPT_ISSUE_STATUS_FILE_BYTES,
        )
        .map_err(|error| CliError::read(Stage::AttemptIssueStatus, error))?;
        let review = read_bounded_regular(
            command.implementation_review.as_ref().unwrap(),
            MAX_IMPLEMENTATION_REVIEW_FILE_BYTES,
        )
        .map_err(|error| CliError::read(Stage::ImplementationReview, error))?;
        Ok(Self {
            ready,
            inputs,
            base_inputs,
            profile,
            issue,
            review,
        })
    }
}

fn run_uneven(arguments: &[String]) -> Result<CalibrationPublication, CliError> {
    let (command, ready_path, base_path) = parse_uneven(arguments)?;
    let ready = read_bounded_regular(&ready_path, 8 * 1024 * 1024)
        .map_err(|error| CliError::read(Stage::ReadinessEvidence, error))?;
    let manifest = read_bounded_regular(&command.inputs, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let inputs = load_inputs(&manifest, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let base = read_bounded_regular(&base_path, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let base_inputs = load_inputs(&base, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let profile = read_bounded_regular(&command.profile, MAX_PROFILE_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Profile, error))?;
    let profile = parse_profile(&profile, &base_inputs)
        .map_err(|error| CliError::domain(Stage::Profile, error))?;
    let issue = read_bounded_regular(
        command.attempt_issue_status.as_ref().unwrap(),
        MAX_ATTEMPT_ISSUE_STATUS_FILE_BYTES,
    )
    .map_err(|error| CliError::read(Stage::AttemptIssueStatus, error))?;
    let review = read_bounded_regular(
        command.implementation_review.as_ref().unwrap(),
        MAX_IMPLEMENTATION_REVIEW_FILE_BYTES,
    )
    .map_err(|error| CliError::read(Stage::ImplementationReview, error))?;
    publish_native_uneven_calibration(
        &inputs,
        &base_inputs,
        &profile,
        &command.attempt,
        &ready,
        &issue,
        &review,
    )
    .map_err(publication_error)
}

fn publication_error(error: Error) -> CliError {
    let (code, message) = match error {
        Error::Approval(detail) if detail == "calibration requires the exact retained sixth R2 READY summary" =>
            ("readiness_mismatch", "calibration requires the exact retained sixth R2 READY summary"),
        Error::Approval(_) => ("admission_rejected", "calibration admission failed; check review, readiness evidence, inputs and repository state"),
        Error::Evidence(_) => ("evidence_failed", "could not publish calibration evidence; check attempt uniqueness and storage"),
        Error::Process(_) => ("process_failed", "calibration process checks failed; check tools and resource bounds"),
        Error::Input(_) | Error::Case(_) | Error::Trace(_) | Error::Numeric(_) =>
            ("calibration_invalid", "calibration input or reference validation failed"),
    };
    CliError::new(Stage::Publication, code, message)
}

fn run(arguments: &[String]) -> Result<CalibrationPublication, CliError> {
    let (command, ready_path) = parse(arguments)?;
    let ready = read_bounded_regular(&ready_path, 8 * 1024 * 1024)
        .map_err(|error| CliError::read(Stage::ReadinessEvidence, error))?;
    let manifest = read_bounded_regular(&command.inputs, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let inputs = load_inputs(&manifest, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let profile = read_bounded_regular(&command.profile, MAX_PROFILE_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Profile, error))?;
    let profile = parse_profile(&profile, &inputs)
        .map_err(|error| CliError::domain(Stage::Profile, error))?;
    let issue = read_bounded_regular(
        command.attempt_issue_status.as_ref().unwrap(),
        MAX_ATTEMPT_ISSUE_STATUS_FILE_BYTES,
    )
    .map_err(|error| CliError::read(Stage::AttemptIssueStatus, error))?;
    let review = read_bounded_regular(
        command.implementation_review.as_ref().unwrap(),
        MAX_IMPLEMENTATION_REVIEW_FILE_BYTES,
    )
    .map_err(|error| CliError::read(Stage::ImplementationReview, error))?;
    publish_native_calibration(&inputs, &profile, &command.attempt, &ready, &issue, &review)
        .map_err(publication_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> Vec<String> {
        [
            "cell_current",
            "calibrate",
            "--inputs",
            "manifest",
            "--profile",
            "profile",
            "--input-root",
            "sources",
            "--attempt",
            "unique",
            "--readiness-summary",
            "ready",
            "--attempt-issue-status",
            "issue",
            "--implementation-review",
            "review",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }

    #[test]
    fn calibration_cli_quotes_private_failure_detail_as_one_line() {
        let detail = "process failure: /private/example\n\u{1b}[31m\"quoted\"";
        let line = failure_diagnostic(detail);
        assert!(!line.contains(['\n', '\r', '\u{1b}']));
        let quoted = line
            .strip_prefix("cell_current calibrate blocked: ")
            .unwrap();
        assert_eq!(serde_json::from_str::<String>(quoted).unwrap(), detail);
    }

    #[test]
    fn calibration_cli_requires_every_record_and_keeps_fixed_flags() {
        let valid = args();
        assert_eq!(parse(&valid).unwrap().1, PathBuf::from("ready"));
        for position in [10, 12, 14] {
            let mut missing = valid.clone();
            missing.drain(position..position + 2);
            assert!(parse(&missing).is_err());
        }
        for flag in [
            "--resume",
            "--overwrite",
            "--executable",
            "--subset",
            "--readiness-summary",
        ] {
            let mut invalid = valid.clone();
            invalid.extend([flag.to_owned(), "value".to_owned()]);
            assert!(parse(&invalid).is_err());
        }
    }
    #[test]
    fn uneven_calibration_cli_requires_base_inputs_once_and_every_record() {
        let mut valid = args();
        valid[1] = "calibrate-uneven-grid".to_owned();
        valid.extend(["--base-inputs".to_owned(), "base".to_owned()]);
        let (command, ready, base) = parse_uneven(&valid).unwrap();
        assert_eq!(
            (ready, base),
            (PathBuf::from("ready"), PathBuf::from("base"))
        );
        assert_eq!(command.attempt, "unique");
        // The ordinary route does not accept the new flag, nor the new route
        // the ordinary name.
        let mut ordinary = valid.clone();
        ordinary[1] = "calibrate".to_owned();
        assert!(parse(&ordinary).is_err());
        assert!(parse_uneven(&ordinary).is_err());
        let mut missing = valid.clone();
        missing.truncate(missing.len() - 2);
        assert!(parse_uneven(&missing).is_err());
        let mut twice = valid.clone();
        twice.extend(["--base-inputs".to_owned(), "other".to_owned()]);
        assert!(parse_uneven(&twice).is_err());
        let mut empty = valid.clone();
        let last = empty.len() - 1;
        empty[last] = "--inputs".to_owned();
        assert!(parse_uneven(&empty).is_err());
        for position in [10, 12, 14] {
            let mut missing = valid.clone();
            missing.drain(position..position + 2);
            assert!(parse_uneven(&missing).is_err());
        }
    }

    #[test]
    fn uneven_rerun_cli_requires_the_source_summary_and_every_record() {
        let mut valid = args();
        valid[1] = "rerun-uneven-grid".to_owned();
        valid.extend(
            [
                "--base-inputs",
                "base",
                "--source-summary",
                "source",
                "--rerun-policy",
                "policy",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        let parse_rerun = |arguments: &[String]| parse_rerun(arguments, "rerun-uneven-grid");
        let (command, paths) = parse_rerun(&valid).unwrap();
        assert_eq!(
            (paths.ready, paths.base, paths.source, paths.policy),
            (
                PathBuf::from("ready"),
                PathBuf::from("base"),
                Some(PathBuf::from("source")),
                PathBuf::from("policy")
            )
        );
        assert_eq!(command.attempt, "unique");
        // Neither neighbouring route accepts the rerun's flags or name.
        let mut uneven = valid.clone();
        uneven[1] = "calibrate-uneven-grid".to_owned();
        assert!(parse_uneven(&uneven).is_err());
        assert!(parse_rerun(&uneven).is_err());
        for flag in ["--source-summary", "--base-inputs", "--rerun-policy"] {
            let mut missing = valid.clone();
            let at = missing.iter().position(|arg| arg == flag).unwrap();
            missing.drain(at..at + 2);
            assert!(parse_rerun(&missing).is_err());
            let mut twice = valid.clone();
            twice.extend([flag.to_owned(), "other".to_owned()]);
            assert!(parse_rerun(&twice).is_err());
        }
        for position in [10, 12, 14] {
            let mut missing = valid.clone();
            missing.drain(position..position + 2);
            assert!(parse_rerun(&missing).is_err());
        }
        // The refined route takes the same flags without a source summary,
        // and neither route accepts the other's name or source rule.
        let at = valid
            .iter()
            .position(|arg| arg == "--source-summary")
            .unwrap();
        let mut refined = valid.clone();
        refined.drain(at..at + 2);
        refined[1] = "calibrate-refined-grid".to_owned();
        let parse_refined =
            |arguments: &[String]| super::parse_rerun(arguments, "calibrate-refined-grid");
        let (command, paths) = parse_refined(&refined).unwrap();
        assert_eq!(command.attempt, "unique");
        assert_eq!(paths.source, None);
        assert_eq!(paths.policy, PathBuf::from("policy"));
        assert!(parse_rerun(&refined).is_err());
        let mut with_source = valid.clone();
        with_source[1] = "calibrate-refined-grid".to_owned();
        assert!(parse_refined(&with_source).is_err());
        assert!(parse_refined(&valid).is_err());
        for flag in ["--base-inputs", "--rerun-policy"] {
            let mut missing = refined.clone();
            let at = missing.iter().position(|arg| arg == flag).unwrap();
            missing.drain(at..at + 2);
            assert!(parse_refined(&missing).is_err());
        }
        // The assembly route takes repeated sources and no review record.
        let mut assemble = args()[..10].to_vec();
        assemble[1] = "assemble-uneven-model".to_owned();
        assemble.extend(
            [
                "--base-inputs",
                "base",
                "--source-summary",
                "first",
                "--source-summary",
                "second",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        let (command, base, sources) = parse_assemble(&assemble).unwrap();
        assert_eq!(command.attempt, "unique");
        assert_eq!(base, PathBuf::from("base"));
        assert_eq!(sources, [PathBuf::from("first"), PathBuf::from("second")]);
        for removed in ["--base-inputs", "--source-summary"] {
            let kept: Vec<String> = assemble
                .chunks(2)
                .enumerate()
                .filter(|(index, pair)| *index == 0 || pair[0] != removed)
                .flat_map(|(_, pair)| pair.to_vec())
                .collect();
            assert!(parse_assemble(&kept).is_err(), "{removed}");
        }
        let mut reviewed = assemble.clone();
        reviewed.extend(["--implementation-review".to_owned(), "review".to_owned()]);
        assert!(parse_assemble(&reviewed).is_err());
        assert!(parse_assemble(&valid).is_err());
        // The refined assembly also needs the uneven inputs and the refined
        // runs' summaries; the uneven route refuses both.
        let mut refined = assemble.clone();
        refined[1] = "assemble-refined-model".to_owned();
        refined.extend(
            [
                "--uneven-inputs",
                "uneven",
                "--refined-summary",
                "third",
                "--refined-summary",
                "fourth",
            ]
            .into_iter()
            .map(str::to_owned),
        );
        let (command, paths) = parse_assemble_route(&refined, "assemble-refined-model").unwrap();
        // The aligned route takes the same records under its own name.
        let mut aligned = refined.clone();
        aligned[1] = "assemble-refined-aligned-model".to_owned();
        let (_, aligned_paths) =
            parse_assemble_route(&aligned, "assemble-refined-aligned-model").unwrap();
        assert_eq!(aligned_paths.refined, paths.refined);
        assert!(parse_assemble_route(&aligned, "assemble-refined-model").is_err());
        assert_eq!(command.attempt, "unique");
        assert_eq!(paths.uneven_inputs, Some(PathBuf::from("uneven")));
        assert_eq!(
            paths.sources,
            [PathBuf::from("first"), PathBuf::from("second")]
        );
        assert_eq!(
            paths.refined,
            [PathBuf::from("third"), PathBuf::from("fourth")]
        );
        for removed in ["--uneven-inputs", "--refined-summary", "--source-summary"] {
            let kept: Vec<String> = refined
                .chunks(2)
                .enumerate()
                .filter(|(index, pair)| *index == 0 || pair[0] != removed)
                .flat_map(|(_, pair)| pair.to_vec())
                .collect();
            assert!(
                parse_assemble_route(&kept, "assemble-refined-model").is_err(),
                "{removed}"
            );
        }
        let mut uneven_with_refined = refined.clone();
        uneven_with_refined[1] = "assemble-uneven-model".to_owned();
        assert!(parse_assemble(&uneven_with_refined).is_err());
        assert!(parse_assemble_route(&assemble, "assemble-refined-model").is_err());
        // A run that finished with recorded failures is not reported blocked.
        let line = recorded_failure_diagnostic("first\nfailure");
        assert!(line.starts_with("cell_current calibrate first recorded failure: "));
        assert!(!line.contains('\n') && !line.contains("blocked"));
    }
}
