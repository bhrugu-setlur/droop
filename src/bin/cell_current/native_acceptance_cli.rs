//! Exact candidate54 scope only. Trusted authority has no CLI argument.
use super::*;
use droop::cell_current::{
    publish_native_full54_acceptance, verify_native_full54_plan, NativeAcceptancePaths,
};
fn parse(args: &[String]) -> Result<std::collections::BTreeMap<&str, PathBuf>, ()> {
    if args.len() != 12 || !matches!(args[1].as_str(), "accept" | "check-acceptance54") {
        return Err(());
    }
    let mut values = std::collections::BTreeMap::new();
    for pair in args[2..].chunks_exact(2) {
        if ![
            "--bundle",
            "--input-root",
            "--candidate",
            "--predictions",
            "--calibration-archive",
        ]
        .contains(&pair[0].as_str())
            || pair[1].is_empty()
            || pair[1].starts_with("--")
            || values
                .insert(pair[0].as_str(), PathBuf::from(&pair[1]))
                .is_some()
        {
            return Err(());
        }
    }
    Ok(values)
}
pub(super) fn main(args: &[String]) -> ExitCode {
    let paths = match parse(args) {
        Ok(paths) => paths,
        Err(_) => {
            println!("acceptance INVALID");
            eprintln!("cell_current accept failed: stage=arguments code=acceptance_not_ready: expected complete candidate54 bundle and retained data paths; approval flags, subsets and resume are forbidden");
            return ExitCode::from(2);
        }
    };
    let paths = NativeAcceptancePaths {
        bundle: &paths["--bundle"],
        input_root: &paths["--input-root"],
        candidate: &paths["--candidate"],
        predictions: &paths["--predictions"],
        calibration_archive: &paths["--calibration-archive"],
    };
    if args[1] == "check-acceptance54" {
        match verify_native_full54_plan(&paths) {
            Ok(bytes) => {
                use std::io::Write;
                if io::stdout().lock().write_all(&bytes).is_ok() {
                    return ExitCode::SUCCESS;
                }
            }
            Err(error) => eprintln!("cell_current acceptance check failed: {error}"),
        }
        return ExitCode::from(2);
    }
    match publish_native_full54_acceptance(&paths) {
        Ok(code) => {
            println!(
                "acceptance {}",
                match code {
                    0 => "PASS",
                    1 => "FAIL",
                    _ => "INVALID",
                }
            );
            ExitCode::from(code as u8)
        }
        Err(_) => {
            println!("acceptance INVALID");
            eprintln!("cell_current accept failed: stage=admission_or_execution code=acceptance_refused: required authority, identity, resource or evidence check failed; preserve any consumed attempt and do not retry");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn args() -> Vec<String> {
        [
            "cell_current",
            "accept",
            "--bundle",
            "bundle",
            "--input-root",
            "inputs",
            "--candidate",
            "candidate",
            "--predictions",
            "predictions",
            "--calibration-archive",
            "archive",
        ]
        .map(str::to_owned)
        .to_vec()
    }
    #[test]
    fn native_scope_cannot_supply_authority_or_weaken_the_catalogue() {
        assert!(parse(&args()).is_ok());
        for flag in [
            "--approve",
            "--approval",
            "--review-sha256",
            "--runner",
            "--condition",
            "--resume",
            "--retry",
            "--authority-root",
            "--attempt",
        ] {
            let mut v = args();
            v[2] = flag.into();
            assert!(parse(&v).is_err());
        }
        let mut v = args();
        v[4] = "--bundle".into();
        assert!(parse(&v).is_err());
        let mut v = args();
        v.pop();
        assert!(parse(&v).is_err());
    }
}
