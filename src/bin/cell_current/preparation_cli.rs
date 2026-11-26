use super::*;
use droop::cell_current::{
    publish_native_bounded_recovery_diagnostic, publish_native_five_case_probe,
    publish_native_full51_precision_diagnostic, publish_native_nand_baseline_probe,
    publish_native_preparation_diagnostic, publish_native_preparation_precision_probe,
    publish_native_preparation_qualification, publish_native_settling_probe,
    publish_native_uneven_grid_pilot, PreparationDiagnosticPublication,
};

pub(super) fn main(arguments: &[String]) -> ExitCode {
    let route = arguments.get(1).map(String::as_str).unwrap_or("");
    match run(arguments) {
        Ok(result) => {
            println!(
                "{} {}",
                match (route, result.is_complete()) {
                    ("probe-uneven-grid-pilot", false) if result.is_finished_with_failures() => {
                        "PILOT_FINISHED_WITH_FAILURES"
                    }
                    ("probe-settling", true) => "PROBE_COMPLETE",
                    ("probe-settling", false) if result.is_finished_with_failures() => {
                        "PROBE_FINISHED_WITH_FAILURES"
                    }
                    ("probe-settling", false) => "PROBE_BLOCKED",
                    ("diagnose-full51-precision", true) => "FULL51_PRECISION_COMPLETE",
                    ("diagnose-full51-precision", false) => "FULL51_PRECISION_BLOCKED",
                    ("probe-uneven-grid-pilot", true) => "PILOT_COMPLETE",
                    ("probe-uneven-grid-pilot", false) => "PILOT_BLOCKED",
                    ("probe-source-point-five-case", true) => "FIVE_CASE_PROBE_COMPLETE",
                    ("probe-source-point-five-case", false) => "FIVE_CASE_PROBE_BLOCKED",
                    ("diagnose-bounded-recovery", true) => "RECOVERY_DIAGNOSTIC_COMPLETE",
                    ("diagnose-bounded-recovery", false) => "RECOVERY_DIAGNOSTIC_BLOCKED",
                    ("probe-preparation-precision", true) => "PRECISION_PROBE_COMPLETE",
                    ("probe-preparation-precision", false) => "PRECISION_PROBE_BLOCKED",
                    ("probe-nand-baseline", true) => "NAND_BASELINE_PROBE_COMPLETE",
                    ("probe-nand-baseline", false) => "NAND_BASELINE_PROBE_BLOCKED",
                    ("qualify-preparation", true) => "QUALIFICATION_COMPLETE",
                    ("qualify-preparation", false) => "QUALIFICATION_BLOCKED",
                    (_, true) => "DIAGNOSTIC_COMPLETE",
                    (_, false) => "DIAGNOSTIC_BLOCKED",
                },
                result.attempt_label()
            );
            if let Some(detail) = result.failure_detail() {
                // This is a private operator diagnostic. JSON quoting prevents
                // tool text from injecting terminal controls or extra lines.
                eprintln!("{}", serde_json::json!(detail));
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            // All text remains controlled; the shared reader/parser never
            // exposes source paths or raw simulator output in these fields.
            eprintln!(
                "cell_current {} failed: stage={} code={}: {}",
                route,
                error.stage.name(),
                error.code,
                error.message
            );
            ExitCode::from(2)
        }
    }
}

fn run(arguments: &[String]) -> Result<PreparationDiagnosticPublication, CliError> {
    let route = arguments.get(1).map(String::as_str).unwrap_or("");
    let (command, ready_path) = calibration_cli::parse_for(arguments, route)?;
    let ready = read_bounded_regular(&ready_path, 8 * 1024 * 1024)
        .map_err(|error| CliError::read(Stage::ReadinessEvidence, error))?;
    let manifest = read_bounded_regular(&command.inputs, MAX_MANIFEST_FILE_BYTES)
        .map_err(|error| CliError::read(Stage::Manifest, error))?;
    let inputs = load_inputs(&manifest, &command.input_root)
        .map_err(|error| CliError::domain(Stage::Manifest, error))?;
    // Preserve the approved indented full51 profile. The library permits only
    // its exact 7,303,986-byte hash above 4 MiB; all other routes keep 4 MiB.
    let profile_limit = if route == "diagnose-full51-precision" {
        7_303_986
    } else {
        MAX_PROFILE_FILE_BYTES
    };
    let profile = read_bounded_regular(&command.profile, profile_limit)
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
    let publish = match route {
        "diagnose-full51-precision" => publish_native_full51_precision_diagnostic,
        "diagnose-bounded-recovery" => publish_native_bounded_recovery_diagnostic,
        "probe-source-point-five-case" => publish_native_five_case_probe,
        // `--profile` is the candidate54 calibration profile; the pilot
        // profile is derived from it inside the route.
        "probe-uneven-grid-pilot" => publish_native_uneven_grid_pilot,
        "probe-settling" => publish_native_settling_probe,
        "qualify-preparation" => publish_native_preparation_qualification,
        "probe-preparation-precision" => publish_native_preparation_precision_probe,
        "probe-nand-baseline" => publish_native_nand_baseline_probe,
        _ => publish_native_preparation_diagnostic,
    };
    publish(&inputs, &profile, &command.attempt, &ready, &issue, &review)
        .map_err(|error| {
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
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparation_cli_requires_review_readiness_issue_and_fixed_inventory() {
        let args: Vec<String> = [
            "cell_current",
            "diagnose-preparation",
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
        .collect();
        assert!(calibration_cli::parse_for(&args, "diagnose-preparation").is_ok());
        for position in [10, 12, 14] {
            let mut bad = args.clone();
            bad.drain(position..position + 2);
            assert!(calibration_cli::parse_for(&bad, "diagnose-preparation").is_err());
        }
        for flag in ["--subset", "--guard", "--limit", "--resume", "--overwrite"] {
            let mut bad = args.clone();
            bad.extend([flag.to_owned(), "value".to_owned()]);
            assert!(calibration_cli::parse_for(&bad, "diagnose-preparation").is_err());
        }
    }
    #[test]
    fn qualification_and_precision_cli_require_records_and_reject_overrides() {
        for route in [
            "qualify-preparation",
            "probe-preparation-precision",
            "diagnose-bounded-recovery",
            "probe-source-point-five-case",
            "probe-uneven-grid-pilot",
            "probe-settling",
            "diagnose-full51-precision",
        ] {
            let args: Vec<String> = [
                "cell_current",
                route,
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
            .collect();
            assert!(calibration_cli::parse_for(&args, route).is_ok());
            assert!(calibration_cli::parse_for(&args, "diagnose-preparation").is_err());
            for position in [10, 12, 14] {
                let mut bad = args.clone();
                bad.drain(position..position + 2);
                assert!(calibration_cli::parse_for(&bad, route).is_err());
            }
            for flag in ["--subset", "--guard", "--limit", "--resume", "--overwrite"] {
                let mut bad = args.clone();
                bad.extend([flag.to_owned(), "value".to_owned()]);
                assert!(calibration_cli::parse_for(&bad, route).is_err());
            }
        }
    }
}
