//! Read-only candidate preflight. These commands cannot launch references.
use super::*;
use droop::cell_current::{
    verify_full53_acceptance_preparation, verify_full54_acceptance_preparation,
    verify_full54_outer_twelfths_acceptance_preparation, verify_refined_acceptance_preparation,
    verify_uneven_acceptance_preparation,
};

const UNEVEN_FLAGS: [&str; 7] = [
    "--inputs",
    "--base-inputs",
    "--input-root",
    "--calibration-profile",
    "--candidate",
    "--predictions",
    "--calibration-archive",
];

/// `prepare-acceptance-uneven` (the October 28 set),
/// `prepare-acceptance-uneven-lower` (the fresh set) or
/// `prepare-acceptance-refined` (the refined grid's drawn set, with the
/// refined-grid inputs): the grid's inputs, candidate54's fine-grid inputs
/// and profile, the assembled model, the saved predictions and a directory of
/// the model's calibration source summaries.
fn parse_uneven(args: &[String]) -> Result<Vec<PathBuf>, &'static str> {
    if !matches!(
        args.get(1).map(String::as_str),
        Some(
            "prepare-acceptance-uneven"
                | "prepare-acceptance-uneven-lower"
                | "prepare-acceptance-refined"
        )
    ) || args.len() != 2 + 2 * UNEVEN_FLAGS.len()
    {
        return Err("expected exactly --inputs, --base-inputs, --input-root, --calibration-profile, --candidate, --predictions and --calibration-archive");
    }
    let mut flags = std::collections::BTreeMap::new();
    for pair in args[2..].chunks_exact(2) {
        if !UNEVEN_FLAGS.contains(&pair[0].as_str())
            || pair[1].is_empty()
            || pair[1].starts_with("--")
            || flags
                .insert(pair[0].as_str(), PathBuf::from(&pair[1]))
                .is_some()
        {
            return Err("unknown, duplicate or missing preparation argument");
        }
    }
    UNEVEN_FLAGS
        .iter()
        .map(|flag| flags.remove(flag).ok_or("missing preparation argument"))
        .collect()
}

fn uneven_main(args: &[String]) -> Result<Vec<u8>, String> {
    let paths = parse_uneven(args)?;
    let read = |path: &PathBuf, what: &str| {
        read_bounded_regular(path, MAX_MANIFEST_FILE_BYTES)
            .map_err(|error| format!("could not read {what}: {error}"))
    };
    let inputs = load_inputs(&read(&paths[0], "inputs")?, &paths[2])
        .map_err(|error| format!("input snapshot validation failed: {error}"))?;
    let base_inputs = load_inputs(&read(&paths[1], "base inputs")?, &paths[2])
        .map_err(|error| format!("base input snapshot validation failed: {error}"))?;
    let bytes = read_bounded_regular(&paths[3], MAX_PROFILE_FILE_BYTES)
        .map_err(|error| format!("could not read calibration profile: {error}"))?;
    let base = parse_profile(&bytes, &base_inputs)
        .map_err(|error| format!("calibration profile validation failed: {error}"))?;
    if args[1] == "prepare-acceptance-refined" {
        return verify_refined_acceptance_preparation(
            &inputs,
            &base_inputs,
            &base,
            &paths[4],
            &paths[5],
            &paths[6],
        )
        .map_err(|error| {
            format!("model, predictions, sources or decks failed verification: {error}")
        });
    }
    verify_uneven_acceptance_preparation(
        &inputs,
        &base_inputs,
        &base,
        &paths[4],
        &paths[5],
        &paths[6],
        args[1] == "prepare-acceptance-uneven-lower",
    )
    .map_err(|error| format!("model, predictions, sources or decks failed verification: {error}"))
}

struct Paths {
    inputs: PathBuf,
    input_root: PathBuf,
    profile: PathBuf,
    candidate: PathBuf,
    predictions: PathBuf,
}

fn parse(args: &[String]) -> Result<Paths, &'static str> {
    if !matches!(
        args.get(1).map(String::as_str),
        Some("prepare-acceptance" | "prepare-acceptance54" | "prepare-acceptance54-outer-twelfths")
    ) || args.len() != 12
    {
        return Err("expected exactly --inputs, --input-root, --calibration-profile, --candidate and --predictions");
    }
    let mut flags = std::collections::BTreeMap::new();
    for pair in args[2..].chunks_exact(2) {
        if ![
            "--inputs",
            "--input-root",
            "--calibration-profile",
            "--candidate",
            "--predictions",
        ]
        .contains(&pair[0].as_str())
            || pair[1].is_empty()
            || pair[1].starts_with("--")
            || flags
                .insert(pair[0].as_str(), PathBuf::from(&pair[1]))
                .is_some()
        {
            return Err("unknown, duplicate or missing preparation argument");
        }
    }
    Ok(Paths {
        inputs: flags.remove("--inputs").ok_or("missing inputs")?,
        input_root: flags.remove("--input-root").ok_or("missing input root")?,
        profile: flags
            .remove("--calibration-profile")
            .ok_or("missing calibration profile")?,
        candidate: flags.remove("--candidate").ok_or("missing candidate")?,
        predictions: flags.remove("--predictions").ok_or("missing predictions")?,
    })
}

pub(super) fn main(args: &[String]) -> ExitCode {
    if matches!(
        args.get(1).map(String::as_str),
        Some(
            "prepare-acceptance-uneven"
                | "prepare-acceptance-uneven-lower"
                | "prepare-acceptance-refined"
        )
    ) {
        return match uneven_main(args) {
            Ok(bytes) => {
                use std::io::Write;
                if io::stdout().lock().write_all(&bytes).is_err() {
                    return ExitCode::from(2);
                }
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("cell_current {} failed: {message}", args[1]);
                ExitCode::from(2)
            }
        };
    }
    let result = (|| {
        let paths = parse(args)?;
        let manifest = read_bounded_regular(&paths.inputs, MAX_MANIFEST_FILE_BYTES)
            .map_err(|_| "could not read inputs")?;
        let inputs = load_inputs(&manifest, &paths.input_root)
            .map_err(|_| "input snapshot validation failed")?;
        let bytes = read_bounded_regular(&paths.profile, MAX_PROFILE_FILE_BYTES)
            .map_err(|_| "could not read calibration profile")?;
        let profile =
            parse_profile(&bytes, &inputs).map_err(|_| "calibration profile validation failed")?;
        let verify = match args[1].as_str() {
            "prepare-acceptance54" => verify_full54_acceptance_preparation,
            "prepare-acceptance54-outer-twelfths" => {
                verify_full54_outer_twelfths_acceptance_preparation
            }
            _ => verify_full53_acceptance_preparation,
        };
        verify(&inputs, &profile, &paths.candidate, &paths.predictions)
            .map_err(|_| "candidate, original predictions or proposed decks failed verification")
    })();
    match result {
        Ok(bytes) => {
            use std::io::Write;
            if io::stdout().lock().write_all(&bytes).is_err() {
                return ExitCode::from(2);
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("cell_current prepare-acceptance failed: {message}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn arguments() -> Vec<String> {
        [
            "cell_current",
            "prepare-acceptance",
            "--inputs",
            "inputs.json",
            "--input-root",
            "input-root",
            "--calibration-profile",
            "profile.json",
            "--candidate",
            "candidate",
            "--predictions",
            "predictions",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }
    #[test]
    fn the_refined_preparation_takes_the_same_seven_paths() {
        let mut args = vec![
            "cell_current".to_owned(),
            "prepare-acceptance-refined".to_owned(),
        ];
        for flag in UNEVEN_FLAGS {
            args.extend([flag.to_owned(), format!("path{}", flag.len())]);
        }
        assert_eq!(parse_uneven(&args).unwrap().len(), 7);
        assert!(parse_uneven(&args[..args.len() - 2]).is_err());
        args[1] = "prepare-acceptance-refined-drawn".to_owned();
        assert!(parse_uneven(&args).is_err());
    }

    #[test]
    fn the_uneven_preparation_takes_exactly_its_seven_paths() {
        let mut args = vec![
            "cell_current".to_owned(),
            "prepare-acceptance-uneven".to_owned(),
        ];
        for flag in UNEVEN_FLAGS {
            args.push(flag.to_owned());
            args.push(format!("{}-path", &flag[2..]));
        }
        assert_eq!(parse_uneven(&args).unwrap().len(), 7);
        let mut other = args.clone();
        other[1] = "prepare-acceptance54".into();
        assert!(parse_uneven(&other).is_err());
        assert!(parse_uneven(&args[..args.len() - 2]).is_err());
        let mut duplicate = args.clone();
        duplicate[4] = "--inputs".into();
        assert!(parse_uneven(&duplicate).is_err());
        let mut unknown = args.clone();
        unknown[2] = "--approval".into();
        assert!(parse_uneven(&unknown).is_err());
        let mut flag_value = args.clone();
        flag_value[3] = "--candidate".into();
        assert!(parse_uneven(&flag_value).is_err());
        // The older preparations still refuse the uneven command.
        assert!(parse(&args).is_err());
    }

    #[test]
    fn accepts_only_the_complete_read_only_scope() {
        assert!(parse(&arguments()).is_ok());
        let mut full54 = arguments();
        full54[1] = "prepare-acceptance54".into();
        assert!(parse(&full54).is_ok());
        full54[1] = "accept".into();
        assert!(parse(&full54).is_err());
        for flag in [
            "--attempt",
            "--resume",
            "--approve",
            "--condition",
            "--runner",
        ] {
            let mut args = arguments();
            args[2] = flag.into();
            assert!(parse(&args).is_err());
        }
        let mut args = arguments();
        args[4] = "--inputs".into();
        assert!(parse(&args).is_err());
        let mut args = arguments();
        args.pop();
        assert!(parse(&args).is_err());
    }
}
