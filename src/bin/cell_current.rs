// Purpose: Runs bounded readiness inputs and reports safe, stage-specific CLI failures.

#[path = "cell_current/acceptance_preparation_cli.rs"]
mod acceptance_preparation_cli;
#[path = "cell_current/calibration_cli.rs"]
mod calibration_cli;
#[path = "cell_current/native_acceptance_cli.rs"]
mod native_acceptance_cli;
#[path = "cell_current/preparation_cli.rs"]
mod preparation_cli;

use droop::cell_current::{
    load_inputs, parse_profile, publish_readiness, Error, Readiness, ReadinessPublication,
};
use std::{
    env, fmt,
    fs::OpenOptions,
    io::{self, Read},
    path::{Path, PathBuf},
    process::ExitCode,
};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

const MAX_MANIFEST_FILE_BYTES: usize = 1024 * 1024;
const MAX_PROFILE_FILE_BYTES: usize = 4 * 1024 * 1024;
const MAX_ATTEMPT_ISSUE_STATUS_FILE_BYTES: usize = 64 * 1024;
const MAX_IMPLEMENTATION_REVIEW_FILE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReadinessCli {
    inputs: PathBuf,
    profile: PathBuf,
    input_root: PathBuf,
    attempt: String,
    attempt_issue_status: Option<PathBuf>,
    implementation_review: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Arguments,
    Manifest,
    Profile,
    AttemptIssueStatus,
    ImplementationReview,
    ReadinessEvidence,
    Publication,
}

impl Stage {
    // Keep diagnostic stage names independent of Rust debug formatting.
    fn name(self) -> &'static str {
        match self {
            Self::Arguments => "arguments",
            Self::Manifest => "manifest",
            Self::Profile => "profile",
            Self::AttemptIssueStatus => "attempt_issue_status",
            Self::ImplementationReview => "implementation_review",
            Self::ReadinessEvidence => "readiness_evidence",
            Self::Publication => "publication",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliError {
    stage: Stage,
    code: &'static str,
    message: &'static str,
}

impl CliError {
    // Store only controlled text; input paths and parser messages may contain secrets.
    fn new(stage: Stage, code: &'static str, message: &'static str) -> Self {
        Self {
            stage,
            code,
            message,
        }
    }

    // Report a useful I/O category without including the raw OS error or path.
    fn read(stage: Stage, error: io::Error) -> Self {
        let (code, message) = match error.kind() {
            io::ErrorKind::NotFound => (
                "file_not_found",
                "input file was not found; check the file argument",
            ),
            io::ErrorKind::PermissionDenied => (
                "permission_denied",
                "input file cannot be read with current permissions",
            ),
            io::ErrorKind::InvalidInput => {
                ("invalid_file", "input must be a readable regular file")
            }
            io::ErrorKind::InvalidData => (
                "file_size_invalid",
                "input file exceeds its byte cap or supported length",
            ),
            _ => (
                "file_read_failed",
                "could not read input file; check file type, symlinks, and accessibility",
            ),
        };
        Self::new(stage, code, message)
    }

    // Preserve error categories and selected exact admission reasons, never arbitrary detail.
    fn domain(stage: Stage, error: Error) -> Self {
        let (code, message) = match error {
            Error::Approval(message) => match message.as_str() {
                "R2 readiness requires a bounded attempt-time issue-status record" => (
                    "issue_status_required", "R2 readiness requires --attempt-issue-status and --implementation-review"),
                "R2 readiness requires a bounded independent implementation-review record" => (
                    "implementation_review_required", "R2 readiness requires --implementation-review"),
                "historical R1 readiness rejects R2-only issue-status or implementation-review records" => (
                    "records_not_allowed", "historical R1 readiness does not accept R2 approval records"),
                "review format 2 requires one independent review and a complete run identity; legacy review semantics cannot be changed" => (
                    "review_format_invalid", "version 2 requires reviewer=independent and a complete run_identity; keep historical records in their original format"),
                "reviewed run input, profile, or native tool identity does not match" => (
                    "run_identity_mismatch", "manifest, profile, or native-tool hash differs from the reviewed record; use the exact reviewed inputs"),
                "reviewed readiness executable identity does not match" => (
                    "runner_identity_mismatch", "runner bytes differ from the reviewed record; use the exact reviewed build"),
                "reviewed readiness executable size or file type does not match" => (
                    "runner_file_mismatch", "runner file type or size differs from the reviewed record"),
                _ => ("admission_rejected", "readiness admission failed; check approval records, input bindings, and repository state"),
            },
            Error::Input(_) => match stage {
                Stage::Manifest => ("inputs_invalid", "manifest or source verification failed; check JSON, required fields, source files, and hashes"),
                Stage::Profile => ("profile_invalid", "reference profile validation failed; check JSON, required fields, limits, and input bindings"),
                _ => ("input_invalid", "readiness input validation failed"),
            },
            Error::Evidence(_) => ("evidence_failed", "could not publish readiness evidence; check attempt uniqueness and output storage"),
            Error::Process(_) => ("process_failed", "readiness process failed; check required tools and resource bounds"),
            Error::Case(_) => ("case_invalid", "readiness case validation failed"),
            Error::Trace(_) => ("trace_invalid", "readiness trace validation failed"),
            Error::Numeric(_) => ("numeric_invalid", "readiness numerical validation failed"),
        };
        Self::new(stage, code, message)
    }
}

impl fmt::Display for CliError {
    // Use one stable diagnostic line without exposing untrusted error details.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "cell_current readiness failed: stage={} code={}: {}",
            self.stage.name(),
            self.code,
            self.message
        )
    }
}

// Keep the success protocol on stdout and diagnostic failures on stderr with exit 2.
fn main() -> ExitCode {
    let args = env::args().collect::<Vec<_>>();
    if args.get(1).map(String::as_str) == Some("calibrate") {
        return calibration_cli::main(&args);
    }
    if args.get(1).map(String::as_str) == Some("calibrate-uneven-grid") {
        return calibration_cli::uneven_main(&args);
    }
    if args.get(1).map(String::as_str) == Some("rerun-uneven-grid") {
        return calibration_cli::rerun_main(&args);
    }
    if args.get(1).map(String::as_str) == Some("calibrate-refined-grid") {
        return calibration_cli::refined_main(&args);
    }
    if args.get(1).map(String::as_str) == Some("assemble-uneven-model") {
        return calibration_cli::assemble_main(&args);
    }
    if args.get(1).map(String::as_str) == Some("assemble-refined-model") {
        return calibration_cli::assemble_refined_main(&args);
    }
    if args.get(1).map(String::as_str) == Some("assemble-refined-aligned-model") {
        return calibration_cli::assemble_refined_aligned_main(&args);
    }
    if matches!(
        args.get(1).map(String::as_str),
        Some(
            "diagnose-preparation"
                | "qualify-preparation"
                | "probe-preparation-precision"
                | "probe-nand-baseline"
                | "diagnose-bounded-recovery"
                | "probe-source-point-five-case"
                | "probe-uneven-grid-pilot"
                | "probe-settling"
                | "diagnose-full51-precision"
        )
    ) {
        return preparation_cli::main(&args);
    }
    if matches!(
        args.get(1).map(String::as_str),
        Some(
            "prepare-acceptance"
                | "prepare-acceptance54"
                | "prepare-acceptance54-outer-twelfths"
                | "prepare-acceptance-uneven"
                | "prepare-acceptance-uneven-lower"
                | "prepare-acceptance-refined"
        )
    ) {
        return acceptance_preparation_cli::main(&args);
    }
    if matches!(
        args.get(1).map(String::as_str),
        Some("accept" | "check-acceptance54")
    ) {
        return native_acceptance_cli::main(&args);
    }
    match run(args) {
        Ok(publication) => {
            println!(
                "{}",
                success_line(publication.outcome(), publication.attempt_label())
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

// Read the same bounded inputs in the same order before invoking readiness admission.
fn run<I, S>(arguments: I) -> Result<ReadinessPublication, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let command = parse_cli(arguments)?;
    let input_bytes = read_bounded_regular(&command.inputs, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let inputs = load_inputs(&input_bytes, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    let profile_bytes = read_bounded_regular(&command.profile, MAX_PROFILE_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Profile, error))?;
    let profile = parse_profile(&profile_bytes, &inputs)
        .map_err(|error| CliError::domain(Stage::Profile, error))?;
    let attempt_issue_status = command
        .attempt_issue_status
        .as_ref()
        .map(|path| read_bounded_regular(path, MAX_ATTEMPT_ISSUE_STATUS_FILE_BYTES))
        .transpose()
        .map_err(|error| CliError::read(Stage::AttemptIssueStatus, error))?;
    let implementation_review = command
        .implementation_review
        .as_ref()
        .map(|path| read_bounded_regular(path, MAX_IMPLEMENTATION_REVIEW_FILE_BYTES))
        .transpose()
        .map_err(|error| CliError::read(Stage::ImplementationReview, error))?;
    publish_readiness(
        &inputs,
        &profile,
        &command.attempt,
        attempt_issue_status.as_deref(),
        implementation_review.as_deref(),
    )
    .map_err(|error| CliError::domain(Stage::Publication, error))
}

// Preserve the two-field success protocol for both readiness outcomes.
fn success_line(readiness: Readiness, label: &str) -> String {
    let name = match readiness {
        Readiness::Ready => "READY",
        Readiness::Blocked => "BLOCKED",
    };
    format!("{name} {label}")
}

// Accept only the fixed readiness flags and return safe context for argument mistakes.
fn parse_cli<I, S>(arguments: I) -> Result<ReadinessCli, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let invalid_command = || {
        CliError::new(
            Stage::Arguments,
            "invalid_command",
            "expected the readiness command",
        )
    };
    let missing_value = || {
        CliError::new(
            Stage::Arguments,
            "missing_value",
            "each flag requires a nonempty value that does not start with --",
        )
    };
    let mut arguments = arguments.into_iter();
    let _program = arguments.next().ok_or_else(invalid_command)?;
    if arguments.next().as_ref().map(AsRef::as_ref) != Some("readiness") {
        return Err(invalid_command());
    }

    let mut inputs = None;
    let mut profile = None;
    let mut input_root = None;
    let mut attempt = None;
    let mut attempt_issue_status = None;
    let mut implementation_review = None;
    while let Some(flag) = arguments.next() {
        let flag = flag.as_ref();
        let value = arguments.next().ok_or_else(missing_value)?;
        let value = value.as_ref();
        if value.is_empty() || value.starts_with("--") {
            return Err(missing_value());
        }
        let slot = match flag {
            "--inputs" => &mut inputs,
            "--profile" => &mut profile,
            "--input-root" => &mut input_root,
            "--attempt" => &mut attempt,
            "--attempt-issue-status" => &mut attempt_issue_status,
            "--implementation-review" => &mut implementation_review,
            _ => return Err(CliError::new(Stage::Arguments, "unknown_flag", "unsupported flag; expected --inputs, --profile, --input-root, --attempt, --attempt-issue-status, or --implementation-review")),
        };
        if slot.replace(value.to_owned()).is_some() {
            return Err(CliError::new(
                Stage::Arguments,
                "duplicate_flag",
                "each readiness flag may appear only once",
            ));
        }
    }

    let attempt = attempt.ok_or_else(|| {
        CliError::new(
            Stage::Arguments,
            "missing_flag",
            "missing required --attempt",
        )
    })?;
    if !valid_attempt_label(&attempt) {
        return Err(CliError::new(Stage::Arguments, "invalid_attempt", "--attempt must be 1-128 ASCII letters, digits, dots, underscores, or hyphens, excluding . and .."));
    }
    if attempt_issue_status.is_some() != implementation_review.is_some() {
        return Err(CliError::new(
            Stage::Arguments,
            "incomplete_records",
            "--attempt-issue-status and --implementation-review must be supplied together",
        ));
    }

    Ok(ReadinessCli {
        inputs: PathBuf::from(inputs.ok_or_else(|| {
            CliError::new(
                Stage::Arguments,
                "missing_flag",
                "missing required --inputs",
            )
        })?),
        profile: PathBuf::from(profile.ok_or_else(|| {
            CliError::new(
                Stage::Arguments,
                "missing_flag",
                "missing required --profile",
            )
        })?),
        input_root: PathBuf::from(input_root.ok_or_else(|| {
            CliError::new(
                Stage::Arguments,
                "missing_flag",
                "missing required --input-root",
            )
        })?),
        attempt,
        attempt_issue_status: attempt_issue_status.map(PathBuf::from),
        implementation_review: implementation_review.map(PathBuf::from),
    })
}

/// Mirrors the descriptor-anchored attempt allocation policy before this
/// fixed CLI reads source bytes or creates the immutable attempt directory.
fn valid_attempt_label(label: &str) -> bool {
    !label.is_empty()
        && label != "."
        && label != ".."
        && label.len() <= 128
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

// Reject symlinks, nonregular files, and inputs exceeding the existing byte caps.
fn read_bounded_regular(path: &Path, maximum_bytes: usize) -> io::Result<Vec<u8>> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "readiness input must be a regular file",
        ));
    }
    let maximum_bytes_u64 = u64::try_from(maximum_bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid file byte cap"))?;
    if metadata.len() > maximum_bytes_u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "readiness input exceeds its byte cap",
        ));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(metadata.len()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "readiness input length overflows usize",
        )
    })?);
    file.by_ref()
        .take(maximum_bytes_u64.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > maximum_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "readiness input exceeds its byte cap",
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{parse_cli, read_bounded_regular, success_line, CliError, Stage};
    use droop::cell_current::{parse_inputs, parse_profile, publish_readiness, Error, Readiness};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn readiness_cli_accepts_only_the_fixed_required_flags_once() {
        let command = parse_cli([
            "cell_current",
            "readiness",
            "--inputs",
            "manifest.json",
            "--profile",
            "profile.json",
            "--input-root",
            "native-inputs",
            "--attempt",
            "readiness-1",
        ])
        .expect("the fixed readiness command parses");

        assert_eq!(command.inputs.to_string_lossy(), "manifest.json");
        assert_eq!(command.profile.to_string_lossy(), "profile.json");
        assert_eq!(command.input_root.to_string_lossy(), "native-inputs");
        assert_eq!(command.attempt, "readiness-1");
        assert_eq!(command.attempt_issue_status, None);
        assert_eq!(command.implementation_review, None);

        let r2_command = parse_cli([
            "cell_current",
            "readiness",
            "--inputs",
            "manifest.json",
            "--profile",
            "profile.json",
            "--input-root",
            "native-inputs",
            "--attempt",
            "readiness-2",
            "--attempt-issue-status",
            "attempt-status.json",
            "--implementation-review",
            "independent-review.json",
        ])
        .expect("the fixed R2 record-path pair parses");
        assert_eq!(
            r2_command.attempt_issue_status.as_deref(),
            Some(std::path::Path::new("attempt-status.json"))
        );
        assert_eq!(
            r2_command.implementation_review.as_deref(),
            Some(std::path::Path::new("independent-review.json"))
        );

        for malformed in [
            vec!["cell_current", "readiness", "--inputs", "manifest.json"],
            vec![
                "cell_current",
                "calibration",
                "--inputs",
                "manifest.json",
                "--profile",
                "profile.json",
                "--input-root",
                "native-inputs",
                "--attempt",
                "readiness-1",
            ],
            vec![
                "cell_current",
                "readiness",
                "--inputs",
                "manifest.json",
                "--profile",
                "profile.json",
                "--input-root",
                "native-inputs",
                "--attempt",
                "readiness-1",
                "--output-root",
                "elsewhere",
            ],
            vec![
                "cell_current",
                "readiness",
                "--inputs",
                "manifest.json",
                "--inputs",
                "other.json",
                "--profile",
                "profile.json",
                "--input-root",
                "native-inputs",
                "--attempt",
                "readiness-1",
            ],
            vec![
                "cell_current",
                "readiness",
                "--inputs",
                "manifest.json",
                "--profile",
                "profile.json",
                "--input-root",
                "native-inputs",
                "--attempt",
                "../not-an-attempt",
            ],
            vec![
                "cell_current",
                "readiness",
                "--inputs",
                "manifest.json",
                "--profile",
                "profile.json",
                "--input-root",
                "native-inputs",
                "--attempt",
                "readiness-2",
                "--attempt-issue-status",
                "attempt-status.json",
            ],
        ] {
            assert!(parse_cli(malformed).is_err());
        }

        for label in [
            ".",
            "..",
            "nested/label",
            "has space",
            "$shell",
            "nonascii-µ",
        ] {
            assert!(parse_cli([
                "cell_current",
                "readiness",
                "--inputs",
                "manifest.json",
                "--profile",
                "profile.json",
                "--input-root",
                "native-inputs",
                "--attempt",
                label,
            ])
            .is_err());
        }
        let too_long = "a".repeat(129);
        assert!(parse_cli([
            "cell_current",
            "readiness",
            "--inputs",
            "manifest.json",
            "--profile",
            "profile.json",
            "--input-root",
            "native-inputs",
            "--attempt",
            &too_long,
        ])
        .is_err());
    }

    #[test]
    fn bounded_cli_reader_rejects_overflow_and_symlinks() {
        let root = TestRoot::new();
        let regular = root.path.join("regular.json");
        fs::write(&regular, b"{}").expect("write bounded regular input");
        assert_eq!(
            read_bounded_regular(&regular, 2).expect("read exactly capped regular input"),
            b"{}"
        );

        let oversized = root.path.join("oversized.json");
        fs::write(&oversized, b"{}!").expect("write oversized input");
        assert!(read_bounded_regular(&oversized, 2).is_err());

        #[cfg(unix)]
        {
            let link = root.path.join("linked.json");
            std::os::unix::fs::symlink(&regular, &link)
                .expect("make a symlink that the fixed reader must not follow");
            assert!(read_bounded_regular(&link, 2).is_err());
        }
    }

    // Parser failures must identify the profile without echoing arbitrary JSON tokens.
    #[test]
    fn malformed_profile_diagnostic_omits_parser_content() {
        let inputs = parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r1.json"
        ))
        .expect("parse existing R1 manifest without native source reads");
        let error = parse_profile(br#"{"secret-profile-token": "private-value"}"#, &inputs)
            .expect_err("incomplete profile must fail");
        let diagnostic = CliError::domain(Stage::Profile, error).to_string();
        assert!(diagnostic.contains("stage=profile code=profile_invalid"));
        assert!(!diagnostic.contains("secret-profile-token"));
        assert!(!diagnostic.contains("private-value"));
    }

    // Exercise the real R1 admission gate without creating evidence or launching tools.
    #[test]
    fn admission_diagnostic_explains_disallowed_records() {
        let inputs = parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r1.json"
        ))
        .expect("parse existing R1 manifest");
        let profile = parse_profile(
            include_bytes!("../../fixtures/cell-current/reference-profile-r1-provisional.json"),
            &inputs,
        )
        .expect("parse existing R1 profile");
        let error = publish_readiness(
            &inputs,
            &profile,
            "diagnostic-only",
            Some(b"secret"),
            Some(b"secret"),
        )
        .expect_err("R1 must reject R2 records before publication");
        let diagnostic = CliError::domain(Stage::Publication, error).to_string();
        assert!(diagnostic.contains("stage=publication code=records_not_allowed"));
        assert!(diagnostic.contains("historical R1 readiness does not accept R2 approval records"));
        assert!(!diagnostic.contains("secret"));
    }

    // Unknown domain details are untrusted, including newlines and private paths.
    #[test]
    fn domain_diagnostics_never_echo_untrusted_details() {
        let secret = "private-token\n/secret/input.json";
        for error in [
            Error::Input(secret.into()),
            Error::Approval(secret.into()),
            Error::Case(secret.into()),
            Error::Process(secret.into()),
            Error::Trace(secret.into()),
            Error::Numeric(secret.into()),
            Error::Evidence(secret.into()),
        ] {
            let diagnostic = CliError::domain(Stage::Publication, error).to_string();
            assert!(!diagnostic.contains(secret));
            assert!(!diagnostic.contains('\n'));
        }
        let required = CliError::domain(
            Stage::Publication,
            Error::Approval(
                "R2 readiness requires a bounded attempt-time issue-status record".into(),
            ),
        );
        assert_eq!(required.code, "issue_status_required");
        assert!(required.message.contains("--attempt-issue-status"));
        for (message, code) in [
            (
                "reviewed run input, profile, or native tool identity does not match",
                "run_identity_mismatch",
            ),
            (
                "reviewed readiness executable identity does not match",
                "runner_identity_mismatch",
            ),
            (
                "reviewed readiness executable size or file type does not match",
                "runner_file_mismatch",
            ),
        ] {
            assert_eq!(
                CliError::domain(Stage::Publication, Error::Approval(message.into())).code,
                code
            );
        }
    }

    // Both successful outcomes retain their original case and single-space separator.
    #[test]
    fn success_protocol_is_unchanged() {
        assert_eq!(
            success_line(Readiness::Ready, "attempt-1"),
            "READY attempt-1"
        );
        assert_eq!(
            success_line(Readiness::Blocked, "attempt-2"),
            "BLOCKED attempt-2"
        );
    }

    struct TestRoot {
        path: PathBuf,
    }

    impl TestRoot {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock is after the Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "powerscope-cell-current-cli-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).expect("create disposable CLI test root");
            Self { path }
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}
