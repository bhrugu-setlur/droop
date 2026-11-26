use super::*;
use crate::cell_current::types::HeldOutSet;
use crate::cell_current::{deck::render_deck, parse_inputs, parse_profile, process, Case, Cell};

struct Root(std::path::PathBuf);
impl Root {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "droop-uneven-rerun-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Root {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn fixture() -> (InputManifest, ReferenceProfile, RerunPolicy) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    let inputs = parse_inputs(&read("input-manifest-r2-calibration-uneven-grid.json")).unwrap();
    let base_inputs = parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let base = parse_profile(
        &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let uneven = super::super::uneven_grid::parse(
        super::super::uneven_grid::POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    let policy = parse(POLICY_BYTES, &inputs, &uneven).unwrap();
    (inputs, uneven, policy)
}

fn case_at(inputs: &InputManifest, kind: CaseKind, (event, slew, load): (u16, u8, u8)) -> Case {
    events::cases(inputs, kind)
        .unwrap()
        .into_iter()
        .find(|case| {
            case.id().event().get() == event
                && case.id().slew_index() == slew
                && case.id().load_index() == load
        })
        .unwrap()
}

/// The finished calibration's 28 invalid conditions: 10 solver aborts and 18
/// refinement failures.
const SOURCE_INVALID: [(u16, u8, u8); 28] = [
    (1, 4, 10),
    (2, 2, 6),
    (2, 3, 8),
    (2, 4, 6),
    (3, 0, 1),
    (7, 0, 5),
    (7, 1, 3),
    (7, 1, 4),
    (7, 2, 2),
    (7, 2, 3),
    (7, 3, 0),
    (21, 2, 9),
    (23, 2, 4),
    (33, 2, 5),
    (34, 5, 9),
    (34, 6, 14),
    (34, 7, 9),
    (34, 7, 11),
    (34, 9, 9),
    (35, 9, 4),
    (35, 9, 5),
    (44, 5, 0),
    (48, 5, 7),
    (58, 1, 1),
    (58, 2, 2),
    (64, 0, 1),
    (70, 0, 6),
    (70, 2, 4),
];

#[test]
fn policy_lists_the_source_failures_and_three_stricter_rungs() {
    let (inputs, uneven, policy) = fixture();
    assert_eq!(policy.conditions(), SOURCE_INVALID);
    assert_eq!(
        policy.identity().as_str(),
        format!("{:x}", DigestSha256::digest(POLICY_BYTES))
    );
    assert_eq!(
        policy.source_attempt_label(),
        "uneven-calibration-20261025-r2-2"
    );
    assert_eq!(
        policy.source_summary_sha256(),
        "a4ca9acf23db7af067fa59b466f3a8b0dbde02e6c009d096cfe80a6d618d5e94"
    );
    // Each rung is at least as strict as the calibration recipe.
    assert!(RUNGS
        .iter()
        .all(|rung| rung.truncation_scale <= 0.5 && rung.voltage_scale <= 1.0));
    assert_eq!(
        RUNGS.map(|rung| rung.id),
        ['a', 'b', 'c'],
        "rung labels are attempt suffixes"
    );
    // Only the exact bytes, on the uneven inputs and profile, parse.
    let mut changed = POLICY_BYTES.to_vec();
    changed.push(b'\n');
    assert!(parse(&changed, &inputs, &uneven).is_err());
    let rung = policy
        .rung_profile(&uneven, RUNGS[0], policy.conditions().to_vec())
        .unwrap();
    assert!(parse(POLICY_BYTES, &inputs, &rung).is_err());
    assert_eq!(rung.profile_sha256(), policy.identity());
    assert!(rung.uneven_calibration());
}

#[test]
fn rung_profiles_run_canonical_subsets_of_the_listed_conditions() {
    let (_, uneven, policy) = fixture();
    let listed = policy.conditions().to_vec();
    for rung in RUNGS {
        let profile = policy
            .rung_profile(&uneven, rung, listed[3..9].to_vec())
            .unwrap();
        assert_eq!(profile.uneven_rerun().unwrap().rung, rung);
        // Rungs share one identity; their decks differ.
        assert_eq!(profile.profile_sha256(), policy.identity());
    }
    let mut reversed = listed[..2].to_vec();
    reversed.reverse();
    let unlisted = vec![(0, 0, 0)];
    let invented = RerunRung {
        id: 'd',
        ..RUNGS[0]
    };
    for (rung, conditions) in [
        (RUNGS[0], Vec::new()),
        (RUNGS[0], reversed),
        (RUNGS[0], unlisted),
        (RUNGS[0], vec![listed[0], listed[0]]),
        (invented, listed.clone()),
    ] {
        assert!(policy.rung_profile(&uneven, rung, conditions).is_err());
    }
    // A rung profile is never the base of another.
    let profile = policy
        .rung_profile(&uneven, RUNGS[0], listed.clone())
        .unwrap();
    assert!(policy.rung_profile(&profile, RUNGS[1], listed).is_err());
}

/// The option line holding CHGTOL, VNTOL and TRTOL, and whether KLU is on.
fn precision_line(deck: &str) -> (String, bool) {
    let line = deck
        .lines()
        .find(|line| line.starts_with(".option chgtol="))
        .unwrap()
        .to_owned();
    (line, deck.lines().any(|line| line == ".option klu"))
}

fn tolerance(line: &str, name: &str) -> f64 {
    line.split_whitespace()
        .find_map(|token| token.strip_prefix(&format!("{name}=")))
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn rungs_change_only_the_switching_tolerances_and_solver_of_listed_conditions() {
    let (inputs, uneven, policy) = fixture();
    // One listed condition of each cell.
    for (condition, cell, calibration_klu) in [
        ((1, 4, 10), Cell::Inv1, false),
        ((2, 2, 6), Cell::Nand2_1, true),
        ((21, 2, 9), Cell::Mux2_2, false),
        ((34, 5, 9), Cell::Clkbuf16, false),
        ((44, 5, 0), Cell::Edfxtp1, false),
    ] {
        for rung in RUNGS {
            let profile = policy
                .rung_profile(&uneven, rung, policy.conditions().to_vec())
                .unwrap();
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let case = case_at(&inputs, kind, condition);
                for level in 0..3 {
                    let base = render_deck(&inputs, &uneven, &case, level).unwrap();
                    let deck = render_deck(&inputs, &profile, &case, level).unwrap();
                    if kind != CaseKind::Calibration {
                        // Controls keep the calibration recipe byte for byte.
                        assert_eq!(deck, base, "{condition:?} {kind:?} {level}");
                        continue;
                    }
                    let (base_line, base_klu) = precision_line(&base);
                    let (line, klu) = precision_line(&deck);
                    assert_eq!(base_klu, calibration_klu, "{cell:?}");
                    assert_eq!(klu, calibration_klu != rung.switch_matrix_solver);
                    assert_eq!(tolerance(&line, "chgtol"), tolerance(&base_line, "chgtol"));
                    assert_eq!(
                        tolerance(&line, "vntol"),
                        tolerance(&base_line, "vntol") * rung.voltage_scale
                    );
                    assert_eq!(
                        tolerance(&line, "trtol"),
                        tolerance(&base_line, "trtol") * rung.truncation_scale
                    );
                    // Nothing else changes.
                    let rest = |deck: &str| -> Vec<String> {
                        deck.lines()
                            .filter(|line| {
                                !line.starts_with(".option chgtol=") && *line != ".option klu"
                            })
                            .map(str::to_owned)
                            .collect()
                    };
                    assert_eq!(rest(&deck), rest(&base));
                    // The selector the option readback uses agrees.
                    assert_eq!(
                        process::calibration_klu_for_case(
                            &profile,
                            Some(cell),
                            Some(kind),
                            Some(case.id())
                        )
                        .unwrap(),
                        klu
                    );
                }
            }
        }
    }
    // A rung renders nothing outside its listed conditions, in any role.
    let profile = policy
        .rung_profile(&uneven, RUNGS[1], policy.conditions()[..1].to_vec())
        .unwrap();
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        assert!(render_deck(&inputs, &profile, &case_at(&inputs, kind, (0, 0, 0)), 0).is_err());
        assert!(render_deck(&inputs, &profile, &case_at(&inputs, kind, (2, 2, 6)), 0).is_err());
        assert!(render_deck(&inputs, &profile, &case_at(&inputs, kind, (1, 4, 10)), 0).is_ok());
    }
    assert!(process::calibration_klu_for_case(
        &profile,
        Some(Cell::Nand2_1),
        Some(CaseKind::Calibration),
        Some(case_at(&inputs, CaseKind::Calibration, (2, 2, 6)).id())
    )
    .is_err());
}

/// A synthetic terminal source attempt: `invalid` conditions are invalid,
/// every other condition validated. Returns its summary path.
fn source_attempt(
    root: &Path,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
    label: &str,
    invalid: &[(u16, u8, u8)],
) -> std::path::PathBuf {
    let directory = root.join(label);
    std::fs::create_dir_all(directory.join("cases")).unwrap();
    let mut cases = Vec::new();
    let mut hashes = serde_json::Map::new();
    for (index, case) in events::cases(inputs, CaseKind::Calibration)
        .unwrap()
        .iter()
        .enumerate()
    {
        let id = case.id();
        let coordinate = (id.event().get(), id.slew_index(), id.load_index());
        let state = if invalid.contains(&coordinate) {
            "invalid"
        } else {
            "validated"
        };
        let path = format!("cases/case-{index:04}.json");
        let bytes = serde_json::to_vec(&serde_json::json!({
            "case": {"case_id": id, "state": state},
            "reference": null,
        }))
        .unwrap();
        std::fs::write(directory.join(&path), &bytes).unwrap();
        hashes.insert(
            path.clone(),
            format!("{:x}", DigestSha256::digest(&bytes)).into(),
        );
        cases.push(serde_json::json!({"case_id": id, "path": path}));
    }
    let summary = serde_json::json!({
        "format": "powerscope-cell-current-calibration-v1",
        "attempt_label": label,
        "outcome": "finished_with_failures",
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "profile_sha256": uneven.profile_sha256(),
        "cases": cases,
        "artifact_sha256": hashes,
    });
    let path = directory.join("summary.json");
    std::fs::write(&path, serde_json::to_vec(&summary).unwrap()).unwrap();
    path
}

/// The policy with the synthetic source's summary hash and label.
fn bound_to(policy: &RerunPolicy, summary: &Path, label: &str) -> RerunPolicy {
    let mut bound = policy.clone();
    bound.source_summary_sha256 = format!(
        "{:x}",
        DigestSha256::digest(std::fs::read(summary).unwrap())
    );
    bound.source_attempt_label = label.to_owned();
    bound
}

#[test]
fn the_source_must_be_the_finished_run_whose_invalid_conditions_are_the_list() {
    let (inputs, uneven, policy) = fixture();
    let root = Root::new();
    let label = "source-run";
    let summary = source_attempt(root.0.as_path(), &inputs, &uneven, label, &SOURCE_INVALID);
    // The real policy names another summary hash.
    assert!(verify_source(&summary, &policy, &inputs, &uneven).is_err());
    let bound = bound_to(&policy, &summary, label);
    verify_source(&summary, &bound, &inputs, &uneven).unwrap();

    // A source with one more, one fewer or another invalid condition differs.
    let mut more = SOURCE_INVALID.to_vec();
    more.insert(0, (0, 0, 0));
    let mut other = SOURCE_INVALID.to_vec();
    other[27] = (70, 2, 5);
    for (name, invalid) in [
        ("more", more),
        ("fewer", SOURCE_INVALID[1..].to_vec()),
        ("other", other),
    ] {
        let summary = source_attempt(root.0.as_path(), &inputs, &uneven, name, &invalid);
        let bound = bound_to(&policy, &summary, name);
        let error = verify_source(&summary, &bound, &inputs, &uneven).unwrap_err();
        assert!(
            error.to_string().contains("invalid conditions differ"),
            "{error}"
        );
    }

    // A case record changed after the summary bound it is refused.
    let directory = summary.parent().unwrap();
    let case = directory.join("cases/case-0000.json");
    let original = std::fs::read(&case).unwrap();
    std::fs::write(&case, b"{}").unwrap();
    assert!(verify_source(&summary, &bound, &inputs, &uneven)
        .unwrap_err()
        .to_string()
        .contains("differs from its summary binding"));
    std::fs::write(&case, &original).unwrap();
    verify_source(&summary, &bound, &inputs, &uneven).unwrap();

    // So is a symlinked summary or case record.
    #[cfg(unix)]
    {
        let link = root.0.as_path().join("linked-summary.json");
        std::os::unix::fs::symlink(&summary, &link).unwrap();
        assert!(verify_source(&link, &bound, &inputs, &uneven).is_err());
        let moved = directory.join("case-0000-original.json");
        std::fs::rename(&case, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &case).unwrap();
        assert!(verify_source(&summary, &bound, &inputs, &uneven).is_err());
    }

    // The source must have finished with failures under the uneven profile.
    for (field, value) in [
        ("outcome", serde_json::json!("blocked")),
        ("profile_sha256", serde_json::json!("0".repeat(64))),
        ("attempt_label", serde_json::json!("another-run")),
    ] {
        let mut changed: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&summary).unwrap()).unwrap();
        changed[field] = value;
        let path = directory.join(format!("summary-{field}.json"));
        std::fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        let bound = bound_to(&policy, &path, label);
        assert!(
            verify_source(&path, &bound, &inputs, &uneven).is_err(),
            "{field}"
        );
    }
}

/// Checks the real finished calibration when `POWERSCOPE_RERUN_SOURCE` names
/// its summary. Reads files only.
#[test]
#[ignore = "reads the retained source calibration named by POWERSCOPE_RERUN_SOURCE"]
fn the_retained_source_calibration_matches_the_policy() {
    let (inputs, uneven, policy) = fixture();
    let path = std::env::var_os("POWERSCOPE_RERUN_SOURCE").expect("POWERSCOPE_RERUN_SOURCE");
    verify_source(Path::new(&path), &policy, &inputs, &uneven).unwrap();
}

const CORNER_STEP_CONDITIONS: [(u16, u8, u8); 3] = [(7, 0, 5), (7, 1, 4), (7, 2, 2)];

/// The six conditions the ladder's last rung left invalid, of its eight.
const LADDER_REMAINING: [(u16, u8, u8); 6] = [
    (7, 0, 5),
    (7, 1, 4),
    (7, 2, 2),
    (23, 2, 4),
    (34, 5, 9),
    (34, 6, 14),
];
const LADDER_LAST_RUNG: [(u16, u8, u8); 8] = [
    (7, 0, 5),
    (7, 1, 3),
    (7, 1, 4),
    (7, 2, 2),
    (23, 2, 4),
    (34, 5, 9),
    (34, 6, 14),
    (48, 5, 7),
];

fn corner_fixture() -> (InputManifest, ReferenceProfile, RerunPolicy) {
    let (inputs, uneven, _) = fixture();
    let policy = parse(CORNER_STEP_POLICY_BYTES, &inputs, &uneven).unwrap();
    (inputs, uneven, policy)
}

#[test]
fn corner_step_policy_keeps_the_calibration_recipe_and_selects_revision_15() {
    let (inputs, uneven, policy) = corner_fixture();
    let (_, _, ladder) = fixture();
    assert_eq!(policy.conditions(), CORNER_STEP_CONDITIONS);
    assert_eq!(policy.rungs(), CORNER_STEP_RUNGS);
    assert_eq!(
        policy.source_attempt_label(),
        "uneven-rerun-20261028-r2-1-c"
    );
    assert_eq!(
        policy.source_summary_sha256(),
        "117a4bc21636f2f8006eb47d5df53df4ae9451c0b02ded7a1961ba348d9f0612"
    );
    assert_ne!(policy.identity(), ladder.identity());
    assert_eq!(
        policy_identities()[..2],
        [ladder.identity().as_str(), policy.identity().as_str()].map(str::to_owned)
    );
    // Each policy runs only its own rungs.
    let all = policy.conditions().to_vec();
    assert!(policy.rung_profile(&uneven, RUNGS[2], all.clone()).is_err());
    assert!(ladder
        .rung_profile(&uneven, CORNER_STEP_RUNGS[0], all.clone())
        .is_err());
    let profile = policy
        .rung_profile(&uneven, CORNER_STEP_RUNGS[0], all)
        .unwrap();
    assert!(profile.corner_step_ends());
    assert!(!uneven.corner_step_ends());
    for rung in RUNGS {
        let ladder_profile = ladder
            .rung_profile(&uneven, rung, ladder.conditions().to_vec())
            .unwrap();
        assert!(!ladder_profile.corner_step_ends());
    }
    // Every role and level renders the full calibration's deck byte for byte,
    // and the solver selector agrees.
    for condition in CORNER_STEP_CONDITIONS {
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = case_at(&inputs, kind, condition);
            for level in 0..3 {
                assert_eq!(
                    render_deck(&inputs, &profile, &case, level).unwrap(),
                    render_deck(&inputs, &uneven, &case, level).unwrap()
                );
            }
            assert_eq!(
                process::calibration_klu_for_case(
                    &profile,
                    Some(Cell::Nand2_1),
                    Some(kind),
                    Some(case.id())
                )
                .unwrap(),
                uneven.klu_cell(Some(Cell::Nand2_1))
            );
        }
    }
    // An unlisted ladder failure is not rendered.
    let unlisted = case_at(&inputs, CaseKind::Calibration, (23, 2, 4));
    assert!(render_deck(&inputs, &profile, &unlisted, 0).is_err());
}

/// A synthetic ladder rung attempt over `conditions`, with `invalid` invalid.
fn ladder_rung_attempt(
    root: &Path,
    inputs: &InputManifest,
    label: &str,
    rung: &str,
    conditions: &[(u16, u8, u8)],
    invalid: &[(u16, u8, u8)],
) -> std::path::PathBuf {
    let ladder = format!("{:x}", DigestSha256::digest(POLICY_BYTES));
    let directory = root.join(label);
    std::fs::create_dir_all(directory.join("cases")).unwrap();
    let mut cases = Vec::new();
    let mut hashes = serde_json::Map::new();
    for (index, &coordinate) in conditions.iter().enumerate() {
        let id = case_at(inputs, CaseKind::Calibration, coordinate)
            .id()
            .clone();
        let state = if invalid.contains(&coordinate) {
            "invalid"
        } else {
            "validated"
        };
        let path = format!("cases/case-{index:04}.json");
        let bytes = serde_json::to_vec(&serde_json::json!({
            "case": {"case_id": id, "state": state},
            "reference": null,
        }))
        .unwrap();
        std::fs::write(directory.join(&path), &bytes).unwrap();
        hashes.insert(
            path.clone(),
            format!("{:x}", DigestSha256::digest(&bytes)).into(),
        );
        cases.push(serde_json::json!({"case_id": id, "path": path}));
    }
    let summary = serde_json::json!({
        "format": "powerscope-cell-current-calibration-v1",
        "attempt_label": label,
        "outcome": "finished_with_failures",
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "profile_sha256": ladder,
        "native_evidence": {"failed_point_rerun": {
            "policy_sha256": ladder,
            "rung": rung,
            "conditions": conditions.iter().map(|(e, s, l)| serde_json::json!([e, s, l])).collect::<Vec<_>>(),
        }},
        "cases": cases,
        "artifact_sha256": hashes,
    });
    let path = directory.join("summary.json");
    std::fs::write(&path, serde_json::to_vec(&summary).unwrap()).unwrap();
    path
}

#[test]
fn the_corner_step_source_is_the_ladders_last_rung_with_every_listed_condition_invalid() {
    let (inputs, uneven, policy) = corner_fixture();
    let root = Root::new();
    let label = "ladder-c";
    let summary = ladder_rung_attempt(
        root.0.as_path(),
        &inputs,
        label,
        "c",
        &LADDER_LAST_RUNG,
        &LADDER_REMAINING,
    );
    // The real policy names another summary hash.
    assert!(verify_source(&summary, &policy, &inputs, &uneven).is_err());
    verify_source(
        &summary,
        &bound_to(&policy, &summary, label),
        &inputs,
        &uneven,
    )
    .unwrap();

    // A listed condition that validated there is refused.
    let mut fixed = LADDER_REMAINING.to_vec();
    fixed.remove(1);
    let path = ladder_rung_attempt(
        root.0.as_path(),
        &inputs,
        "fixed",
        "c",
        &LADDER_LAST_RUNG,
        &fixed,
    );
    let error = verify_source(&path, &bound_to(&policy, &path, "fixed"), &inputs, &uneven)
        .unwrap_err()
        .to_string();
    assert!(error.contains("invalid conditions differ"), "{error}");

    // Only the ladder's last rung is a source: not an earlier rung, nor the
    // full calibration.
    let path = ladder_rung_attempt(
        root.0.as_path(),
        &inputs,
        "earlier",
        "b",
        &LADDER_LAST_RUNG,
        &LADDER_REMAINING,
    );
    assert!(verify_source(
        &path,
        &bound_to(&policy, &path, "earlier"),
        &inputs,
        &uneven
    )
    .is_err());
    let full = source_attempt(root.0.as_path(), &inputs, &uneven, "full", &SOURCE_INVALID);
    assert!(verify_source(&full, &bound_to(&policy, &full, "full"), &inputs, &uneven).is_err());

    // Its stated conditions, policy and profile must agree with its cases.
    let directory = summary.parent().unwrap();
    for (pointer, value) in [
        (
            "/native_evidence/failed_point_rerun/conditions",
            serde_json::json!([[7, 0, 5]]),
        ),
        (
            "/native_evidence/failed_point_rerun/policy_sha256",
            serde_json::json!("0".repeat(64)),
        ),
        (
            "/profile_sha256",
            serde_json::json!(uneven.profile_sha256()),
        ),
    ] {
        let mut changed: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&summary).unwrap()).unwrap();
        *changed.pointer_mut(pointer).unwrap() = value;
        let path = directory.join(format!("summary-{}.json", pointer.replace('/', "-")));
        std::fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        assert!(
            verify_source(&path, &bound_to(&policy, &path, label), &inputs, &uneven).is_err(),
            "{pointer}"
        );
    }
}

/// Checks the real ladder's last rung when `POWERSCOPE_CORNER_RERUN_SOURCE`
/// names its summary. Reads files only.
#[test]
#[ignore = "reads the retained ladder rung named by POWERSCOPE_CORNER_RERUN_SOURCE"]
fn the_retained_ladder_rung_matches_the_corner_step_policy() {
    let (inputs, uneven, policy) = corner_fixture();
    let path =
        std::env::var_os("POWERSCOPE_CORNER_RERUN_SOURCE").expect("POWERSCOPE_CORNER_RERUN_SOURCE");
    verify_source(Path::new(&path), &policy, &inputs, &uneven).unwrap();
}

#[test]
fn lower_cells_precision_check_lists_one_node_per_event_at_a_corner_of_the_new_cells() {
    let (inputs, uneven, _) = fixture();
    let policy = parse(LOWER_CELLS_PRECISION_CHECK_POLICY_BYTES, &inputs, &uneven).unwrap();
    assert_eq!(policy.rungs(), PRECISION_CHECK_RUNGS);
    assert_eq!(policy_identities()[3], policy.identity().as_str());
    // Even events: 40 ps, 4 fF. Odd events: 506.67 ps and the lower load node
    // of the cell centred at 5/12 of the load range.
    let expected: Vec<(u16, u8, u8)> = (0..84u16)
        .map(|event| {
            if event % 2 == 0 {
                (event, 2, 3)
            } else {
                let load = match event {
                    10..=33 => 8,
                    34..=35 => 10,
                    _ => 7,
                };
                (event, 6, load)
            }
        })
        .collect();
    assert_eq!(policy.conditions(), expected);
    for &(event, slew, load) in &expected {
        let case = case_at(&inputs, CaseKind::Calibration, (event, slew, load));
        let next = case_at(&inputs, CaseKind::Calibration, (event, slew, load + 1));
        if event % 2 == 0 {
            assert!((case.slew_s() - 40e-12).abs() < 1e-24);
            assert!((case.load_f() - 4e-15).abs() < 1e-27);
        } else {
            let metadata = inputs
                .cells()
                .iter()
                .find(|cell| cell.cell() == events::catalogue()[usize::from(event)].cell())
                .unwrap();
            let (low, high) = (
                metadata.legal_load().minimum_f(),
                metadata.legal_load().maximum_f(),
            );
            let centre = low + (high - low) * 5.0 / 12.0;
            assert!(case.load_f() < centre && centre < next.load_f(), "{event}");
        }
    }
}

#[test]
fn precision_check_policy_lists_one_validated_node_per_event_by_the_fixed_rule() {
    let (inputs, uneven, _) = fixture();
    let policy = parse(PRECISION_CHECK_POLICY_BYTES, &inputs, &uneven).unwrap();
    assert_eq!(policy.rungs(), PRECISION_CHECK_RUNGS);
    assert_eq!(policy_identities()[2], policy.identity().as_str());
    // Even events: 80 ps, 8 fF. Odd events: 755 ps and the lower load node of
    // the cell centred at 7/12 of the load range.
    let expected: Vec<(u16, u8, u8)> = (0..84u16)
        .map(|event| {
            if event % 2 == 0 {
                (event, 3, 4)
            } else {
                let load = match event {
                    10..=33 => 9,
                    34..=35 => 11,
                    _ => 8,
                };
                (event, 7, load)
            }
        })
        .collect();
    assert_eq!(policy.conditions(), expected);
    for &(event, slew, load) in &expected {
        let case = case_at(&inputs, CaseKind::Calibration, (event, slew, load));
        if event % 2 == 1 {
            let metadata = inputs
                .cells()
                .iter()
                .find(|cell| cell.cell() == events::catalogue()[usize::from(event)].cell())
                .unwrap();
            let (low, high) = (
                metadata.legal_load().minimum_f(),
                metadata.legal_load().maximum_f(),
            );
            let next = case_at(&inputs, CaseKind::Calibration, (event, slew, load + 1));
            let centre = low + (high - low) * 7.0 / 12.0;
            assert!(case.load_f() < centre && centre < next.load_f(), "{event}");
            assert!((case.slew_s() - 755e-12).abs() < 1e-15);
        } else {
            assert!((case.slew_s() - 80e-12).abs() < 1e-18);
            assert!((case.load_f() - 8e-15).abs() < 1e-21);
        }
    }
    // Its rung keeps the calibration recipe: every deck is the calibration's.
    let profile = policy
        .rung_profile(
            &uneven,
            PRECISION_CHECK_RUNGS[0],
            policy.conditions().to_vec(),
        )
        .unwrap();
    assert!(!profile.corner_step_ends());
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        for condition in [expected[0], expected[23], expected[35]] {
            let case = case_at(&inputs, kind, condition);
            for level in 0..3 {
                assert_eq!(
                    render_deck(&inputs, &profile, &case, level).unwrap(),
                    render_deck(&inputs, &uneven, &case, level).unwrap()
                );
            }
        }
    }
}

#[test]
fn the_precision_check_source_must_have_validated_every_listed_node() {
    let (inputs, uneven, _) = fixture();
    let policy = parse(PRECISION_CHECK_POLICY_BYTES, &inputs, &uneven).unwrap();
    let root = Root::new();
    let summary = source_attempt(root.0.as_path(), &inputs, &uneven, "full", &SOURCE_INVALID);
    verify_source(
        &summary,
        &bound_to(&policy, &summary, "full"),
        &inputs,
        &uneven,
    )
    .unwrap();
    // A listed node that failed there is refused.
    let mut failed = SOURCE_INVALID.to_vec();
    failed.push((0, 3, 4));
    let summary = source_attempt(root.0.as_path(), &inputs, &uneven, "failed", &failed);
    let error = verify_source(
        &summary,
        &bound_to(&policy, &summary, "failed"),
        &inputs,
        &uneven,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("invalid conditions differ"), "{error}");
}

fn interior_probe() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
    let (inputs, uneven, _) = fixture();
    let policy = parse(INTERIOR_PROBE_POLICY_BYTES, &inputs, &uneven).unwrap();
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    (inputs, uneven, profile)
}

#[test]
fn the_interior_probe_is_the_planned_design() {
    let (inputs, uneven, _) = fixture();
    let policy = parse(INTERIOR_PROBE_POLICY_BYTES, &inputs, &uneven).unwrap();
    assert_eq!(policy.rungs(), &INTERIOR_PROBE_RUNGS);
    assert_eq!(policy.conditions().len(), 2070);
    assert_eq!(
        events::interior_probe_invocation_keys(&inputs)
            .unwrap()
            .len(),
        18_630
    );
    let profile = policy
        .rung_profile(
            &uneven,
            INTERIOR_PROBE_RUNGS[0],
            policy.conditions().to_vec(),
        )
        .unwrap();
    assert!(profile.interior_probe() && profile.corner_step_ends());
    assert!(profile.records_row_residuals() && !uneven.records_row_residuals());
    assert!(!profile.pilot_reference() && !profile.proposed_acceptance_reference());
    for rung in RUNGS
        .iter()
        .chain(&CORNER_STEP_RUNGS)
        .chain(&PRECISION_CHECK_RUNGS)
    {
        assert!(!rung.interior_probe);
    }

    let catalogue = events::catalogue();
    let cell_of = |event: u16| {
        catalogue
            .iter()
            .find(|candidate| candidate.id().get() == event)
            .unwrap()
            .cell()
    };
    let cases = events::interior_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    assert_eq!(
        cases
            .iter()
            .map(|case| {
                let id = case.id();
                (id.event().get(), id.slew_index(), id.load_index())
            })
            .collect::<Vec<_>>(),
        policy.conditions()
    );
    for (cell, points, load_cells, per_position) in [
        (Cell::Inv1, 110, 11, 2),
        (Cell::Nand2_1, 440, 11, 8),
        (Cell::Mux2_2, 720, 12, 12),
        (Cell::Clkbuf16, 140, 14, 2),
        (Cell::Edfxtp1, 660, 11, 12),
    ] {
        let mine: Vec<_> = cases
            .iter()
            .filter(|case| cell_of(case.id().event().get()) == cell)
            .collect();
        assert_eq!(mine.len(), points);
        for slew in 0..5 {
            for load in 0..load_cells {
                let count = mine
                    .iter()
                    .filter(|case| case.id().slew_index() == slew && case.id().load_index() == load)
                    .count();
                assert_eq!(count, per_position, "{cell:?} {slew} {load}");
            }
        }
    }
    // Every event is sampled, and every point is the geometric centre of the
    // model cell its indices name, strictly inside it, below 320 ps.
    for event in &catalogue {
        assert!(cases.iter().any(|case| case.id().event() == event.id()));
    }
    for case in &cases {
        let id = case.id();
        let node = |slew, load| {
            case_at(
                &inputs,
                CaseKind::Calibration,
                (id.event().get(), slew, load),
            )
        };
        let lower = node(id.slew_index(), id.load_index());
        let upper = node(id.slew_index() + 1, id.load_index() + 1);
        assert!(lower.slew_s() < case.slew_s() && case.slew_s() < upper.slew_s());
        assert!(lower.load_f() < case.load_f() && case.load_f() < upper.load_f());
        assert_eq!(upper.slew_s(), lower.slew_s() * 2.0);
        assert_eq!(case.slew_s(), (lower.slew_s() * upper.slew_s()).sqrt());
        assert_eq!(case.load_f(), (lower.load_f() * upper.load_f()).sqrt());
        assert!(case.slew_s() < 320e-12);
    }
}

#[test]
fn the_interior_probe_reuses_no_consumed_held_out_axis_value() {
    let (inputs, _, _) = fixture();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
    let fine = parse_inputs(
        &std::fs::read(root.join("input-manifest-r2-calibration-fine-grid.json")).unwrap(),
    )
    .unwrap();
    // The probe's points, then every anchor either closer pilot can list.
    // Their node checks rerun a calibration slew and so are left out.
    let mut probe = events::interior_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    probe.extend(
        events::closer_slew_cases(&inputs, CaseKind::Pilot)
            .unwrap()
            .into_iter()
            .filter(|case| case.id().slew_index() != events::CLOSER_SLEW_NODE_CHECK),
    );
    // The closer-load anchors use the same slews; checked here all the same.
    probe.extend(
        events::closer_load_cases(&inputs, CaseKind::Pilot)
            .unwrap()
            .into_iter()
            .filter(|case| case.id().slew_index() != events::CLOSER_LOAD_NODE_CHECK),
    );
    let sets = [
        (&fine, HeldOutSet::Quarter),
        (&fine, HeldOutSet::OuterTwelfths),
        (&inputs, HeldOutSet::UnevenCellCentres),
        (&inputs, HeldOutSet::UnevenLowerCellCentres),
    ];
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-3 * b;
    for (manifest, set) in sets {
        let held_out = manifest.clone().with_held_out_set(set).unwrap();
        for consumed in events::cases(&held_out, CaseKind::HeldOut).unwrap() {
            for case in probe
                .iter()
                .filter(|case| case.id().event() == consumed.id().event())
            {
                assert!(
                    !near(case.slew_s(), consumed.slew_s()),
                    "{set:?} {:?}",
                    case.id()
                );
            }
        }
    }
}

#[test]
fn interior_probe_decks_keep_each_role_s_calibration_recipe() {
    let (inputs, uneven, profile) = interior_probe();
    for event in [0, 2, 10, 34, 36] {
        for (probe_kind, node_kind) in [
            (CaseKind::Pilot, CaseKind::Calibration),
            (
                CaseKind::PilotInitialControl,
                CaseKind::CalibrationInitialControl,
            ),
            (
                CaseKind::PilotFinalControl,
                CaseKind::CalibrationFinalControl,
            ),
        ] {
            let case = case_at(&inputs, probe_kind, (event, 0, 0));
            let node = case_at(&inputs, node_kind, (event, 0, 0));
            for level in 0..3 {
                let a = render_deck(&inputs, &profile, &case, level).unwrap();
                let b = render_deck(&inputs, &uneven, &node, level).unwrap();
                assert_eq!(a.lines().count(), b.lines().count());
                // Only the coordinates differ: the load, and each source's
                // waveform and the comment naming its timing.
                for (x, y) in a.lines().zip(b.lines()).filter(|(x, y)| x != y) {
                    assert!(
                        x.starts_with('*') || x.starts_with("C_LOAD") || x.contains("PWL("),
                        "{x} / {y}"
                    );
                }
            }
        }
    }
    // Neither identity renders the other's conditions.
    let case = case_at(&inputs, CaseKind::Pilot, (0, 0, 0));
    let node = case_at(&inputs, CaseKind::Calibration, (0, 0, 0));
    assert!(render_deck(&inputs, &uneven, &case, 0).is_err());
    assert!(render_deck(&inputs, &profile, &node, 0).is_err());
}

// Raw retirement needs every switching deck to be unshared, and the run's
// size rests on these counts.
#[test]
fn interior_probe_switching_decks_are_never_shared() {
    use std::collections::HashSet;
    let (inputs, _, profile) = interior_probe();
    let distinct = |kinds: &[CaseKind]| {
        let mut decks = HashSet::new();
        let mut requests = 0;
        for kind in kinds {
            for case in events::interior_probe_cases(&inputs, *kind).unwrap() {
                for level in 0..3 {
                    decks.insert(render_deck(&inputs, &profile, &case, level).unwrap());
                    requests += 1;
                }
            }
        }
        (requests, decks.len())
    };
    assert_eq!(distinct(&[CaseKind::Pilot]), (6_210, 6_210));
    let (requests, controls) =
        distinct(&[CaseKind::PilotInitialControl, CaseKind::PilotFinalControl]);
    assert_eq!(requests, 12_420);
    assert_eq!(controls, 1_098);
}

#[test]
fn interior_probe_rows_never_pass_as_calibration_rows() {
    let (inputs, uneven, profile) = interior_probe();
    let case = case_at(&inputs, CaseKind::Pilot, (0, 0, 0));
    let (bytes, row) = crate::cell_current::model::test_saved_row(&inputs, &profile, &case);
    assert_eq!(
        crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &profile).unwrap(),
        row
    );
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &uneven).is_err());
    let node = case_at(&inputs, CaseKind::Calibration, (0, 0, 0));
    let (bytes, _) = crate::cell_current::model::test_saved_row(&inputs, &profile, &node);
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &profile).is_err());
}

fn closer_slew() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
    let (inputs, uneven, _) = fixture();
    let policy = parse(CLOSER_SLEW_POLICY_BYTES, &inputs, &uneven).unwrap();
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    (inputs, uneven, profile)
}

fn listed_closer_cases(inputs: &InputManifest, kind: CaseKind) -> Vec<crate::cell_current::Case> {
    let (_, uneven, _) = fixture();
    let policy = parse(CLOSER_SLEW_POLICY_BYTES, inputs, &uneven).unwrap();
    let listed: BTreeSet<_> = policy.conditions().iter().copied().collect();
    events::closer_slew_cases(inputs, kind)
        .unwrap()
        .into_iter()
        .filter(|case| {
            let id = case.id();
            listed.contains(&(id.event().get(), id.slew_index(), id.load_index()))
        })
        .collect()
}

#[test]
fn the_closer_slew_pilot_is_the_planned_design() {
    let (inputs, uneven, profile) = closer_slew();
    let policy = parse(CLOSER_SLEW_POLICY_BYTES, &inputs, &uneven).unwrap();
    assert_eq!(policy.rungs(), &INTERIOR_PROBE_RUNGS);
    assert_eq!(policy.conditions().len(), 582);
    assert_eq!(policy_identities()[5], policy.identity().as_str());
    assert!(profile.interior_probe() && profile.corner_step_ends());
    assert!(profile.records_row_residuals() && !uneven.records_row_residuals());
    assert!(!profile.pilot_reference() && !profile.proposed_acceptance_reference());
    let dto: serde_json::Value = serde_json::from_slice(CLOSER_SLEW_POLICY_BYTES).unwrap();
    let probe_identity = format!("{:x}", DigestSha256::digest(INTERIOR_PROBE_POLICY_BYTES));
    assert_eq!(dto["probe_policy_sha256"], probe_identity.as_str());

    // The listed conditions are exactly the targets' anchors and the node
    // checks, and no probe condition is listed.
    let triple = |value: &serde_json::Value| {
        let part = |index: usize| value[index].as_u64().unwrap();
        (part(0) as u16, part(1) as u8, part(2) as u8)
    };
    let targets = dto["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 146);
    for (group, count) in [("failed", 66), ("near", 30), ("other", 50)] {
        assert_eq!(
            targets.iter().filter(|target| target[3] == group).count(),
            count
        );
    }
    let mut expected = BTreeSet::new();
    let probe = events::interior_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    let closer = events::closer_slew_cases(&inputs, CaseKind::Pilot).unwrap();
    let at = |cases: &[crate::cell_current::Case], (event, slew, load): (u16, u8, u8)| {
        cases
            .iter()
            .find(|case| {
                let id = case.id();
                (id.event().get(), id.slew_index(), id.load_index()) == (event, slew, load)
            })
            .cloned()
            .unwrap()
    };
    for target in targets {
        let (event, cell, load) = triple(target);
        let point = at(&probe, (event, cell, load));
        let first = events::CLOSER_SLEW_FIRST_ANCHOR + 2 * cell;
        let lower = case_at(&inputs, CaseKind::Calibration, (event, cell, load));
        let upper = case_at(&inputs, CaseKind::Calibration, (event, cell, load + 1));
        for (side, fraction) in [(0, 0.25), (1, 0.75)] {
            for (node, load_f) in [(0, lower.load_f()), (1, upper.load_f())] {
                let condition = (event, first + side, load + node);
                let anchor = at(&closer, condition);
                assert_eq!(anchor.slew_s(), lower.slew_s() * 2f64.powf(fraction));
                assert_eq!(anchor.load_f(), load_f);
                expected.insert(condition);
            }
        }
        // The target stays at the centre of the closer cell.
        let (below, above) = (
            at(&closer, (event, first, load)).slew_s(),
            at(&closer, (event, first + 1, load)).slew_s(),
        );
        assert!(((below * above).sqrt() / point.slew_s() - 1.0).abs() < 1e-12);
        assert!((above / below - 2f64.sqrt()).abs() < 1e-12);
    }
    let checks = dto["node_checks"].as_array().unwrap();
    assert_eq!(checks.len(), 10);
    let replaced: Vec<(u16, u8, u8)> = [POLICY_BYTES, CORNER_STEP_POLICY_BYTES]
        .iter()
        .flat_map(|bytes| {
            let dto: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            dto["conditions"]
                .as_array()
                .unwrap()
                .iter()
                .map(triple)
                .collect::<Vec<_>>()
        })
        .collect();
    let catalogue = events::catalogue();
    for check in checks {
        let (event, slew, load) = triple(check);
        assert_eq!(slew, events::CLOSER_SLEW_NODE_CHECK);
        let node = events::CLOSER_SLEW_CHECKED_NODE as u8;
        assert!(!replaced.contains(&(event, node, load)));
        let case = at(&closer, (event, slew, load));
        let stored = case_at(&inputs, CaseKind::Calibration, (event, node, load));
        assert_eq!(
            (case.slew_s(), case.load_f()),
            (stored.slew_s(), stored.load_f())
        );
        assert_eq!(case.slew_s(), 80e-12);
        // A node check adds no load the anchors do not already run.
        assert!(expected
            .iter()
            .any(|known| known.0 == event && known.2 == load));
        expected.insert((event, slew, load));
    }
    for cell in [
        Cell::Inv1,
        Cell::Nand2_1,
        Cell::Mux2_2,
        Cell::Clkbuf16,
        Cell::Edfxtp1,
    ] {
        let count = checks
            .iter()
            .filter(|check| {
                let event = triple(check).0;
                catalogue
                    .iter()
                    .any(|known| known.id().get() == event && known.cell() == cell)
            })
            .count();
        assert_eq!(count, 2, "{cell:?}");
    }
    assert_eq!(
        policy.conditions().iter().copied().collect::<BTreeSet<_>>(),
        expected
    );
}

// The off-grid list is the probe's, then the closer-slew pilot's, then the
// closer-load pilot's, so earlier designs keep their places and row names.
#[test]
fn closer_slew_cases_follow_the_probe_in_the_off_grid_order() {
    let (inputs, _, _) = fixture();
    let all = events::cases(&inputs, CaseKind::Pilot).unwrap();
    let probe = events::interior_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    let closer = events::closer_slew_cases(&inputs, CaseKind::Pilot).unwrap();
    let load = events::closer_load_cases(&inputs, CaseKind::Pilot).unwrap();
    let both = probe.len() + closer.len();
    assert_eq!(all.len(), both + load.len());
    assert_eq!(all[..probe.len()], probe[..]);
    assert_eq!(all[probe.len()..both], closer[..]);
    assert_eq!(all[both..], load[..]);
    assert!(events::closer_load_cases(&inputs, CaseKind::Calibration).is_err());
    assert_eq!(
        events::off_grid_invocation_keys(&inputs).unwrap()[..probe.len() * 9],
        events::interior_probe_invocation_keys(&inputs).unwrap()[..]
    );
    let conditions: BTreeSet<_> = all
        .iter()
        .map(|case| {
            let id = case.id();
            (id.event().get(), id.slew_index(), id.load_index())
        })
        .collect();
    assert_eq!(conditions.len(), all.len());
    assert!(events::closer_slew_cases(&inputs, CaseKind::Calibration).is_err());
}

#[test]
fn closer_slew_decks_keep_each_role_s_calibration_recipe() {
    let (inputs, uneven, profile) = closer_slew();
    for (kind, node_kind) in [
        (CaseKind::Pilot, CaseKind::Calibration),
        (
            CaseKind::PilotInitialControl,
            CaseKind::CalibrationInitialControl,
        ),
        (
            CaseKind::PilotFinalControl,
            CaseKind::CalibrationFinalControl,
        ),
    ] {
        for case in listed_closer_cases(&inputs, kind).iter().step_by(37) {
            let id = case.id();
            let node = case_at(&inputs, node_kind, (id.event().get(), 3, id.load_index()));
            for level in 0..3 {
                let a = render_deck(&inputs, &profile, case, level).unwrap();
                let b = render_deck(&inputs, &uneven, &node, level).unwrap();
                assert_eq!(a.lines().count(), b.lines().count());
                for (x, y) in a.lines().zip(b.lines()).filter(|(x, y)| x != y) {
                    assert!(x.starts_with('*') || x.contains("PWL("), "{x} / {y}");
                }
            }
        }
    }
}

// The node checks' switching decks must be the calibration's, apart from their
// comment lines, or a matching row would prove nothing about the route.
#[test]
fn closer_slew_node_check_decks_are_their_calibration_decks() {
    let (inputs, uneven, profile) = closer_slew();
    let mut compared = 0;
    for case in listed_closer_cases(&inputs, CaseKind::Pilot) {
        let id = case.id();
        if id.slew_index() != events::CLOSER_SLEW_NODE_CHECK {
            continue;
        }
        let node = case_at(
            &inputs,
            CaseKind::Calibration,
            (
                id.event().get(),
                events::CLOSER_SLEW_CHECKED_NODE as u8,
                id.load_index(),
            ),
        );
        for level in 0..3 {
            let a = render_deck(&inputs, &profile, &case, level).unwrap();
            let b = render_deck(&inputs, &uneven, &node, level).unwrap();
            let body = |deck: &str| {
                deck.lines()
                    .filter(|line| !line.starts_with('*'))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            assert_eq!(body(&a), body(&b));
            compared += 1;
        }
    }
    assert_eq!(compared, 30);
}

// Raw retirement needs every switching deck to be unshared, and the run's
// size rests on these counts.
#[test]
fn closer_slew_switching_decks_are_never_shared() {
    use std::collections::HashSet;
    let (inputs, _, profile) = closer_slew();
    let distinct = |kinds: &[CaseKind]| {
        let mut decks = HashSet::new();
        let mut requests = 0;
        for kind in kinds {
            for case in listed_closer_cases(&inputs, *kind) {
                for level in 0..3 {
                    decks.insert(render_deck(&inputs, &profile, &case, level).unwrap());
                    requests += 1;
                }
            }
        }
        (requests, decks.len())
    };
    assert_eq!(distinct(&[CaseKind::Pilot]), (1_746, 1_746));
    let (requests, controls) =
        distinct(&[CaseKind::PilotInitialControl, CaseKind::PilotFinalControl]);
    assert_eq!(requests, 3_492);
    assert_eq!(controls, 867);
}

#[test]
fn closer_slew_rows_never_pass_as_calibration_or_probe_rows() {
    let (inputs, uneven, profile) = closer_slew();
    let (_, _, probe) = interior_probe();
    let case = listed_closer_cases(&inputs, CaseKind::Pilot).swap_remove(0);
    let (bytes, row) = crate::cell_current::model::test_saved_row(&inputs, &profile, &case);
    assert_eq!(
        crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &profile).unwrap(),
        row
    );
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &uneven).is_err());
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &probe).is_err());
}

#[test]
fn the_closer_slew_policy_refuses_a_changed_list_or_probe() {
    let (inputs, uneven, _) = fixture();
    let dto: serde_json::Value = serde_json::from_slice(CLOSER_SLEW_POLICY_BYTES).unwrap();
    let mut changed = dto.clone();
    changed["conditions"].as_array_mut().unwrap().pop();
    assert!(parse(&serde_json::to_vec(&changed).unwrap(), &inputs, &uneven).is_err());
    let mut changed = dto;
    changed["probe_policy_sha256"] = "0".repeat(64).into();
    assert!(parse(&serde_json::to_vec(&changed).unwrap(), &inputs, &uneven).is_err());
}

fn closer_load() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
    let (inputs, uneven, _) = fixture();
    let policy = parse(CLOSER_LOAD_POLICY_BYTES, &inputs, &uneven).unwrap();
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    (inputs, uneven, profile)
}

fn listed_closer_load_cases(
    inputs: &InputManifest,
    kind: CaseKind,
) -> Vec<crate::cell_current::Case> {
    let (_, uneven, _) = fixture();
    let policy = parse(CLOSER_LOAD_POLICY_BYTES, inputs, &uneven).unwrap();
    let listed: BTreeSet<_> = policy.conditions().iter().copied().collect();
    events::closer_load_cases(inputs, kind)
        .unwrap()
        .into_iter()
        .filter(|case| {
            let id = case.id();
            listed.contains(&(id.event().get(), id.slew_index(), id.load_index()))
        })
        .collect()
}

#[test]
fn the_closer_load_pilot_is_the_planned_design() {
    let (inputs, uneven, profile) = closer_load();
    let policy = parse(CLOSER_LOAD_POLICY_BYTES, &inputs, &uneven).unwrap();
    assert_eq!(policy.rungs(), &INTERIOR_PROBE_RUNGS);
    assert_eq!(policy.conditions().len(), 594);
    assert_eq!(policy_identities()[6], policy.identity().as_str());
    assert!(profile.interior_probe() && profile.corner_step_ends());
    assert!(profile.records_row_residuals() && !uneven.records_row_residuals());
    assert!(!profile.pilot_reference() && !profile.proposed_acceptance_reference());
    let dto: serde_json::Value = serde_json::from_slice(CLOSER_LOAD_POLICY_BYTES).unwrap();
    let earlier: serde_json::Value = serde_json::from_slice(CLOSER_SLEW_POLICY_BYTES).unwrap();
    let identity = |bytes: &[u8]| format!("{:x}", DigestSha256::digest(bytes));
    assert_eq!(
        dto["probe_policy_sha256"],
        identity(INTERIOR_PROBE_POLICY_BYTES).as_str()
    );
    assert_eq!(
        dto["closer_slew_policy_sha256"],
        identity(CLOSER_SLEW_POLICY_BYTES).as_str()
    );
    // The closer-slew pilot's targets, unchanged.
    assert_eq!(dto["targets"], earlier["targets"]);

    let triple = |value: &serde_json::Value| {
        let part = |index: usize| value[index].as_u64().unwrap();
        (part(0) as u16, part(1) as u8, part(2) as u8)
    };
    let probe = events::interior_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    let closer_slew = events::closer_slew_cases(&inputs, CaseKind::Pilot).unwrap();
    let closer_load = events::closer_load_cases(&inputs, CaseKind::Pilot).unwrap();
    let at = |cases: &[crate::cell_current::Case], (event, slew, load): (u16, u8, u8)| {
        cases
            .iter()
            .find(|case| {
                let id = case.id();
                (id.event().get(), id.slew_index(), id.load_index()) == (event, slew, load)
            })
            .cloned()
            .unwrap()
    };
    let mut expected = BTreeSet::new();
    for target in dto["targets"].as_array().unwrap() {
        let (event, cell, load) = triple(target);
        let point = at(&probe, (event, cell, load));
        let lower = case_at(&inputs, CaseKind::Calibration, (event, cell, load));
        let upper = case_at(&inputs, CaseKind::Calibration, (event, cell, load + 1));
        let ratio = upper.load_f() / lower.load_f();
        let first = events::CLOSER_LOAD_FIRST_ANCHOR + 2 * cell;
        let mut named = Vec::new();
        for side in 0..2 {
            // The closer-slew pilot's slew, to the bit.
            let slew = (
                event,
                events::CLOSER_SLEW_FIRST_ANCHOR + 2 * cell + side,
                load,
            );
            let slew_s = at(&closer_slew, slew).slew_s();
            for (node, fraction) in [(0, 0.25), (1, 0.75)] {
                let condition = (event, first + side, 2 * load + node);
                let anchor = at(&closer_load, condition);
                assert_eq!(anchor.slew_s(), slew_s);
                assert_eq!(anchor.load_f(), lower.load_f() * ratio.powf(fraction));
                assert!(lower.load_f() < anchor.load_f() && anchor.load_f() < upper.load_f());
                expected.insert(condition);
                named.push(condition);
            }
        }
        // The grader assembles each target from exactly these four, in order.
        assert_eq!(
            crate::cell_current::model::diagnostics::closer_load_anchor_keys(event, cell, load)
                .to_vec(),
            named
        );
        // The target stays at the centre of a cell half as wide on both log
        // axes.
        let corner = |side: u8, node: u8| at(&closer_load, (event, first + side, 2 * load + node));
        let (below, above) = (corner(0, 0), corner(1, 1));
        let centre = |a: f64, b: f64, point: f64| ((a * b).sqrt() / point - 1.0).abs() < 1e-12;
        assert!(centre(below.slew_s(), above.slew_s(), point.slew_s()));
        assert!(centre(below.load_f(), above.load_f(), point.load_f()));
        assert!((above.load_f() / below.load_f() / ratio.sqrt() - 1.0).abs() < 1e-12);
    }
    // The node checks rerun the closer-slew pilot's checked nodes.
    let checks = dto["node_checks"].as_array().unwrap();
    let earlier_checks = earlier["node_checks"].as_array().unwrap();
    assert_eq!(checks.len(), 10);
    assert_eq!(earlier_checks.len(), 10);
    for (check, before) in checks.iter().zip(earlier_checks) {
        let (event, slew, load) = triple(check);
        let before = triple(before);
        assert_eq!((event, load), (before.0, before.2));
        assert_eq!(slew, events::CLOSER_LOAD_NODE_CHECK);
        let case = at(&closer_load, (event, slew, load));
        let node = events::CLOSER_SLEW_CHECKED_NODE as u8;
        let stored = case_at(&inputs, CaseKind::Calibration, (event, node, load));
        assert_eq!(
            (case.slew_s(), case.load_f()),
            (stored.slew_s(), stored.load_f())
        );
        expected.insert((event, slew, load));
    }
    assert_eq!(
        policy.conditions().iter().copied().collect::<BTreeSet<_>>(),
        expected
    );
}

// Each listed deck keeps its role's calibration recipe: against the
// calibration deck of its event at the 80 ps node and the lower node of its
// load cell, only comment lines, the input waveform and the load line differ.
#[test]
fn closer_load_decks_keep_each_role_s_calibration_recipe() {
    let (inputs, uneven, profile) = closer_load();
    let mut compared = 0;
    for (kind, node_kind) in [
        (CaseKind::Pilot, CaseKind::Calibration),
        (
            CaseKind::PilotInitialControl,
            CaseKind::CalibrationInitialControl,
        ),
        (
            CaseKind::PilotFinalControl,
            CaseKind::CalibrationFinalControl,
        ),
    ] {
        for case in listed_closer_load_cases(&inputs, kind).iter().step_by(37) {
            let id = case.id();
            let load = if id.slew_index() == events::CLOSER_LOAD_NODE_CHECK {
                id.load_index()
            } else {
                id.load_index() / 2
            };
            let node = case_at(&inputs, node_kind, (id.event().get(), 3, load));
            for level in 0..3 {
                let a = render_deck(&inputs, &profile, case, level).unwrap();
                let b = render_deck(&inputs, &uneven, &node, level).unwrap();
                assert_eq!(a.lines().count(), b.lines().count());
                for (x, y) in a.lines().zip(b.lines()).filter(|(x, y)| x != y) {
                    assert!(
                        x.starts_with('*') || x.contains("PWL(") || x.starts_with("C_LOAD OUT 0 "),
                        "{x} / {y}"
                    );
                }
                compared += 1;
            }
        }
    }
    assert!(compared >= 90, "{compared}");
}

// The node checks' switching decks must be the calibration's, apart from their
// comment lines, or a matching row would prove nothing about the route.
#[test]
fn closer_load_node_check_decks_are_their_calibration_decks() {
    let (inputs, uneven, profile) = closer_load();
    let mut compared = 0;
    for case in listed_closer_load_cases(&inputs, CaseKind::Pilot) {
        let id = case.id();
        if id.slew_index() != events::CLOSER_LOAD_NODE_CHECK {
            continue;
        }
        let node = case_at(
            &inputs,
            CaseKind::Calibration,
            (
                id.event().get(),
                events::CLOSER_SLEW_CHECKED_NODE as u8,
                id.load_index(),
            ),
        );
        for level in 0..3 {
            let a = render_deck(&inputs, &profile, &case, level).unwrap();
            let b = render_deck(&inputs, &uneven, &node, level).unwrap();
            let body = |deck: &str| {
                deck.lines()
                    .filter(|line| !line.starts_with('*'))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            assert_eq!(body(&a), body(&b));
            compared += 1;
        }
    }
    assert_eq!(compared, 30);
}

// Raw retirement needs every switching deck to be unshared, and the run's
// size rests on these counts.
#[test]
fn closer_load_switching_decks_are_never_shared() {
    use std::collections::HashSet;
    let (inputs, _, profile) = closer_load();
    let distinct = |kinds: &[CaseKind]| {
        let mut decks = HashSet::new();
        let mut requests = 0;
        for kind in kinds {
            for case in listed_closer_load_cases(&inputs, *kind) {
                for level in 0..3 {
                    decks.insert(render_deck(&inputs, &profile, &case, level).unwrap());
                    requests += 1;
                }
            }
        }
        (requests, decks.len())
    };
    assert_eq!(distinct(&[CaseKind::Pilot]), (1_782, 1_782));
    let (requests, controls) =
        distinct(&[CaseKind::PilotInitialControl, CaseKind::PilotFinalControl]);
    assert_eq!(requests, 3_564);
    assert_eq!(controls, 1_176);
}

#[test]
fn closer_load_rows_never_pass_as_other_off_grid_or_calibration_rows() {
    let (inputs, uneven, profile) = closer_load();
    let (_, _, probe) = interior_probe();
    let (_, _, slew) = closer_slew();
    let case = listed_closer_load_cases(&inputs, CaseKind::Pilot).swap_remove(0);
    let (bytes, row) = crate::cell_current::model::test_saved_row(&inputs, &profile, &case);
    assert_eq!(
        crate::cell_current::model::parse_row_artifact(&bytes, &inputs, &profile).unwrap(),
        row
    );
    for other in [&uneven, &probe, &slew] {
        assert!(crate::cell_current::model::parse_row_artifact(&bytes, &inputs, other).is_err());
    }
}

// The closer-load names reach 27; the bound admits them and nothing at 32.
#[test]
fn pilot_case_indices_stay_below_thirty_two() {
    use crate::cell_current::{CaseId, EventId};
    let event = EventId::try_new(0).unwrap();
    for kind in [
        CaseKind::Pilot,
        CaseKind::PilotInitialControl,
        CaseKind::PilotFinalControl,
    ] {
        assert!(CaseId::try_new(event, kind, 31, 31).is_ok());
        assert!(CaseId::try_new(event, kind, 32, 0).is_err());
        assert!(CaseId::try_new(event, kind, 0, 32).is_err());
    }
}

#[test]
fn the_closer_load_policy_refuses_a_changed_list_probe_or_closer_slew_policy() {
    let (inputs, uneven, _) = fixture();
    let dto: serde_json::Value = serde_json::from_slice(CLOSER_LOAD_POLICY_BYTES).unwrap();
    let mut changed = dto.clone();
    changed["conditions"].as_array_mut().unwrap().pop();
    assert!(parse(&serde_json::to_vec(&changed).unwrap(), &inputs, &uneven).is_err());
    for field in ["probe_policy_sha256", "closer_slew_policy_sha256"] {
        let mut changed = dto.clone();
        changed[field] = "0".repeat(64).into();
        assert!(parse(&serde_json::to_vec(&changed).unwrap(), &inputs, &uneven).is_err());
    }
}

#[test]
fn the_interior_probe_policy_refuses_a_changed_list() {
    let (inputs, uneven, _) = fixture();
    let mut dto: serde_json::Value = serde_json::from_slice(INTERIOR_PROBE_POLICY_BYTES).unwrap();
    dto["conditions"].as_array_mut().unwrap().pop();
    let changed = serde_json::to_vec(&dto).unwrap();
    assert!(parse(&changed, &inputs, &uneven).is_err());
}
