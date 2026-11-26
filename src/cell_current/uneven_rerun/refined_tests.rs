//! The refined grid and its new-node policy
//! (`docs/development/uneven-grid-refined-plan.md`).

use super::*;
use crate::cell_current::types::HeldOutSet;
use crate::cell_current::{deck::render_deck, parse_inputs, parse_profile, Case, Cell};

struct Refined {
    inputs: InputManifest,
    uneven_inputs: InputManifest,
    uneven: ReferenceProfile,
    refined: ReferenceProfile,
    policy: RerunPolicy,
    rung: ReferenceProfile,
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/cell-current")
            .join(name),
    )
    .unwrap()
}

fn refined() -> Refined {
    use super::super::uneven_grid::{
        parse as profile, POLICY_BYTES as UNEVEN, REFINED_POLICY_BYTES,
    };
    let inputs = parse_inputs(&read("input-manifest-r2-calibration-uneven-refined.json")).unwrap();
    let uneven_inputs =
        parse_inputs(&read("input-manifest-r2-calibration-uneven-grid.json")).unwrap();
    let base_inputs = parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let base = parse_profile(
        &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let uneven = profile(UNEVEN, &uneven_inputs, &base_inputs, &base).unwrap();
    let refined = profile(REFINED_POLICY_BYTES, &inputs, &base_inputs, &base).unwrap();
    // Each policy belongs only to its own inputs.
    assert!(profile(UNEVEN, &inputs, &base_inputs, &base).is_err());
    assert!(profile(REFINED_POLICY_BYTES, &uneven_inputs, &base_inputs, &base).is_err());
    let policy = parse(REFINED_NODE_POLICY_BYTES, &inputs, &refined).unwrap();
    let rung = policy
        .rung_profile(&refined, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    Refined {
        inputs,
        uneven_inputs,
        uneven,
        refined,
        policy,
        rung,
    }
}

fn key(case: &Case) -> (u16, u8, u8) {
    let id = case.id();
    (id.event().get(), id.slew_index(), id.load_index())
}

#[test]
fn the_refined_grid_keeps_every_uneven_node_and_adds_geometric_midpoints() {
    let f = refined();
    assert_eq!(f.inputs.calibration_grid(), CalibrationGrid::UnevenRefined);
    let refined = events::cases(&f.inputs, CaseKind::Calibration).unwrap();
    let uneven = events::cases(&f.uneven_inputs, CaseKind::Calibration).unwrap();
    assert_eq!(refined.len(), 31_872);
    assert_eq!(
        CalibrationGrid::UnevenRefined.calibration_conditions(),
        31_872
    );
    let at: std::collections::BTreeMap<_, _> = refined.iter().map(|c| (key(c), c)).collect();
    // Every uneven node keeps its exact coordinates at its mapped index.
    for case in &uneven {
        let (event, slew, load) = key(case);
        let (s, l) = events::refined_node_of_uneven(slew, load);
        assert!(!events::is_new_refined_node(s, l));
        let node = at[&(event, s, l)];
        assert_eq!(node.slew_s().to_bits(), case.slew_s().to_bits());
        assert_eq!(node.load_f().to_bits(), case.load_f().to_bits());
    }
    // Every other node is new and the geometric midpoint of its neighbours on
    // the axis where its index is odd; there are 20,454.
    let mut new = 0;
    for case in &refined {
        let (event, slew, load) = key(case);
        if !events::is_new_refined_node(slew, load) {
            continue;
        }
        new += 1;
        if slew % 2 == 1 && slew < 10 {
            let (a, b) = (at[&(event, slew - 1, load)], at[&(event, slew + 1, load)]);
            assert_eq!(case.slew_s(), (a.slew_s() * b.slew_s()).sqrt());
            assert_eq!(b.slew_s(), 2.0 * a.slew_s());
        }
        if load % 2 == 1 {
            let (a, b) = (at[&(event, slew, load - 1)], at[&(event, slew, load + 1)]);
            assert_eq!(case.load_f(), (a.load_f() * b.load_f()).sqrt());
        }
    }
    assert_eq!(new, 20_454);
    assert_eq!(new + uneven.len(), refined.len());
    // The shapes are the declared ones, with strictly increasing axes.
    for event in events::catalogue() {
        let cases: Vec<_> = refined
            .iter()
            .filter(|case| case.id().event() == event.id())
            .collect();
        let (slews, loads) = CalibrationGrid::UnevenRefined.shape(event.cell());
        assert_eq!(slews, 16);
        assert_eq!(
            loads,
            match event.cell() {
                Cell::Mux2_2 => 25,
                Cell::Clkbuf16 => 29,
                _ => 23,
            }
        );
        assert_eq!(cases.len(), slews * loads);
        for pair in cases.windows(2) {
            if pair[0].id().slew_index() == pair[1].id().slew_index() {
                assert!(pair[0].load_f() < pair[1].load_f());
            } else {
                assert!(pair[0].slew_s() < pair[1].slew_s());
            }
        }
    }
    // The new fast slews are exactly the interior probe's slews.
    let probe = events::interior_probe_cases(&f.uneven_inputs, CaseKind::Pilot).unwrap();
    for case in &probe {
        let (event, slew, load) = key(case);
        let node = at[&(event, 2 * slew + 1, 2 * load + 1)];
        assert_eq!(node.slew_s().to_bits(), case.slew_s().to_bits());
        assert_eq!(node.load_f().to_bits(), case.load_f().to_bits());
    }
    // Indices up to 28 are names; the bound admits nothing at 29.
    let event = crate::cell_current::EventId::try_new(0).unwrap();
    assert!(crate::cell_current::CaseId::try_new(event, CaseKind::Calibration, 28, 28).is_ok());
    assert!(crate::cell_current::CaseId::try_new(event, CaseKind::Calibration, 29, 0).is_err());
}

#[test]
fn no_new_refined_node_is_a_consumed_held_out_point() {
    let f = refined();
    let fine = parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let new: Vec<Case> = events::cases(&f.inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .filter(|case| events::is_new_refined_node(case.id().slew_index(), case.id().load_index()))
        .collect();
    let sets = [
        (&fine, HeldOutSet::Quarter),
        (&fine, HeldOutSet::OuterTwelfths),
        (&f.uneven_inputs, HeldOutSet::UnevenCellCentres),
        (&f.uneven_inputs, HeldOutSet::UnevenLowerCellCentres),
    ];
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-3 * b;
    let mut checked = 0;
    for (manifest, set) in sets {
        let held_out = manifest.clone().with_held_out_set(set).unwrap();
        for consumed in events::cases(&held_out, CaseKind::HeldOut).unwrap() {
            for case in new
                .iter()
                .filter(|case| case.id().event() == consumed.id().event())
            {
                assert!(
                    !(near(case.slew_s(), consumed.slew_s())
                        && near(case.load_f(), consumed.load_f())),
                    "{set:?} {:?}",
                    case.id()
                );
                checked += 1;
            }
        }
    }
    // Four sets of four points per event.
    assert_eq!(checked, 16 * new.len());
}

#[test]
fn the_refined_profile_is_the_uneven_profile_on_the_refined_inputs() {
    let f = refined();
    assert!(f.refined.uneven_calibration() && f.refined.uneven_rerun().is_none());
    assert_ne!(f.refined.profile_sha256(), f.uneven.profile_sha256());
    assert_eq!(
        f.refined.profile_sha256().as_str(),
        format!(
            "{:x}",
            DigestSha256::digest(super::super::uneven_grid::REFINED_POLICY_BYTES)
        )
    );
    assert_eq!(
        f.refined.calibration_base_profile_sha256(),
        f.uneven.calibration_base_profile_sha256()
    );
    assert_eq!(f.refined.policy_sha256(), f.uneven.policy_sha256());
    assert_eq!(f.refined.trace_limits(), f.uneven.trace_limits());
    f.refined.verify_inputs(&f.inputs).unwrap();
    assert!(f.refined.verify_inputs(&f.uneven_inputs).is_err());
    // Saved rows resample onto these grids, so they must be the same.
    for event in events::catalogue() {
        let a = f.refined.event_grid(event.id()).unwrap();
        let b = f.uneven.event_grid(event.id()).unwrap();
        assert_eq!(a.time_grid_s(), b.time_grid_s());
        assert_eq!(a.analysis_window(), b.analysis_window());
    }
    assert_eq!(
        f.refined.final_control_recipe().settling_window(),
        f.uneven.final_control_recipe().settling_window()
    );
}

/// Every request of `nodes` per event, rendered on both grids, is the same deck.
fn assert_same_decks(f: &Refined, nodes: &[(u8, u8)], events: &[u16]) -> usize {
    let mut compared = 0;
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let refined = events::cases(&f.inputs, kind).unwrap();
        let uneven = events::cases(&f.uneven_inputs, kind).unwrap();
        let at: std::collections::BTreeMap<_, _> = refined.iter().map(|c| (key(c), c)).collect();
        for case in uneven.iter().filter(|case| {
            let (event, slew, load) = key(case);
            events.contains(&event) && nodes.contains(&(slew, load))
        }) {
            let (event, slew, load) = key(case);
            let (s, l) = events::refined_node_of_uneven(slew, load);
            for level in 0..3 {
                assert_eq!(
                    render_deck(&f.inputs, &f.refined, at[&(event, s, l)], level).unwrap(),
                    render_deck(&f.uneven_inputs, &f.uneven, case, level).unwrap(),
                    "{:?} level {level}",
                    case.id()
                );
                compared += 1;
            }
        }
    }
    compared
}

// The uneven rows enter the refined model unchanged, so each uneven node's
// nine requests must render the same decks on the refined grid.
#[test]
fn uneven_nodes_render_the_same_decks_on_the_refined_grid() {
    let f = refined();
    let every_event: Vec<u16> = (0..84).collect();
    // Both corners, the last factor-2 slew, the first uniform-sixths slew and
    // a middle load, for every event.
    let nodes = [(0, 0), (5, 3), (6, 4), (10, 11), (0, 11)];
    assert_eq!(assert_same_decks(&f, &nodes, &every_event), 84 * 5 * 9);
    // Every node of one event of each cell type.
    let all: Vec<(u8, u8)> = (0..11).flat_map(|s| (0..15).map(move |l| (s, l))).collect();
    let compared = assert_same_decks(&f, &all, &[0, 2, 10, 34, 36]);
    assert_eq!(compared, (12 + 12 + 13 + 15 + 12) * 11 * 9);
}

#[test]
fn the_new_node_policy_runs_every_new_node_with_the_calibration_recipe() {
    let f = refined();
    let listed: Vec<(u16, u8, u8)> = events::cases(&f.inputs, CaseKind::Calibration)
        .unwrap()
        .iter()
        .map(key)
        .filter(|(_, slew, load)| events::is_new_refined_node(*slew, *load))
        .collect();
    assert_eq!(f.policy.conditions(), listed.as_slice());
    assert_eq!(listed.len(), 20_454);
    assert!(f.policy.is_refined_nodes());
    assert_eq!(f.policy.rungs(), &REFINED_NODE_RUNGS);
    let rung = f.policy.rungs()[0];
    assert_eq!(
        (
            rung.truncation_scale,
            rung.voltage_scale,
            rung.switch_matrix_solver
        ),
        (1.0, 1.0, false)
    );
    assert!(rung.corner_step_ends && !rung.retain_raws && !rung.interior_probe);
    assert!(f.rung.corner_step_ends() && !f.rung.interior_probe());
    assert!(policy_identities().contains(&f.rung.profile_sha256().as_str().to_owned()));
    // The rung renders exactly the calibration decks of its listed nodes and
    // refuses the uneven grid's nodes, whose rows are kept.
    for condition in [listed[0], listed[9_000], listed[listed.len() - 1]] {
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = events::cases(&f.inputs, kind)
                .unwrap()
                .into_iter()
                .find(|case| key(case) == condition)
                .unwrap();
            for level in 0..3 {
                assert_eq!(
                    render_deck(&f.inputs, &f.rung, &case, level).unwrap(),
                    render_deck(&f.inputs, &f.refined, &case, level).unwrap()
                );
            }
        }
    }
    let kept = events::cases(&f.inputs, CaseKind::Calibration).unwrap()[0].clone();
    assert!(!events::is_new_refined_node(
        kept.id().slew_index(),
        kept.id().load_index()
    ));
    assert!(render_deck(&f.inputs, &f.rung, &kept, 0).is_err());
}

#[test]
fn the_new_node_policy_belongs_only_to_the_refined_grid() {
    let f = refined();
    // Not on the uneven grid, and no uneven-grid policy on the refined grid.
    assert!(parse(REFINED_NODE_POLICY_BYTES, &f.uneven_inputs, &f.uneven).is_err());
    assert!(parse(REFINED_NODE_POLICY_BYTES, &f.inputs, &f.uneven).is_err());
    for bytes in [
        POLICY_BYTES,
        CORNER_STEP_POLICY_BYTES,
        PRECISION_CHECK_POLICY_BYTES,
        LOWER_CELLS_PRECISION_CHECK_POLICY_BYTES,
        INTERIOR_PROBE_POLICY_BYTES,
        CLOSER_SLEW_POLICY_BYTES,
        CLOSER_LOAD_POLICY_BYTES,
    ] {
        assert!(parse(bytes, &f.inputs, &f.refined).is_err());
    }
    // And no refined-grid policy on the uneven grid.
    for bytes in [REFINED_LADDER_POLICY_BYTES, REFINED_PROBE_POLICY_BYTES] {
        assert!(parse(bytes, &f.uneven_inputs, &f.uneven).is_err());
        assert!(parse(bytes, &f.inputs, &f.uneven).is_err());
    }
    // Only its exact bytes parse.
    let dto: serde_json::Value = serde_json::from_slice(REFINED_NODE_POLICY_BYTES).unwrap();
    let mut changed = dto.clone();
    changed["conditions"].as_array_mut().unwrap().pop();
    assert!(parse(
        &serde_json::to_vec(&changed).unwrap(),
        &f.inputs,
        &f.refined
    )
    .is_err());
    // It has no calibration source to check.
    let root = std::env::temp_dir().join("powerscope-refined-no-source.json");
    assert!(verify_source(&root, &f.policy, &f.inputs, &f.refined)
        .unwrap_err()
        .to_string()
        .contains("refined grid's new nodes"));
    // A row saved under the new-node rung parses only there.
    let case = events::cases(&f.inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .find(|case| key(case) == f.policy.conditions()[0])
        .unwrap();
    let (bytes, row) = crate::cell_current::model::test_saved_row(&f.inputs, &f.rung, &case);
    assert_eq!(
        crate::cell_current::model::parse_row_artifact(&bytes, &f.inputs, &f.rung).unwrap(),
        row
    );
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &f.inputs, &f.refined).is_err());
    assert!(
        crate::cell_current::model::parse_row_artifact(&bytes, &f.uneven_inputs, &f.uneven)
            .is_err()
    );
}

// At the interior probe's points the new nodes render the probe's decks, so
// their rows should equal the probe's saved rows: the plan's node check.
#[test]
fn new_nodes_at_probe_points_render_the_probe_decks() {
    let f = refined();
    let probe_policy = parse(INTERIOR_PROBE_POLICY_BYTES, &f.uneven_inputs, &f.uneven).unwrap();
    let probe = probe_policy
        .rung_profile(
            &f.uneven,
            probe_policy.rungs()[0],
            probe_policy.conditions().to_vec(),
        )
        .unwrap();
    let mut compared = 0;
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
        let nodes: std::collections::BTreeMap<_, _> = events::cases(&f.inputs, node_kind)
            .unwrap()
            .into_iter()
            .map(|case| (key(&case), case))
            .collect();
        let cases = events::interior_probe_cases(&f.uneven_inputs, probe_kind).unwrap();
        for case in cases.iter().step_by(97) {
            let (event, slew, load) = key(case);
            let node = &nodes[&(event, 2 * slew + 1, 2 * load + 1)];
            for level in 0..3 {
                let body = |deck: String| {
                    deck.lines()
                        .filter(|line| !line.starts_with('*'))
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    body(render_deck(&f.inputs, &f.rung, node, level).unwrap()),
                    body(render_deck(&f.uneven_inputs, &probe, case, level).unwrap()),
                    "{:?}",
                    case.id()
                );
                compared += 1;
            }
        }
    }
    assert_eq!(compared, 3 * 3 * 2_070usize.div_ceil(97));
}

// The committed test above samples; this renders every uneven node's nine
// requests on both grids.
#[test]
#[ignore = "renders all 102,762 uneven-node requests on both grids (about 75 s in release)"]
fn every_uneven_node_renders_the_same_decks_on_the_refined_grid() {
    let f = refined();
    let all: Vec<(u8, u8)> = (0..11).flat_map(|s| (0..15).map(move |l| (s, l))).collect();
    let every_event: Vec<u16> = (0..84).collect();
    assert_eq!(assert_same_decks(&f, &all, &every_event), 102_762);
}

/// Preparation harness: render every request of the new-node run once, check
/// that no switching deck is shared and count the distinct decks the run
/// simulates. No simulator runs.
#[test]
#[ignore = "renders all 184,086 new-node requests (a few minutes in release)"]
fn refined_new_node_deck_counts() {
    use std::collections::HashSet;
    let f = refined();
    let listed: std::collections::BTreeSet<_> = f.policy.conditions().iter().copied().collect();
    let count = |kinds: &[CaseKind]| {
        let mut decks = HashSet::new();
        let mut requests = 0;
        for kind in kinds {
            for case in events::cases(&f.inputs, *kind).unwrap() {
                if !listed.contains(&key(&case)) {
                    continue;
                }
                for level in 0..3 {
                    decks.insert(render_deck(&f.inputs, &f.rung, &case, level).unwrap());
                    requests += 1;
                }
            }
        }
        (requests, decks.len())
    };
    let switching = count(&[CaseKind::Calibration]);
    let controls = count(&[
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]);
    println!(
        "{}",
        serde_json::json!({
            "conditions": listed.len(),
            "switching_requests": switching.0,
            "distinct_switching_decks": switching.1,
            "control_requests": controls.0,
            "distinct_control_decks": controls.1,
        })
    );
    assert_eq!(switching, (61_362, 61_362));
    assert_eq!(controls.0, 122_724);
}

/// The new-node run's 50 invalid conditions, in canonical order
/// (`docs/development/uneven-grid-refined-run-results.md`).
const REFINED_INVALID: [(u16, u8, u8); 50] = [
    (1, 3, 3),
    (1, 5, 0),
    (1, 9, 19),
    (2, 5, 17),
    (2, 6, 11),
    (2, 7, 10),
    (2, 9, 11),
    (2, 9, 19),
    (3, 0, 1),
    (5, 7, 21),
    (7, 1, 8),
    (7, 3, 5),
    (7, 3, 6),
    (7, 5, 2),
    (12, 4, 9),
    (13, 0, 23),
    (13, 1, 0),
    (13, 2, 1),
    (19, 7, 7),
    (21, 3, 2),
    (21, 5, 24),
    (32, 9, 5),
    (33, 4, 15),
    (33, 4, 23),
    (34, 1, 23),
    (34, 7, 14),
    (34, 7, 16),
    (34, 9, 7),
    (34, 9, 10),
    (34, 9, 11),
    (34, 9, 20),
    (34, 9, 22),
    (34, 14, 25),
    (35, 0, 11),
    (35, 11, 9),
    (35, 11, 13),
    (35, 12, 11),
    (36, 7, 7),
    (36, 7, 19),
    (41, 7, 8),
    (41, 7, 12),
    (56, 0, 3),
    (58, 4, 9),
    (58, 4, 19),
    (58, 5, 22),
    (70, 1, 14),
    (70, 4, 13),
    (70, 8, 3),
    (70, 8, 9),
    (75, 10, 17),
];

#[test]
fn the_refined_ladder_runs_the_ladder_recipes_on_the_new_node_failures() {
    let f = refined();
    let ladder = parse(REFINED_LADDER_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    assert_eq!(ladder.conditions(), REFINED_INVALID.as_slice());
    assert!(ladder
        .conditions()
        .iter()
        .all(|condition| f.policy.conditions().contains(condition)));
    assert!(!ladder.is_refined_nodes());
    assert_eq!(
        ladder.source_attempt_label(),
        "uneven-refined-calibration-20261103-r2-1-n"
    );
    assert_eq!(
        ladder.source_summary_sha256(),
        "2bcf8bd4a56cc9be4bba689dcc13ae14220aae8db6a5f2424afd1a217215d820"
    );
    // The October ladder's recipes, each compared with revision 15.
    assert_eq!(ladder.rungs(), &REFINED_LADDER_RUNGS);
    for (rung, october) in REFINED_LADDER_RUNGS.iter().zip(RUNGS) {
        assert_eq!(
            *rung,
            RerunRung {
                corner_step_ends: true,
                ..october
            }
        );
    }
    for identities in [
        policy_identities().to_vec(),
        refined_policy_identities().to_vec(),
    ] {
        assert!(identities.contains(&ladder.identity().as_str().to_owned()));
    }
    // Each rung changes only its listed conditions' switching decks.
    let listed = REFINED_INVALID[0];
    let at = |kind| {
        events::cases(&f.inputs, kind)
            .unwrap()
            .into_iter()
            .find(|case| key(case) == listed)
            .unwrap()
    };
    for &rung in ladder.rungs() {
        let profile = ladder
            .rung_profile(&f.refined, rung, ladder.conditions().to_vec())
            .unwrap();
        assert!(profile.corner_step_ends());
        for level in 0..3 {
            let switching = at(CaseKind::Calibration);
            assert_ne!(
                render_deck(&f.inputs, &profile, &switching, level).unwrap(),
                render_deck(&f.inputs, &f.refined, &switching, level).unwrap()
            );
            for kind in [
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let control = at(kind);
                assert_eq!(
                    render_deck(&f.inputs, &profile, &control, level).unwrap(),
                    render_deck(&f.inputs, &f.refined, &control, level).unwrap()
                );
            }
        }
        assert!(render_deck(
            &f.inputs,
            &profile,
            &f.policy_case(f.policy.conditions()[0]),
            0
        )
        .is_err());
    }
    // Only its exact bytes parse, and only on the refined inputs.
    assert!(parse(REFINED_LADDER_POLICY_BYTES, &f.uneven_inputs, &f.uneven).is_err());
    assert!(parse(REFINED_LADDER_POLICY_BYTES, &f.inputs, &f.uneven).is_err());
    let dto: serde_json::Value = serde_json::from_slice(REFINED_LADDER_POLICY_BYTES).unwrap();
    for (field, value) in [
        ("source_policy_sha256", serde_json::json!("0".repeat(64))),
        ("conditions", serde_json::json!([[1, 3, 3]])),
    ] {
        let mut changed = dto.clone();
        changed[field] = value;
        assert!(parse(
            &serde_json::to_vec(&changed).unwrap(),
            &f.inputs,
            &f.refined
        )
        .is_err());
    }
}

impl Refined {
    fn policy_case(&self, condition: (u16, u8, u8)) -> Case {
        events::cases(&self.inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .find(|case| key(case) == condition)
            .unwrap()
    }
}

/// A synthetic terminal new-node run: every listed new node, `invalid` ones
/// invalid. Returns its summary path.
fn new_node_run(
    root: &std::path::Path,
    f: &Refined,
    label: &str,
    invalid: &[(u16, u8, u8)],
) -> std::path::PathBuf {
    let directory = root.join(label);
    std::fs::create_dir_all(directory.join("cases")).unwrap();
    let mut cases = Vec::new();
    let mut hashes = serde_json::Map::new();
    let listed: BTreeSet<_> = f.policy.conditions().iter().copied().collect();
    let new_nodes = events::cases(&f.inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .filter(|case| listed.contains(&key(case)));
    for (index, case) in new_nodes.enumerate() {
        let state = if invalid.contains(&key(&case)) {
            "invalid"
        } else {
            "validated"
        };
        let path = format!("cases/case-{index:04}.json");
        let bytes = serde_json::to_vec(&serde_json::json!({
            "case": {"case_id": case.id(), "state": state},
            "reference": null,
        }))
        .unwrap();
        std::fs::write(directory.join(&path), &bytes).unwrap();
        hashes.insert(
            path.clone(),
            format!("{:x}", DigestSha256::digest(&bytes)).into(),
        );
        cases.push(serde_json::json!({"case_id": case.id(), "path": path}));
    }
    let as_json = |conditions: &[(u16, u8, u8)]| {
        conditions
            .iter()
            .map(|(event, slew, load)| serde_json::json!([event, slew, load]))
            .collect::<Vec<_>>()
    };
    let summary = serde_json::json!({
        "format": "powerscope-cell-current-calibration-v1",
        "attempt_label": label,
        "outcome": "finished_with_failures",
        "input_manifest_sha256": f.inputs.original_bytes_sha256(),
        "profile_sha256": f.rung.profile_sha256(),
        "cases": cases,
        "artifact_sha256": hashes,
        "native_evidence": {"failed_point_rerun": {
            "policy_sha256": f.policy.identity(),
            "rung": "n",
            "conditions": as_json(f.policy.conditions()),
        }},
    });
    let path = directory.join("summary.json");
    std::fs::write(&path, serde_json::to_vec(&summary).unwrap()).unwrap();
    path
}

#[test]
fn the_refined_ladder_source_is_the_new_node_run_with_exactly_these_failures() {
    let f = refined();
    let ladder = parse(REFINED_LADDER_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    // Removed when the test ends, pass or fail.
    let temp = TempRoot::new("ladder");
    let root = &temp.0;
    let bound = |summary: &std::path::Path, label: &str| {
        let mut bound = ladder.clone();
        bound.source_summary_sha256 = format!(
            "{:x}",
            DigestSha256::digest(std::fs::read(summary).unwrap())
        );
        bound.source_attempt_label = label.to_owned();
        bound
    };
    let summary = new_node_run(root, &f, "source", &REFINED_INVALID);
    // The real policy names the real summary's hash.
    assert!(verify_source(&summary, &ladder, &f.inputs, &f.refined).is_err());
    verify_source(&summary, &bound(&summary, "source"), &f.inputs, &f.refined).unwrap();
    // One more or one fewer invalid condition differs from the list.
    let mut more = REFINED_INVALID.to_vec();
    more.push((83, 15, 21));
    for (name, invalid) in [("more", more), ("fewer", REFINED_INVALID[1..].to_vec())] {
        let summary = new_node_run(root, &f, name, &invalid);
        let error = verify_source(&summary, &bound(&summary, name), &f.inputs, &f.refined)
            .unwrap_err()
            .to_string();
        assert!(error.contains("invalid conditions differ"), "{error}");
    }
    // The source must be the new-node run itself, finished with failures.
    let directory = summary.parent().unwrap();
    let original: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&summary).unwrap()).unwrap();
    for (pointer, value) in [
        ("/outcome", serde_json::json!("blocked")),
        (
            "/profile_sha256",
            serde_json::json!(f.refined.profile_sha256()),
        ),
        (
            "/native_evidence/failed_point_rerun/rung",
            serde_json::json!("a"),
        ),
        (
            "/native_evidence/failed_point_rerun/policy_sha256",
            serde_json::json!("0".repeat(64)),
        ),
        (
            "/input_manifest_sha256",
            serde_json::json!(f.uneven_inputs.original_bytes_sha256()),
        ),
    ] {
        let mut changed = original.clone();
        *changed.pointer_mut(pointer).unwrap() = value;
        let path = directory.join(format!("summary{}.json", pointer.replace('/', "-")));
        std::fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        assert!(
            verify_source(&path, &bound(&path, "source"), &f.inputs, &f.refined).is_err(),
            "{pointer}"
        );
    }
}

struct TempRoot(std::path::PathBuf);

impl TempRoot {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("droop-refined-{name}-test-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Checks the real new-node run when `POWERSCOPE_REFINED_RERUN_SOURCE` names
/// its summary (157.8 MB, over the uneven grid's 128 MiB cap). Reads files only.
#[test]
#[ignore = "reads the retained new-node run named by POWERSCOPE_REFINED_RERUN_SOURCE"]
fn the_retained_new_node_run_matches_the_refined_ladder() {
    let f = refined();
    let ladder = parse(REFINED_LADDER_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    let path = std::env::var_os("POWERSCOPE_REFINED_RERUN_SOURCE")
        .expect("POWERSCOPE_REFINED_RERUN_SOURCE");
    verify_source(std::path::Path::new(&path), &ladder, &f.inputs, &f.refined).unwrap();
}

/// The refined probe's policy and its rung's profile
/// (`docs/development/uneven-grid-refined-probe.md`).
fn refined_probe(f: &Refined) -> (RerunPolicy, ReferenceProfile) {
    let policy = parse(REFINED_PROBE_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    let rung = policy
        .rung_profile(&f.refined, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    (policy, rung)
}

/// The probe's ten node checks: each cell type's first event at load node 4
/// and its last at load node 5, on the 755 ps node.
const REFINED_PROBE_NODE_CHECKS: [(u16, u8, u8); 10] = [
    (0, 16, 4),
    (1, 16, 5),
    (2, 16, 4),
    (9, 16, 5),
    (10, 16, 4),
    (33, 16, 5),
    (34, 16, 4),
    (35, 16, 5),
    (36, 16, 4),
    (83, 16, 5),
];

#[test]
fn the_refined_probe_puts_ten_points_per_region_at_refined_cell_centres() {
    let f = refined();
    let (policy, rung) = refined_probe(&f);
    let cases = events::refined_probe_cases(&f.inputs, CaseKind::Pilot).unwrap();
    let listed: Vec<_> = cases.iter().map(key).collect();
    // The pilot kinds on the refined inputs are exactly the probe's, all listed.
    let pilot: Vec<_> = events::cases(&f.inputs, CaseKind::Pilot)
        .unwrap()
        .iter()
        .map(key)
        .collect();
    assert_eq!(pilot, listed);
    assert_eq!(policy.conditions(), listed.as_slice());
    assert_eq!(listed.len(), 1_690);
    assert!(listed.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(events::refined_probe_cases(&f.uneven_inputs, CaseKind::Pilot).is_err());
    assert!(events::refined_probe_cases(&f.inputs, CaseKind::Calibration).is_err());

    // The interior probe's rung: the calibration recipe, revision 15, pilot
    // kinds and row-to-raw residuals.
    assert_eq!(policy.rungs(), &INTERIOR_PROBE_RUNGS);
    assert!(rung.interior_probe() && rung.corner_step_ends() && rung.records_row_residuals());
    for identities in [
        policy_identities().to_vec(),
        refined_policy_identities().to_vec(),
    ] {
        assert!(identities.contains(&policy.identity().as_str().to_owned()));
    }
    assert_eq!(
        policy.source_attempt_label(),
        "uneven-refined-calibration-20261103-r2-1-n"
    );
    assert_eq!(
        policy.source_summary_sha256(),
        "2bcf8bd4a56cc9be4bba689dcc13ae14220aae8db6a5f2424afd1a217215d820"
    );
    let dto: serde_json::Value = serde_json::from_slice(REFINED_PROBE_POLICY_BYTES).unwrap();
    assert_eq!(
        dto["model_sha256"],
        "4ed25c8d430a2a8257646cd0a496bb8404eb97f5f4ad4817a90ca63135cc6b31"
    );

    // Each point is the geometric centre, on both axes, of the refined cell
    // its indices name; each event has ten fast and ten slow points.
    let nodes: std::collections::BTreeMap<_, _> = events::cases(&f.inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .map(|case| (key(&case), case))
        .collect();
    let mut regions: std::collections::BTreeMap<u16, [usize; 2]> = Default::default();
    let mut checks = Vec::new();
    for case in &cases {
        let (event, slew, load) = key(case);
        if slew == events::REFINED_PROBE_NODE_CHECK {
            let node = &nodes[&(event, events::REFINED_PROBE_CHECKED_SLEW as u8, load)];
            assert_eq!(node.slew_s().to_bits(), case.slew_s().to_bits());
            assert_eq!(node.load_f().to_bits(), case.load_f().to_bits());
            assert_eq!(node.slew_s(), 755e-12);
            checks.push((event, slew, load));
            continue;
        }
        let (lower, upper) = (
            &nodes[&(event, slew, load)],
            &nodes[&(event, slew + 1, load + 1)],
        );
        assert_eq!(case.slew_s(), (lower.slew_s() * upper.slew_s()).sqrt());
        assert_eq!(case.load_f(), (lower.load_f() * upper.load_f()).sqrt());
        assert!(lower.slew_s() < case.slew_s() && case.slew_s() < upper.slew_s());
        assert!(lower.load_f() < case.load_f() && case.load_f() < upper.load_f());
        let slow = slew >= events::REFINED_PROBE_FIRST_SLOW_CELL;
        assert_eq!(slow, lower.slew_s() >= 320e-12);
        regions.entry(event).or_default()[usize::from(slow)] += 1;
    }
    assert_eq!(regions.len(), 84);
    assert!(regions.values().all(|counts| *counts == [10, 10]));
    assert_eq!(checks, REFINED_PROBE_NODE_CHECKS);
    let stated: Vec<(u16, u8, u8)> = dto["node_checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| {
            let part = |index: usize| check[index].as_u64().unwrap();
            (part(0) as u16, part(1) as u8, part(2) as u8)
        })
        .collect();
    assert_eq!(stated, REFINED_PROBE_NODE_CHECKS);
    // The geometric centres of the slow cells, in ps.
    let slow: BTreeSet<u64> = cases
        .iter()
        .filter(|case| {
            let slew = case.id().slew_index();
            slew >= events::REFINED_PROBE_FIRST_SLOW_CELL
                && slew != events::REFINED_PROBE_NODE_CHECK
        })
        .map(|case| (case.slew_s() * 1e14).round() as u64)
        .collect();
    assert_eq!(
        slow.into_iter().collect::<Vec<_>>(),
        [40_266, 61_849, 87_035, 112_064, 137_022]
    );
}

// The node checks rerun model nodes, so their decks must be the calibration
// decks; the rung renders only the probe's pilot kinds.
#[test]
fn refined_probe_node_checks_render_the_calibration_decks() {
    let f = refined();
    let (_, rung) = refined_probe(&f);
    let body = |deck: String| {
        deck.lines()
            .filter(|line| !line.starts_with('*'))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let mut compared = 0;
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
        let nodes: std::collections::BTreeMap<_, _> = events::cases(&f.inputs, node_kind)
            .unwrap()
            .into_iter()
            .map(|case| (key(&case), case))
            .collect();
        let probe = events::refined_probe_cases(&f.inputs, probe_kind).unwrap();
        for case in probe
            .iter()
            .filter(|case| case.id().slew_index() == events::REFINED_PROBE_NODE_CHECK)
        {
            let (event, _, load) = key(case);
            let node = &nodes[&(event, events::REFINED_PROBE_CHECKED_SLEW as u8, load)];
            for level in 0..3 {
                assert_eq!(
                    body(render_deck(&f.inputs, &rung, case, level).unwrap()),
                    body(render_deck(&f.inputs, &f.refined, node, level).unwrap()),
                    "{:?}",
                    case.id()
                );
                compared += 1;
            }
            assert!(render_deck(&f.inputs, &rung, node, 0).is_err());
        }
    }
    assert_eq!(compared, 3 * 10 * 3);
}

#[test]
fn no_refined_probe_point_is_near_a_consumed_held_out_slew() {
    let f = refined();
    let fine = parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    // Node checks rerun a calibration slew, so they are left out.
    let probe: Vec<Case> = events::refined_probe_cases(&f.inputs, CaseKind::Pilot)
        .unwrap()
        .into_iter()
        .filter(|case| case.id().slew_index() != events::REFINED_PROBE_NODE_CHECK)
        .collect();
    let sets = [
        (&fine, HeldOutSet::Quarter),
        (&fine, HeldOutSet::OuterTwelfths),
        (&f.uneven_inputs, HeldOutSet::UnevenCellCentres),
        (&f.uneven_inputs, HeldOutSet::UnevenLowerCellCentres),
    ];
    let mut closest = f64::INFINITY;
    let mut checked = 0;
    for (manifest, set) in sets {
        let held_out = manifest.clone().with_held_out_set(set).unwrap();
        for consumed in events::cases(&held_out, CaseKind::HeldOut).unwrap() {
            for case in probe
                .iter()
                .filter(|case| case.id().event() == consumed.id().event())
            {
                let apart = (case.slew_s() - consumed.slew_s()).abs() / consumed.slew_s();
                assert!(apart > 1e-3, "{set:?} {:?}", case.id());
                closest = closest.min(apart);
                checked += 1;
            }
        }
    }
    // Four sets of four points per event, against its 20 points.
    assert_eq!(checked, 16 * probe.len());
    // The note's closest distance: 0.28%, at the fast cell from 113 to 160 ps.
    assert!((0.0027..0.0029).contains(&closest), "{closest}");
}

#[test]
fn the_refined_probe_reads_the_new_node_run_and_only_its_exact_policy() {
    let f = refined();
    let (policy, rung) = refined_probe(&f);
    // A row saved under the probe's rung names its pilot condition and parses
    // only there.
    let case = events::refined_probe_cases(&f.inputs, CaseKind::Pilot).unwrap()[0].clone();
    let (bytes, row) = crate::cell_current::model::test_saved_row(&f.inputs, &rung, &case);
    assert_eq!(
        crate::cell_current::model::parse_row_artifact(&bytes, &f.inputs, &rung).unwrap(),
        row
    );
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &f.inputs, &f.refined).is_err());
    assert!(crate::cell_current::model::parse_row_artifact(&bytes, &f.inputs, &f.rung).is_err());
    let temp = TempRoot::new("probe");
    let root = &temp.0;
    let bound = |summary: &std::path::Path| {
        let mut bound = policy.clone();
        bound.source_summary_sha256 = format!(
            "{:x}",
            DigestSha256::digest(std::fs::read(summary).unwrap())
        );
        bound.source_attempt_label = "source".to_owned();
        bound
    };
    // The new-node run is the source whatever its failures.
    let summary = new_node_run(root, &f, "source", &REFINED_INVALID);
    assert!(verify_source(&summary, &policy, &f.inputs, &f.refined).is_err());
    verify_source(&summary, &bound(&summary), &f.inputs, &f.refined).unwrap();
    // But not a ladder rung's summary.
    let original: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&summary).unwrap()).unwrap();
    let mut changed = original.clone();
    changed["native_evidence"]["failed_point_rerun"]["rung"] = "a".into();
    let path = summary.with_file_name("summary-rung-a.json");
    std::fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
    assert!(verify_source(&path, &bound(&path), &f.inputs, &f.refined).is_err());
    // Every probe point is listed, and the source and model are pinned.
    let dto: serde_json::Value = serde_json::from_slice(REFINED_PROBE_POLICY_BYTES).unwrap();
    for (field, value) in [
        ("source_policy_sha256", serde_json::json!("0".repeat(64))),
        (
            "conditions",
            serde_json::json!(dto["conditions"].as_array().unwrap()[1..]),
        ),
    ] {
        let mut changed = dto.clone();
        changed[field] = value;
        assert!(parse(
            &serde_json::to_vec(&changed).unwrap(),
            &f.inputs,
            &f.refined
        )
        .is_err());
    }
}

/// Preparation harness: render every request of the probe once and count the
/// distinct decks it simulates. No simulator runs.
#[test]
#[ignore = "renders all 15,210 refined-probe requests"]
fn refined_probe_deck_counts() {
    use std::collections::HashSet;
    let f = refined();
    let (_, rung) = refined_probe(&f);
    let count = |kinds: &[CaseKind]| {
        let mut decks = HashSet::new();
        let mut requests = 0;
        for kind in kinds {
            for case in events::refined_probe_cases(&f.inputs, *kind).unwrap() {
                for level in 0..3 {
                    decks.insert(render_deck(&f.inputs, &rung, &case, level).unwrap());
                    requests += 1;
                }
            }
        }
        (requests, decks.len())
    };
    let switching = count(&[CaseKind::Pilot]);
    let controls = count(&[CaseKind::PilotInitialControl, CaseKind::PilotFinalControl]);
    println!(
        "{}",
        serde_json::json!({
            "conditions": 1_690,
            "switching_requests": switching.0,
            "distinct_switching_decks": switching.1,
            "control_requests": controls.0,
            "distinct_control_decks": controls.1,
        })
    );
    assert_eq!(switching, (5_070, 5_070));
    assert_eq!(controls, (10_140, 2_175));
}

/// The refined held-out draw (`docs/development/uneven-grid-refined-held-out-design.md`),
/// recomputed here from the fixtures it names, gives exactly the points file's
/// cells; the set's cases are those cells' geometric centres; only the refined
/// grid takes the set.
#[test]
fn the_refined_held_out_draw_reproduces_the_points_file() {
    use sha2::Digest;
    use std::collections::{BTreeMap, BTreeSet};
    let f = refined();
    let bytes = events::REFINED_HELD_OUT_POINTS_BYTES;
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(bytes)),
        events::REFINED_HELD_OUT_POINTS_SHA256
    );
    let points: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(
        points["input_manifest_sha256"],
        f.inputs.original_bytes_sha256().as_str()
    );
    let model = points["model_sha256"].as_str().unwrap();
    assert_eq!(
        model,
        crate::cell_current::acceptance_reference::REFINED_CANDIDATE_SHA256
    );
    assert_eq!(
        points["draw_text"],
        format!("droop refined held-out v1|{model}|<event id>")
    );
    let triple = |value: &serde_json::Value| {
        let list = value.as_array().unwrap();
        let at = |index: usize| list[index].as_u64().unwrap() as usize;
        (at(0) as u16, at(1), at(2))
    };
    let hard: BTreeSet<(u16, usize, usize)> = points["hard_nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(triple)
        .collect();
    assert_eq!(hard.len(), 78);

    // Each event's refined axes, from its calibration cases.
    let calibration = events::cases(&f.inputs, CaseKind::Calibration).unwrap();
    let axes = |event: u16| {
        let own: Vec<&Case> = calibration
            .iter()
            .filter(|case| case.id().event().get() == event)
            .collect();
        let slews: Vec<f64> = own
            .iter()
            .filter(|case| case.id().load_index() == 0)
            .map(|case| case.slew_s())
            .collect();
        let loads: Vec<f64> = own
            .iter()
            .filter(|case| case.id().slew_index() == 0)
            .map(|case| case.load_f())
            .collect();
        (slews, loads)
    };
    // The cells holding a value; both cells beside a node it sits on.
    let cells_of = |axis: &[f64], value: f64| -> Vec<usize> {
        let index = axis.partition_point(|node| *node < value);
        if index < axis.len() && (axis[index] - value).abs() <= 1e-9 * value {
            [index.checked_sub(1), Some(index)]
                .into_iter()
                .flatten()
                .filter(|cell| cell + 1 < axis.len())
                .collect()
        } else {
            vec![index - 1]
        }
    };

    // Cells an earlier calibration point of the same event sits in or on.
    let mut touched: BTreeMap<u16, BTreeSet<(usize, usize)>> = BTreeMap::new();
    for case in events::refined_probe_cases(&f.inputs, CaseKind::Pilot).unwrap() {
        let (event, slew, load) = key(&case);
        if slew != events::REFINED_PROBE_NODE_CHECK {
            touched
                .entry(event)
                .or_default()
                .insert((usize::from(slew), usize::from(load)));
        }
    }
    let conditions = |policy: &[u8]| -> Vec<(u16, usize, usize)> {
        let value: serde_json::Value = serde_json::from_slice(policy).unwrap();
        value["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .map(triple)
            .collect()
    };
    for (event, slew, load_node) in conditions(CLOSER_SLEW_POLICY_BYTES) {
        if (5..15).contains(&slew) {
            let loads = axes(event).1.len();
            for cell in [(2 * load_node).checked_sub(1), Some(2 * load_node)]
                .into_iter()
                .flatten()
                .filter(|cell| cell + 1 < loads)
            {
                touched.entry(event).or_default().insert((slew - 5, cell));
            }
        }
    }
    for (event, slew, load) in conditions(CLOSER_LOAD_POLICY_BYTES) {
        if (16..26).contains(&slew) {
            touched.entry(event).or_default().insert((slew - 16, load));
        }
    }
    // Cells of the four consumed held-out sets.
    let fine = parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let mut consumed: BTreeMap<u16, BTreeSet<(usize, usize)>> = BTreeMap::new();
    for (manifest, set) in [
        (&fine, HeldOutSet::Quarter),
        (&fine, HeldOutSet::OuterTwelfths),
        (&f.uneven_inputs, HeldOutSet::UnevenCellCentres),
        (&f.uneven_inputs, HeldOutSet::UnevenLowerCellCentres),
    ] {
        let held_out = manifest.clone().with_held_out_set(set).unwrap();
        for case in events::cases(&held_out, CaseKind::HeldOut).unwrap() {
            let event = case.id().event().get();
            let (slews, loads) = axes(event);
            for s in cells_of(&slews, case.slew_s()) {
                for l in cells_of(&loads, case.load_f()) {
                    consumed.entry(event).or_default().insert((s, l));
                }
            }
        }
    }

    // The draw.
    for event in 0..84_u16 {
        let (slews, loads) = axes(event);
        let clean = |s: usize, l: usize| {
            !touched
                .get(&event)
                .is_some_and(|cells| cells.contains(&(s, l)))
                && !consumed[&event].contains(&(s, l))
                && [(s, l), (s + 1, l), (s, l + 1), (s + 1, l + 1)]
                    .iter()
                    .all(|&(a, b)| !hard.contains(&(event, a, b)))
        };
        let mut rectangles = Vec::new();
        for s1 in 0..10 {
            for s2 in 10..15 {
                for l1 in 0..12 {
                    for l2 in 12..loads.len() - 1 {
                        if [(s1, l1), (s1, l2), (s2, l1), (s2, l2)]
                            .iter()
                            .all(|&(s, l)| clean(s, l))
                        {
                            rectangles.push(([s1, s2], [l1, l2]));
                        }
                    }
                }
            }
        }
        assert!(rectangles.len() >= 1_000, "{event}");
        let digest = sha2::Sha256::digest(format!("droop refined held-out v1|{model}|{event}"));
        let count = rectangles.len() as u128;
        let index = digest.iter().fold(0_u128, |rest, byte| {
            (rest * 256 + u128::from(*byte)) % count
        });
        let drawn = rectangles[index as usize];
        let id = crate::cell_current::EventId::try_new(event).unwrap();
        assert_eq!(
            events::refined_held_out_cells(id).unwrap(),
            drawn,
            "{event}"
        );
        // The set's four cases are the drawn cells' geometric centres.
        let set = f
            .inputs
            .clone()
            .with_held_out_set(HeldOutSet::RefinedDrawn)
            .unwrap();
        if event == 0 {
            assert_eq!(events::cases(&set, CaseKind::HeldOut).unwrap().len(), 336);
        }
        let cases: Vec<Case> = events::cases(&set, CaseKind::HeldOut)
            .unwrap()
            .into_iter()
            .filter(|case| case.id().event() == id)
            .collect();
        assert_eq!(cases.len(), 4);
        for case in cases {
            let (s, l) = (
                drawn.0[usize::from(case.id().slew_index())],
                drawn.1[usize::from(case.id().load_index())],
            );
            assert_eq!(case.slew_s(), (slews[s] * slews[s + 1]).sqrt());
            assert_eq!(case.load_f(), (loads[l] * loads[l + 1]).sqrt());
        }
    }
    // The coordinates, frozen in the text form of the earlier sets.
    let set = f
        .inputs
        .clone()
        .with_held_out_set(HeldOutSet::RefinedDrawn)
        .unwrap();
    let text: String = events::cases(&set, CaseKind::HeldOut)
        .unwrap()
        .iter()
        .map(|case| {
            format!(
                "{},{},{},{:016x},{:016x}\n",
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
                case.slew_s().to_bits(),
                case.load_f().to_bits()
            )
        })
        .collect();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(text.as_bytes())),
        events::REFINED_DRAWN_COORDINATES_SHA256
    );
    // Only the refined grid takes the set.
    assert!(f
        .uneven_inputs
        .clone()
        .with_held_out_set(HeldOutSet::RefinedDrawn)
        .is_err());
    assert!(fine.with_held_out_set(HeldOutSet::RefinedDrawn).is_err());
}

/// The refined held-out set's pre-check: one new node per event at the
/// odd-load corner of its drawn cells, read from the source run where each
/// validated, with the calibration recipe and revision 15, every raw kept.
#[test]
fn the_refined_precision_check_lists_one_new_node_per_event_beside_its_drawn_cells() {
    let f = refined();
    let policy = parse(REFINED_PRECISION_CHECK_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    assert_eq!(policy.rungs(), REFINED_PRECISION_CHECK_RUNGS);
    let rung = REFINED_PRECISION_CHECK_RUNGS[0];
    assert!(rung.corner_step_ends && rung.retain_raws && !rung.interior_probe);
    assert_eq!(policy_identities()[10], policy.identity().as_str());
    assert_eq!(refined_policy_identities()[3], policy.identity().as_str());
    let odd = |load: usize| if load % 2 == 1 { load } else { load + 1 };
    let expected: Vec<(u16, u8, u8)> = (0..84u16)
        .map(|event| {
            let id = crate::cell_current::EventId::try_new(event).unwrap();
            let ([fast, slow], [light, heavy]) = events::refined_held_out_cells(id).unwrap();
            let (slew, load) = if event % 2 == 0 {
                (fast, odd(light))
            } else {
                (slow + 1, odd(heavy))
            };
            (event, slew as u8, load as u8)
        })
        .collect();
    assert_eq!(policy.conditions(), expected);
    assert!(expected
        .iter()
        .all(|(_, slew, load)| events::is_new_refined_node(*slew, *load)));
    // Only the refined inputs and calibration profile take it.
    assert!(parse(
        REFINED_PRECISION_CHECK_POLICY_BYTES,
        &f.uneven_inputs,
        &f.uneven
    )
    .is_err());
    // Its rung keeps the refined calibration recipe: every deck is the
    // calibration's, and events are compared by revision 15.
    let profile = policy
        .rung_profile(&f.refined, rung, policy.conditions().to_vec())
        .unwrap();
    assert!(profile.corner_step_ends());
    for kind in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ] {
        let all = events::cases(&f.inputs, kind).unwrap();
        for condition in [expected[0], expected[23], expected[83]] {
            let case = all.iter().find(|case| key(case) == condition).unwrap();
            for level in 0..3 {
                assert_eq!(
                    render_deck(&f.inputs, &profile, case, level).unwrap(),
                    render_deck(&f.inputs, &f.refined, case, level).unwrap()
                );
            }
        }
    }
}

/// Checks the real refined new-node run when `POWERSCOPE_REFINED_PRECHECK_SOURCE`
/// names its summary: every pre-check node validated there. Reads files only.
#[test]
#[ignore = "reads the retained refined new-node run named by POWERSCOPE_REFINED_PRECHECK_SOURCE"]
fn the_refined_new_node_run_validated_every_pre_check_node() {
    let f = refined();
    let policy = parse(REFINED_PRECISION_CHECK_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    let path = std::env::var_os("POWERSCOPE_REFINED_PRECHECK_SOURCE")
        .expect("POWERSCOPE_REFINED_PRECHECK_SOURCE");
    verify_source(std::path::Path::new(&path), &policy, &f.inputs, &f.refined).unwrap();
}

/// The points file's hard nodes are the model's: every node whose row is a
/// fill (null source) or came from a source other than the two main passes
/// (0, the October calibration, and 5, the refined new-node run), read from
/// the assembly summary named by `POWERSCOPE_REFINED_HELD_OUT_MODEL_SUMMARY`.
/// Rows are ordered event, slew, load. Reads one file only.
#[test]
#[ignore = "reads the refined model's assembly summary named by POWERSCOPE_REFINED_HELD_OUT_MODEL_SUMMARY"]
fn the_points_file_names_the_model_s_hard_nodes() {
    use sha2::Digest;
    let f = refined();
    let path = std::env::var_os("POWERSCOPE_REFINED_HELD_OUT_MODEL_SUMMARY")
        .expect("POWERSCOPE_REFINED_HELD_OUT_MODEL_SUMMARY");
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(&bytes)),
        crate::cell_current::acceptance_reference::REFINED_ASSEMBLY_SUMMARY_SHA256
    );
    let summary: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let selection = summary["selection"].as_array().unwrap();
    let calibration = events::cases(&f.inputs, CaseKind::Calibration).unwrap();
    assert_eq!(selection.len(), calibration.len());
    let hard: Vec<serde_json::Value> = calibration
        .iter()
        .zip(selection)
        .filter(|(_, source)| !matches!(source.as_u64(), Some(0 | 5)))
        .map(|(case, _)| {
            let (event, slew, load) = key(case);
            serde_json::json!([event, slew, load])
        })
        .collect();
    let points: serde_json::Value =
        serde_json::from_slice(events::REFINED_HELD_OUT_POINTS_BYTES).unwrap();
    assert_eq!(hard.len(), 78);
    assert_eq!(serde_json::Value::from(hard), points["hard_nodes"]);
}

/// The refined held-out pre-check's size: its 756 requests and the distinct
/// decks it simulates. No simulator runs.
#[test]
#[ignore = "renders all 756 refined pre-check requests"]
fn refined_precheck_deck_counts() {
    use std::collections::HashSet;
    let f = refined();
    let policy = parse(REFINED_PRECISION_CHECK_POLICY_BYTES, &f.inputs, &f.refined).unwrap();
    let rung = policy
        .rung_profile(
            &f.refined,
            REFINED_PRECISION_CHECK_RUNGS[0],
            policy.conditions().to_vec(),
        )
        .unwrap();
    let count = |kinds: &[CaseKind]| {
        let mut decks = HashSet::new();
        let mut requests = 0;
        for kind in kinds {
            for case in events::cases(&f.inputs, *kind)
                .unwrap()
                .iter()
                .filter(|case| policy.conditions().contains(&key(case)))
            {
                for level in 0..3 {
                    decks.insert(render_deck(&f.inputs, &rung, case, level).unwrap());
                    requests += 1;
                }
            }
        }
        (requests, decks.len())
    };
    let switching = count(&[CaseKind::Calibration]);
    let controls = count(&[
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]);
    println!(
        "{}",
        serde_json::json!({
            "conditions": 84,
            "switching_requests": switching.0,
            "distinct_switching_decks": switching.1,
            "control_requests": controls.0,
            "distinct_control_decks": controls.1,
        })
    );
    assert_eq!(switching, (252, 252));
    assert_eq!(controls, (504, 369));
}
