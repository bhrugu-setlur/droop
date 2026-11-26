use super::*;
use crate::cell_current::model::test_saved_row;
use crate::cell_current::{parse_inputs, parse_profile, Window};

fn fixture() -> (InputManifest, ReferenceProfile, AssemblyPolicy) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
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

fn conditions(inputs: &InputManifest) -> Vec<Condition> {
    events::cases(inputs, CaseKind::Calibration)
        .unwrap()
        .iter()
        .map(|case| {
            let id = case.id();
            (id.event().get(), id.slew_index(), id.load_index())
        })
        .collect()
}

fn case_at(inputs: &InputManifest, condition: Condition) -> Case {
    events::cases(inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .find(|case| {
            let id = case.id();
            (id.event().get(), id.slew_index(), id.load_index()) == condition
        })
        .unwrap()
}

const FILLED: [Condition; 3] = [(23, 2, 4), (34, 5, 9), (34, 6, 14)];

#[test]
fn policy_names_the_calibration_then_each_rerun_rung_and_three_fills() {
    let (inputs, uneven, policy) = fixture();
    let labels: Vec<_> = policy.sources().iter().map(|(label, _)| *label).collect();
    assert_eq!(
        labels,
        [
            "uneven-calibration-20261025-r2-2",
            "uneven-rerun-20261028-r2-1-a",
            "uneven-rerun-20261028-r2-1-b",
            "uneven-rerun-20261028-r2-1-c",
            "uneven-corner-rerun-20261028-r2-1-d",
        ]
    );
    let [ladder, corner, ..] = uneven_rerun::policy_identities();
    let profiles: Vec<_> = policy
        .sources
        .iter()
        .map(|source| (source.profile_sha256.clone(), source.rung))
        .collect();
    assert_eq!(
        profiles,
        [
            (uneven.profile_sha256().as_str().to_owned(), None),
            (ladder.clone(), Some('a')),
            (ladder.clone(), Some('b')),
            (ladder, Some('c')),
            (corner, Some('d')),
        ]
    );
    assert_eq!(
        policy
            .fills
            .iter()
            .map(|fill| fill.condition)
            .collect::<Vec<_>>(),
        FILLED
    );
    // Only the exact bytes, on the uneven inputs and calibration profile, parse.
    let mut changed = POLICY_BYTES.to_vec();
    changed.push(b'\n');
    assert!(parse(&changed, &inputs, &uneven).is_err());
    let rerun = uneven_rerun::parse(uneven_rerun::POLICY_BYTES, &inputs, &uneven).unwrap();
    let rung = rerun
        .rung_profile(&uneven, uneven_rerun::RUNGS[0], rerun.conditions().to_vec())
        .unwrap();
    assert!(parse(POLICY_BYTES, &inputs, &rung).is_err());
}

#[test]
fn the_fill_rule_gives_exactly_the_policy_fills_for_the_unvalidated_conditions() {
    let (inputs, _, policy) = fixture();
    let all = conditions(&inputs);
    let measured: Vec<bool> = all.iter().map(|c| !FILLED.contains(c)).collect();
    assert_eq!(derive_fills(&all, &measured).unwrap(), policy.fills);
    // An interior point takes its loads; one on the last load takes its slews.
    let fills = derive_fills(&all, &measured).unwrap();
    assert_eq!(fills[0].axis, FillAxis::Load);
    assert_eq!(fills[0].neighbours, [(23, 2, 3), (23, 2, 5)]);
    assert_eq!(fills[2].axis, FillAxis::Slew);
    assert_eq!(fills[2].neighbours, [(34, 5, 14), (34, 7, 14)]);
    // On the first load as well: its slews.
    let first_load: Vec<bool> = all.iter().map(|c| *c != (34, 5, 0)).collect();
    let fills = derive_fills(&all, &first_load).unwrap();
    assert_eq!(fills[0].axis, FillAxis::Slew);
    assert_eq!(fills[0].neighbours, [(34, 4, 0), (34, 6, 0)]);
    // A corner of the grid has no neighbour pair on either axis.
    let corner: Vec<bool> = all.iter().map(|c| *c != (34, 0, 0)).collect();
    assert!(derive_fills(&all, &corner).is_err());
    // A fill's neighbours must be measured; it never falls back to the other axis.
    let adjacent: Vec<bool> = all
        .iter()
        .map(|c| *c != (23, 2, 4) && *c != (23, 2, 5))
        .collect();
    assert!(derive_fills(&all, &adjacent).is_err());
    // Nothing unmeasured, nothing filled.
    assert!(derive_fills(&all, &vec![true; all.len()])
        .unwrap()
        .is_empty());
}

/// A saved row for `condition`, with every current value `value`.
fn row(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    condition: Condition,
    value: f64,
) -> (Case, TableRow) {
    let case = case_at(inputs, condition);
    let (bytes, _) = test_saved_row(inputs, profile, &case);
    // Replace the flat 1 nA values with `value`, keeping the identity header.
    let mut parsed = parse_row_artifact(&bytes, inputs, profile).unwrap();
    if value != 1e-9 {
        let scaled = parsed.scaled_for_test(value / 1e-9);
        parsed = scaled;
    }
    (case, parsed)
}

#[test]
fn a_fill_is_the_model_blend_of_its_two_axis_neighbours() {
    let (inputs, uneven, _) = fixture();
    let target = case_at(&inputs, (23, 2, 4));
    let (lower_case, lower) = row(&inputs, &uneven, (23, 2, 3), 1e-9);
    let (upper_case, upper) = row(&inputs, &uneven, (23, 2, 5), 1e-9);
    // Format 5, the uneven grid's; a format these inputs do not support is
    // refused.
    assert!(fill_row(
        &inputs,
        &uneven,
        &target,
        (&lower_case, &lower),
        (&upper_case, &upper),
        7,
    )
    .is_err());
    let made = fill_row(
        &inputs,
        &uneven,
        &target,
        (&lower_case, &lower),
        (&upper_case, &upper),
        5,
    )
    .unwrap();
    let (filled, axis, weight) = (made.row, made.axis, made.upper_weight);
    assert_eq!(axis, FillAxis::Load);
    let expected =
        (target.load_f() - lower_case.load_f()) / (upper_case.load_f() - lower_case.load_f());
    assert_eq!(weight, expected);
    assert!(weight > 0.0 && weight < 1.0);
    assert_eq!(filled.case_id(), target.id());
    // Equal neighbours give the same row back, at the target coordinate.
    let grid = uneven
        .event_grid(target.id().event())
        .unwrap()
        .time_grid_s();
    assert_eq!(filled.supply_current().points().len(), grid.len());
    for (point, time) in filled.supply_current().points().iter().zip(grid) {
        assert_eq!(point.t_s(), *time);
        assert!((point.value() - 1e-9).abs() <= 1e-21, "{}", point.value());
    }
    assert_eq!(filled.endpoints(), lower.endpoints());
    assert!(made.representation_maximum_difference_a <= 1e-21);
    // The fill identity is deterministic and names neither neighbour's raw.
    let again = fill_row(
        &inputs,
        &uneven,
        &target,
        (&lower_case, &lower),
        (&upper_case, &upper),
        5,
    )
    .unwrap()
    .row;
    assert_eq!(again.raw_sha256(), filled.raw_sha256());
    assert_ne!(filled.raw_sha256(), lower.raw_sha256());
    // Different neighbours give a different row, between them.
    let (_, doubled) = row(&inputs, &uneven, (23, 2, 5), 2e-9);
    let between = fill_row(
        &inputs,
        &uneven,
        &target,
        (&lower_case, &lower),
        (&upper_case, &doubled),
        5,
    )
    .unwrap()
    .row;
    let total = |row: &TableRow| row.endpoints().initial_a();
    assert!(total(&between) > total(&lower) && total(&between) < total(&doubled));

    // Along slews at the last load.
    let target = case_at(&inputs, (34, 6, 14));
    let (lower_case, lower) = row(&inputs, &uneven, (34, 5, 14), 1e-9);
    let (upper_case, upper) = row(&inputs, &uneven, (34, 7, 14), 1e-9);
    let made = fill_row(
        &inputs,
        &uneven,
        &target,
        (&lower_case, &lower),
        (&upper_case, &upper),
        5,
    )
    .unwrap();
    let (axis, weight) = (made.axis, made.upper_weight);
    assert_eq!(axis, FillAxis::Slew);
    assert_eq!(
        weight,
        (target.slew_s() - lower_case.slew_s()) / (upper_case.slew_s() - lower_case.slew_s())
    );

    // Only the two adjacent nodes on one axis, in order, of the same event.
    let target = case_at(&inputs, (23, 2, 4));
    for (lower, upper) in [
        ((23, 2, 5), (23, 2, 3)),
        ((23, 2, 2), (23, 2, 5)),
        ((23, 1, 3), (23, 3, 5)),
        ((22, 2, 3), (22, 2, 5)),
        ((23, 1, 4), (23, 2, 5)),
    ] {
        let (lower_case, lower) = row(&inputs, &uneven, lower, 1e-9);
        let (upper_case, upper) = row(&inputs, &uneven, upper, 1e-9);
        assert!(fill_row(
            &inputs,
            &uneven,
            &target,
            (&lower_case, &lower),
            (&upper_case, &upper),
            5,
        )
        .is_err());
    }
}

/// Assembles and publishes from the real retained summaries when
/// `POWERSCOPE_ASSEMBLY_SOURCES` lists them (colon-separated, policy order)
/// and `POWERSCOPE_ASSEMBLY_OUTPUT` names a new scratch directory. Reads the
/// sources only; launches nothing.
#[test]
#[ignore = "reads the retained calibration and rerun summaries named by POWERSCOPE_ASSEMBLY_SOURCES"]
fn the_retained_sources_assemble_into_a_model_with_three_fills() {
    let (inputs, uneven, policy) = fixture();
    let sources =
        std::env::var("POWERSCOPE_ASSEMBLY_SOURCES").expect("POWERSCOPE_ASSEMBLY_SOURCES");
    let output = std::env::var("POWERSCOPE_ASSEMBLY_OUTPUT").expect("POWERSCOPE_ASSEMBLY_OUTPUT");
    let paths: Vec<std::path::PathBuf> = sources.split(':').map(Into::into).collect();
    let refs: Vec<&Path> = paths.iter().map(|path| path.as_path()).collect();
    let assembly = assemble(&policy, &inputs, &uneven, &refs).unwrap();
    let counts = (0..5)
        .map(|source| {
            assembly
                .selection
                .iter()
                .filter(|chosen| **chosen == Some(source))
                .count()
        })
        .collect::<Vec<_>>();
    assert_eq!(counts, [11_390, 18, 2, 2, 3]);
    assert_eq!(assembly.fills.len(), 3);
    let published = publish_at(
        Path::new(&output),
        "assembly-dry-run",
        &policy,
        &inputs,
        &uneven,
        &assembly,
    )
    .unwrap();
    // The chunks reassemble the exact model bytes.
    let directory = Path::new(&output).join("assembly-dry-run");
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        let path = chunk["path"].as_str().unwrap();
        let chunk = std::fs::read(directory.join(path)).unwrap();
        assert_eq!(summary["artifact_sha256"][path], sha(&chunk));
        bytes.extend(chunk);
    }
    assert_eq!(sha(&bytes), published.model_sha256());
    println!(
        "model {} bytes {} fills {:?}",
        published.model_sha256(),
        published.model_byte_len(),
        summary["fills"]
    );
}

/// Leave-one-out comparison of the two fill methods on measured nodes next to
/// the three fills, from the full calibration's rows in
/// `POWERSCOPE_ASSEMBLY_ROWS` (its `rows/` directory). Diagnostic only.
#[test]
#[ignore = "reads the retained calibration rows named by POWERSCOPE_ASSEMBLY_ROWS"]
fn fill_methods_leave_one_out_on_measured_neighbours() {
    let (inputs, uneven, _) = fixture();
    let rows = std::path::PathBuf::from(std::env::var("POWERSCOPE_ASSEMBLY_ROWS").unwrap());
    let all = conditions(&inputs);
    let read = |condition: Condition| {
        let position = all.iter().position(|c| *c == condition).unwrap();
        let bytes = std::fs::read(rows.join(format!("condition-{position:05}.bin"))).unwrap();
        (
            case_at(&inputs, condition),
            parse_row_artifact(&bytes, &inputs, &uneven).unwrap(),
        )
    };
    let triples: [(Condition, bool); 14] = [
        ((23, 2, 2), true),
        ((23, 2, 6), true),
        ((23, 1, 4), true),
        ((23, 3, 4), true),
        ((23, 2, 3), true),
        ((34, 4, 9), true),
        ((34, 6, 9), true),
        ((34, 5, 11), true),
        ((34, 5, 7), true),
        ((34, 4, 14), false),
        ((34, 8, 14), false),
        ((34, 6, 13), false),
        ((34, 6, 12), false),
        ((34, 4, 13), false),
    ];
    for ((event, slew, load), axis_is_load) in triples {
        let (lower, upper) = if axis_is_load {
            ((event, slew, load - 1), (event, slew, load + 1))
        } else {
            ((event, slew - 1, load), (event, slew + 1, load))
        };
        if [lower, upper].iter().any(|c| FILLED.contains(c)) {
            println!("{:?} skipped: a neighbour is a fill", (event, slew, load));
            continue;
        }
        let (node_case, node) = read((event, slew, load));
        let (lower_case, lower_row) = read(lower);
        let (upper_case, upper_row) = read(upper);
        let weight = if axis_is_load {
            (node_case.load_f() - lower_case.load_f()) / (upper_case.load_f() - lower_case.load_f())
        } else {
            (node_case.slew_s() - lower_case.slew_s()) / (upper_case.slew_s() - lower_case.slew_s())
        };
        let peak = node
            .supply_current()
            .points()
            .iter()
            .map(|p| p.value().abs())
            .fold(0.0, f64::max);
        let charge = node
            .supply_current()
            .integral(
                Window::try_new(
                    node.supply_current().points()[0].t_s(),
                    node.supply_current().points().last().unwrap().t_s(),
                )
                .unwrap(),
            )
            .unwrap()
            .abs();
        let [pointwise, quantile] = crate::cell_current::model::leave_one_out_for_test(
            &inputs,
            &uneven,
            weight,
            axis_is_load,
            [lower_case.slew_s(), upper_case.slew_s()],
            &lower_row,
            &node,
            &upper_row,
        );
        println!(
            "{:?} {} w={weight:.3} peak={:.1}uA charge={:.3}fC | pointwise max={:.2}uA ({:.1}%) int={:.4}fC ({:.2}%) | quantile max={:.2}uA ({:.1}%) int={:.4}fC ({:.2}%)",
            (event, slew, load),
            if axis_is_load { "load" } else { "slew" },
            peak * 1e6,
            charge * 1e15,
            pointwise.0 * 1e6,
            100.0 * pointwise.0 / peak,
            pointwise.1 * 1e15,
            100.0 * pointwise.1 / charge,
            quantile.0 * 1e6,
            100.0 * quantile.0 / peak,
            quantile.1 * 1e15,
            100.0 * quantile.1 / charge,
        );
    }
}

/// Calibration-only timing study (`docs/development/uneven-grid-timing-study.md`).
/// Reads the assembled model in `POWERSCOPE_TIMING_STUDY_MODEL` and writes
/// `hide-one.jsonl` and `marks.jsonl` to the new `POWERSCOPE_TIMING_STUDY_OUTPUT`.
/// `POWERSCOPE_TIMING_STUDY_BLEND=by_sign` grades the test-only comparator.
/// No held-out data is read and no model or limit changes.
#[test]
#[ignore = "reads the retained model named by POWERSCOPE_TIMING_STUDY_MODEL"]
fn uneven_timing_study() {
    use crate::cell_current::model::{diagnostics, Model};
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (inputs, uneven, _) = fixture();
    let method = match std::env::var("POWERSCOPE_TIMING_STUDY_BLEND").as_deref() {
        Ok("by_sign") => diagnostics::StudyBlend::BySign,
        Ok("phase_all") => diagnostics::StudyBlend::PhaseAll,
        Err(std::env::VarError::NotPresent) => diagnostics::StudyBlend::Production,
        _ => panic!("POWERSCOPE_TIMING_STUDY_BLEND must be absent, by_sign or phase_all"),
    };
    let archive = std::path::PathBuf::from(std::env::var("POWERSCOPE_TIMING_STUDY_MODEL").unwrap());
    let output = std::path::PathBuf::from(std::env::var("POWERSCOPE_TIMING_STUDY_OUTPUT").unwrap());
    std::fs::create_dir(&output).unwrap();
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(std::fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let hash = sha(&bytes);
    assert_eq!(hash, summary["library"]["sha256"].as_str().unwrap());
    let sha256 = crate::cell_current::types::Sha256::try_new(hash, "model").unwrap();
    let model = Model::parse(&bytes, &sha256, &inputs, &uneven).unwrap();
    drop(bytes);
    let cells: std::collections::HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    let count = diagnostics::event_table_count(&model);
    let next = AtomicUsize::new(0);
    let mut results: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count {
                            return done;
                        }
                        let id = diagnostics::event_table_id(&model, index);
                        let result = diagnostics::uneven_timing_study_event(
                            &model,
                            index,
                            &cells[&id],
                            &FILLED,
                            method,
                        )
                        .unwrap();
                        eprintln!("event {id}: {} checks", result.0.len());
                        done.push((index, result));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    results.sort_by_key(|(index, _)| *index);
    let mut checks = std::fs::File::create_new(output.join("hide-one.jsonl")).unwrap();
    let mut marks = std::fs::File::create_new(output.join("marks.jsonl")).unwrap();
    for (_, (event_checks, event_marks)) in &results {
        for row in event_checks {
            writeln!(checks, "{row}").unwrap();
        }
        for row in event_marks {
            writeln!(marks, "{row}").unwrap();
        }
    }
}

/// Grade a finished interior probe against the model at its own points
/// (`docs/development/uneven-grid-interior-probe.md`). Set
/// `POWERSCOPE_INTERIOR_PROBE_MODEL`, `_ATTEMPT` (the rung's attempt folder)
/// and `_OUTPUT` (a new folder). `_BLEND=phase_all` grades a diagnosis
/// comparator instead of production. Reads saved rows only; no simulator runs.
#[test]
#[ignore = "reads the retained model and probe rows named by POWERSCOPE_INTERIOR_PROBE_*"]
fn uneven_interior_probe_grade() {
    use crate::cell_current::model::{diagnostics, parse_row_artifact, Model};
    use crate::cell_current::{events, uneven_rerun, CaseKind};
    use std::io::Write;
    let (inputs, uneven, _) = fixture();
    let method = match std::env::var("POWERSCOPE_INTERIOR_PROBE_BLEND").as_deref() {
        Ok("phase_all") => diagnostics::StudyBlend::PhaseAll,
        Err(std::env::VarError::NotPresent) => diagnostics::StudyBlend::Production,
        _ => panic!("POWERSCOPE_INTERIOR_PROBE_BLEND must be absent or phase_all"),
    };
    let variable = |name: &str| std::path::PathBuf::from(std::env::var(name).unwrap());
    let archive = variable("POWERSCOPE_INTERIOR_PROBE_MODEL");
    let attempt = variable("POWERSCOPE_INTERIOR_PROBE_ATTEMPT");
    let output = variable("POWERSCOPE_INTERIOR_PROBE_OUTPUT");
    std::fs::create_dir(&output).unwrap();
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(std::fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let hash = sha(&bytes);
    assert_eq!(hash, summary["library"]["sha256"].as_str().unwrap());
    let sha256 = crate::cell_current::types::Sha256::try_new(hash, "model").unwrap();
    let model = Model::parse(&bytes, &sha256, &inputs, &uneven).unwrap();
    drop(bytes);

    let policy =
        uneven_rerun::parse(uneven_rerun::INTERIOR_PROBE_POLICY_BYTES, &inputs, &uneven).unwrap();
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let run: serde_json::Value =
        serde_json::from_slice(&std::fs::read(attempt.join("summary.json")).unwrap()).unwrap();
    assert_eq!(run["profile_sha256"], policy.identity().as_str());
    let states = uneven_rerun::read_case_states_of_kind(&attempt, &run, "pilot").unwrap();
    let cases = events::interior_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    assert_eq!(states.len(), cases.len());
    let cells: std::collections::HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    // Each row is checked against its summary binding, then against its case.
    let mut points: std::collections::BTreeMap<u16, Vec<_>> = Default::default();
    let mut invalid = std::fs::File::create_new(output.join("invalid.jsonl")).unwrap();
    for (index, (case, (condition, validated))) in cases.iter().zip(&states).enumerate() {
        let id = case.id();
        assert_eq!(
            *condition,
            (id.event().get(), id.slew_index(), id.load_index())
        );
        if !validated {
            let event = id.event().get();
            let record = serde_json::json!({
                "event": event, "cell": cells[&event],
                "slew_index": id.slew_index(), "load_index": id.load_index(),
                "slew_s": case.slew_s(), "load_f": case.load_f(),
            });
            writeln!(invalid, "{record}").unwrap();
            continue;
        }
        let path = format!("rows/condition-{index:05}.bin");
        let row_bytes = std::fs::read(attempt.join(&path)).unwrap();
        assert_eq!(run["artifact_sha256"][&path], sha(&row_bytes).as_str());
        let row = parse_row_artifact(&row_bytes, &inputs, &profile).unwrap();
        points
            .entry(id.event().get())
            .or_default()
            .push((case.clone(), row));
    }
    let count = diagnostics::event_table_count(&model);
    let tables: Vec<usize> = (0..count)
        .filter(|index| points.contains_key(&diagnostics::event_table_id(&model, *index)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let place = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&index) = tables.get(place) else {
                            return done;
                        };
                        let id = diagnostics::event_table_id(&model, index);
                        let checks = diagnostics::interior_probe_event(
                            &model,
                            index,
                            &cells[&id],
                            &FILLED,
                            &points[&id],
                            method,
                        )
                        .unwrap();
                        eprintln!("event {id}: {} points", checks.len());
                        done.push((index, checks));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    results.sort_by_key(|(index, _)| *index);
    let mut graded = std::fs::File::create_new(output.join("interior-probe.jsonl")).unwrap();
    for (_, checks) in &results {
        for check in checks {
            writeln!(graded, "{check}").unwrap();
        }
    }
}

/// The validated rows of a finished off-grid rung, by condition, each checked
/// against its summary binding and its case, and its invalid conditions.
#[allow(clippy::type_complexity)]
fn validated_off_grid_rows(
    policy: &[u8],
    attempt: &std::path::Path,
) -> (
    std::collections::BTreeMap<
        Condition,
        (
            crate::cell_current::Case,
            crate::cell_current::model::TableRow,
        ),
    >,
    Vec<Condition>,
) {
    use crate::cell_current::model::parse_row_artifact;
    use crate::cell_current::{events, uneven_rerun, CaseKind};
    let (inputs, uneven, _) = fixture();
    let policy = uneven_rerun::parse(policy, &inputs, &uneven).unwrap();
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let run: serde_json::Value =
        serde_json::from_slice(&std::fs::read(attempt.join("summary.json")).unwrap()).unwrap();
    assert_eq!(run["profile_sha256"], policy.identity().as_str());
    let states = uneven_rerun::read_case_states_of_kind(attempt, &run, "pilot").unwrap();
    assert_eq!(
        states.iter().map(|state| state.0).collect::<Vec<_>>(),
        policy.conditions()
    );
    // Rows are named by their place among all off-grid cases.
    let cases = events::cases(&inputs, CaseKind::Pilot).unwrap();
    let mut rows = std::collections::BTreeMap::new();
    let mut invalid = Vec::new();
    for (place, (condition, validated)) in states.into_iter().enumerate() {
        if !validated {
            invalid.push(condition);
            continue;
        }
        let index = cases
            .iter()
            .position(|case| {
                let id = case.id();
                (id.event().get(), id.slew_index(), id.load_index()) == condition
            })
            .unwrap();
        let path = format!("rows/condition-{index:05}.bin");
        let bytes = std::fs::read(attempt.join(&path)).unwrap();
        assert_eq!(run["artifact_sha256"][&path], sha(&bytes).as_str());
        let row = parse_row_artifact(&bytes, &inputs, &profile).unwrap();
        // The row must be its own condition's, from that condition's finest raw.
        assert_eq!(row.case_id(), cases[index].id());
        let record: serde_json::Value = serde_json::from_slice(
            &std::fs::read(attempt.join(format!("cases/case-{place:04}.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(
            record["reference"]["event_identities"][2]["raw_sha256"],
            row.raw_sha256().as_str()
        );
        rows.insert(condition, (cases[index].clone(), row));
    }
    (rows, invalid)
}

/// Grade a finished closer-slew pilot
/// (`docs/development/uneven-grid-closer-slew-pilot.md`): each target's saved
/// probe row against its four closer anchors, then each node check against the
/// model's row. Set `POWERSCOPE_CLOSER_SLEW_MODEL`, `_PROBE_ATTEMPT`, `_ATTEMPT`
/// (the pilot rung's attempt folder) and `_OUTPUT` (a new folder). Reads saved
/// rows only; no simulator runs.
#[test]
#[ignore = "reads the retained model and rows named by POWERSCOPE_CLOSER_SLEW_*"]
fn uneven_closer_slew_grade() {
    use crate::cell_current::{events, model::diagnostics, uneven_rerun};
    grade_closer_pilot(
        "POWERSCOPE_CLOSER_SLEW",
        uneven_rerun::CLOSER_SLEW_POLICY_BYTES,
        diagnostics::closer_anchor_keys,
        events::CLOSER_SLEW_NODE_CHECK,
        "closer-slew.jsonl",
    );
}

/// Grade a finished closer-load pilot
/// (`docs/development/uneven-grid-closer-load-pilot.md`) the same way, from its
/// closer-load anchors. Set `POWERSCOPE_CLOSER_LOAD_MODEL`, `_PROBE_ATTEMPT`,
/// `_ATTEMPT` and `_OUTPUT`. Reads saved rows only; no simulator runs.
#[test]
#[ignore = "reads the retained model and rows named by POWERSCOPE_CLOSER_LOAD_*"]
fn uneven_closer_load_grade() {
    use crate::cell_current::{events, model::diagnostics, uneven_rerun};
    grade_closer_pilot(
        "POWERSCOPE_CLOSER_LOAD",
        uneven_rerun::CLOSER_LOAD_POLICY_BYTES,
        diagnostics::closer_load_anchor_keys,
        events::CLOSER_LOAD_NODE_CHECK,
        "closer-load.jsonl",
    );
}

/// One closer pilot's grading: targets into `graded`, then node checks, then
/// the invalid conditions, from the folders named by `prefix`'s variables.
fn grade_closer_pilot(
    prefix: &str,
    policy_bytes: &[u8],
    anchor_keys: fn(u16, u8, u8) -> [(u16, u8, u8); 4],
    node_check: u8,
    graded_name: &str,
) {
    use crate::cell_current::model::{diagnostics, Model};
    use crate::cell_current::{events, uneven_rerun};
    use std::io::Write;
    let (inputs, uneven, _) = fixture();
    let variable =
        |name: &str| std::path::PathBuf::from(std::env::var(format!("{prefix}_{name}")).unwrap());
    let archive = variable("MODEL");
    let probe_attempt = variable("PROBE_ATTEMPT");
    let attempt = variable("ATTEMPT");
    let output = variable("OUTPUT");
    std::fs::create_dir(&output).unwrap();
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(std::fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let hash = sha(&bytes);
    assert_eq!(hash, summary["library"]["sha256"].as_str().unwrap());
    let sha256 = crate::cell_current::types::Sha256::try_new(hash, "model").unwrap();
    let model = Model::parse(&bytes, &sha256, &inputs, &uneven).unwrap();
    drop(bytes);
    let tables: std::collections::HashMap<u16, usize> = (0..diagnostics::event_table_count(&model))
        .map(|index| (diagnostics::event_table_id(&model, index), index))
        .collect();
    let cells: std::collections::HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();

    let (targets, _) =
        validated_off_grid_rows(uneven_rerun::INTERIOR_PROBE_POLICY_BYTES, &probe_attempt);
    let (rows, invalid) = validated_off_grid_rows(policy_bytes, &attempt);
    let policy: serde_json::Value = serde_json::from_slice(policy_bytes).unwrap();
    let number = |value: &serde_json::Value| value.as_u64().unwrap();

    let mut graded = std::fs::File::create_new(output.join(graded_name)).unwrap();
    for target in policy["targets"].as_array().unwrap() {
        let event = number(&target[0]) as u16;
        let (slew, load) = (number(&target[1]) as u8, number(&target[2]) as u8);
        let group = target[3].as_str().unwrap();
        let (case, row) = &targets[&(event, slew, load)];
        let keys = anchor_keys(event, slew, load);
        let missing: Vec<_> = keys
            .iter()
            .filter(|key| !rows.contains_key(*key))
            .copied()
            .collect();
        let mut result = if missing.is_empty() {
            diagnostics::closer_slew_point(
                &model,
                tables[&event],
                &cells[&event],
                (case, row),
                diagnostics::closer_anchors(&rows, keys).unwrap(),
            )
            .unwrap()
        } else {
            serde_json::json!({
                "event": event, "cell": cells[&event], "slew_index": slew, "load_index": load,
                "slew_s": case.slew_s(), "load_f": case.load_f(),
                "outcome": "not_graded", "invalid_anchors": missing,
            })
        };
        result["group"] = group.into();
        writeln!(graded, "{result}").unwrap();
    }

    let mut checks = std::fs::File::create_new(output.join("node-checks.jsonl")).unwrap();
    for check in policy["node_checks"].as_array().unwrap() {
        let event = number(&check[0]) as u16;
        let load = number(&check[2]) as u8;
        let matched = rows.get(&(event, node_check, load)).map(|(_, row)| {
            diagnostics::node_row_matches(
                &model,
                tables[&event],
                events::CLOSER_SLEW_CHECKED_NODE,
                usize::from(load),
                row,
            )
            .unwrap()
        });
        let record = serde_json::json!({
            "event": event, "cell": cells[&event], "load_index": load, "row_matches": matched,
        });
        writeln!(checks, "{record}").unwrap();
    }
    std::fs::write(
        output.join("invalid-conditions.json"),
        serde_json::to_vec(&invalid).unwrap(),
    )
    .unwrap();
}

/// The closer-slew grader on real data: with the model's own nodes as anchors,
/// each target's result must be the graded probe's, compared as JSON. Set
/// `POWERSCOPE_CLOSER_SLEW_MODEL`, `_PROBE_ATTEMPT` and `_GRADED` (the probe's
/// `interior-probe.jsonl`). Reads saved rows only; no simulator runs.
#[test]
#[ignore = "reads the retained model and rows named by POWERSCOPE_CLOSER_SLEW_*"]
fn closer_slew_grader_reproduces_the_probe_on_production_nodes() {
    use crate::cell_current::model::{diagnostics, Model};
    use crate::cell_current::{uneven_rerun, CaseId, CaseKind};
    let (inputs, uneven, _) = fixture();
    let variable = |name: &str| std::path::PathBuf::from(std::env::var(name).unwrap());
    let archive = variable("POWERSCOPE_CLOSER_SLEW_MODEL");
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(std::fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let sha256 = crate::cell_current::types::Sha256::try_new(sha(&bytes), "model").unwrap();
    let model = Model::parse(&bytes, &sha256, &inputs, &uneven).unwrap();
    drop(bytes);
    let tables: std::collections::HashMap<u16, usize> = (0..diagnostics::event_table_count(&model))
        .map(|index| (diagnostics::event_table_id(&model, index), index))
        .collect();
    let (targets, _) = validated_off_grid_rows(
        uneven_rerun::INTERIOR_PROBE_POLICY_BYTES,
        &variable("POWERSCOPE_CLOSER_SLEW_PROBE_ATTEMPT"),
    );
    // Saved lines compare as text: parsing a float back can move its last digit.
    let graded: std::collections::HashMap<Condition, (String, String)> =
        std::fs::read_to_string(variable("POWERSCOPE_CLOSER_SLEW_GRADED"))
            .unwrap()
            .lines()
            .map(|line| {
                let value: serde_json::Value = serde_json::from_str(line).unwrap();
                let part = |name: &str| value[name].as_u64().unwrap();
                let condition = (
                    part("event") as u16,
                    part("slew_index") as u8,
                    part("load_index") as u8,
                );
                let cell = value["cell"].as_str().unwrap().to_owned();
                (condition, (cell, line.to_owned()))
            })
            .collect();
    let policy: serde_json::Value =
        serde_json::from_slice(uneven_rerun::CLOSER_SLEW_POLICY_BYTES).unwrap();
    let list = policy["targets"].as_array().unwrap();
    for target in list {
        let part = |index: usize| target[index].as_u64().unwrap();
        let (event, slew, load) = (part(0) as u16, part(1) as usize, part(2) as usize);
        let condition = (event, slew as u8, load as u8);
        let (case, row) = &targets[&condition];
        let table = tables[&event];
        let node = |slew: usize, load: usize| {
            let id = CaseId::try_new(case.id().event(), CaseKind::Pilot, 0, 0).unwrap();
            diagnostics::stored_row(&model, table, slew, load, id).unwrap()
        };
        let (cell, expected) = &graded[&condition];
        let closer = diagnostics::closer_slew_point(
            &model,
            table,
            cell,
            (case, row),
            diagnostics::CloserAnchors {
                slews_s: [
                    diagnostics::slew_node(&model, table, slew),
                    diagnostics::slew_node(&model, table, slew + 1),
                ],
                loads_f: [
                    diagnostics::load_node(&model, table, load),
                    diagnostics::load_node(&model, table, load + 1),
                ],
                rows: [
                    [node(slew, load), node(slew, load + 1)],
                    [node(slew + 1, load), node(slew + 1, load + 1)],
                ],
            },
        )
        .unwrap();
        assert_eq!(&closer.to_string(), expected, "{condition:?}");
    }
    eprintln!("{} targets reproduce the probe", list.len());
}

/// The grader's prediction must be the production one. On the real model, every
/// point of a consumed held-out set is predicted by `Model::predict` and by the
/// grader, which must agree to the bit. Only predictions are read, never a
/// reference. Set `POWERSCOPE_INTERIOR_PROBE_MODEL`.
#[test]
#[ignore = "reads the retained model named by POWERSCOPE_INTERIOR_PROBE_MODEL"]
fn interior_probe_grader_matches_production_predictions() {
    use crate::cell_current::model::{diagnostics, Model};
    use crate::cell_current::types::HeldOutSet;
    use crate::cell_current::{events, Case, CaseId, CaseKind};
    let (inputs, uneven, _) = fixture();
    let inputs = inputs
        .with_held_out_set(HeldOutSet::UnevenLowerCellCentres)
        .unwrap();
    let archive =
        std::path::PathBuf::from(std::env::var("POWERSCOPE_INTERIOR_PROBE_MODEL").unwrap());
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(std::fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let sha256 = crate::cell_current::types::Sha256::try_new(sha(&bytes), "model").unwrap();
    let model = Model::parse(&bytes, &sha256, &inputs, &uneven).unwrap();
    drop(bytes);
    let tables: std::collections::HashMap<u16, usize> = (0..diagnostics::event_table_count(&model))
        .map(|index| (diagnostics::event_table_id(&model, index), index))
        .collect();
    let mut compared = (0, 0);
    for case in events::cases(&inputs, CaseKind::HeldOut).unwrap() {
        let id = case.id();
        let table = tables[&id.event().get()];
        let prediction = model.predict(&case).unwrap();
        let (activity, times) =
            diagnostics::study_marks(prediction.supply_current_a(), prediction.endpoints())
                .unwrap();
        // Name the cell the point lies in, with a node's row as the target.
        let (slew, load) = diagnostics::enclosing_cell(&model, table, &case).unwrap();
        let probe_id =
            CaseId::try_new(id.event(), CaseKind::Pilot, slew as u8, load as u8).unwrap();
        let row = diagnostics::stored_row(&model, table, slew, load, probe_id.clone()).unwrap();
        let point = (
            Case::try_new(probe_id, case.slew_s(), case.load_f()).unwrap(),
            row,
        );
        let graded = diagnostics::interior_probe_event(
            &model,
            table,
            "check",
            &[],
            &[point],
            diagnostics::StudyBlend::Production,
        )
        .unwrap()
        .remove(0);
        assert_eq!(graded["activity_c"]["prediction"], activity, "{id:?}");
        compared.0 += 1;
        if let Some(marks) = graded["marks"].as_array() {
            let times = times.unwrap();
            for (k, mark) in marks.iter().enumerate() {
                assert_eq!(mark["prediction_s"], times[3 * k + 1], "{id:?}");
            }
            compared.1 += 1;
        }
    }
    eprintln!(
        "{} activities and {} mark sets agree",
        compared.0, compared.1
    );
    assert_eq!(compared.0, 336);
    assert!(compared.1 > 300);
}

fn refined_fixture() -> (InputManifest, ReferenceProfile) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
    let read = |name: &str| std::fs::read(root.join(name)).unwrap();
    let inputs = parse_inputs(&read("input-manifest-r2-calibration-uneven-refined.json")).unwrap();
    let base_inputs = parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let base = parse_profile(
        &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let refined = super::super::uneven_grid::parse(
        super::super::uneven_grid::REFINED_POLICY_BYTES,
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    (inputs, refined)
}

// A saved uneven row moves unchanged to its refined node, and nowhere else.
#[test]
fn uneven_rows_carry_only_to_the_same_point_on_the_refined_grid() {
    let (uneven_inputs, uneven, _) = fixture();
    let (inputs, _) = refined_fixture();
    for condition in [(0, 0, 0), (23, 2, 3), (34, 10, 14), (36, 5, 11), (36, 6, 0)] {
        let from = case_at(&uneven_inputs, condition);
        let (bytes, _) = test_saved_row(&uneven_inputs, &uneven, &from);
        let row = parse_row_artifact(&bytes, &uneven_inputs, &uneven).unwrap();
        let (event, slew, load) = condition;
        let (s, l) = events::refined_node_of_uneven(slew, load);
        let to = case_at(&inputs, (event, s, l));
        let carried = row.clone().at_same_point(&from, &to).unwrap();
        assert_eq!(carried.case_id(), to.id());
        assert_eq!(carried.raw_sha256(), row.raw_sha256());
        assert_eq!(carried.supply_current(), row.supply_current());
        // A new node, another event or the wrong source case is refused.
        // The neighbouring load is always a new node.
        let neighbour = if l == 0 { 1 } else { l - 1 };
        for other in [
            case_at(&inputs, (event, s, neighbour)),
            case_at(&inputs, (event + 1, s, l)),
        ] {
            assert!(row.clone().at_same_point(&from, &other).is_err());
        }
        let elsewhere = case_at(&uneven_inputs, (event, slew, (load + 1) % 12));
        assert!(row.clone().at_same_point(&elsewhere, &to).is_err());
    }
}

// The October fills, at their refined nodes, now take the new midpoints as
// neighbours; a new node on the last load takes its slews.
#[test]
fn the_fill_rule_on_the_refined_grid_uses_the_closer_neighbours() {
    let (inputs, refined) = refined_fixture();
    let all = conditions(&inputs);
    let october = FILLED.map(|(event, slew, load)| {
        let (s, l) = events::refined_node_of_uneven(slew, load);
        (event, s, l)
    });
    assert_eq!(october, [(23, 4, 8), (34, 10, 18), (34, 11, 28)]);
    let measured: Vec<bool> = all.iter().map(|c| !october.contains(c)).collect();
    let fills = derive_fills(&all, &measured).unwrap();
    assert_eq!(
        fills
            .iter()
            .map(|f| (f.axis, f.neighbours))
            .collect::<Vec<_>>(),
        [
            (FillAxis::Load, [(23, 4, 7), (23, 4, 9)]),
            (FillAxis::Load, [(34, 10, 17), (34, 10, 19)]),
            (FillAxis::Slew, [(34, 10, 28), (34, 12, 28)]),
        ]
    );
    // The refined assembly refuses the uneven inputs or a rung profile.
    let (uneven_inputs, uneven, policy) = fixture();
    let refined_policy = parse_refined(REFINED_POLICY_BYTES, &inputs, &refined).unwrap();
    let refuse = |inputs: &InputManifest, profile: &ReferenceProfile| {
        assemble_refined(
            &policy,
            (&uneven_inputs, &uneven),
            &[],
            (inputs, profile),
            &[],
            &refined_policy,
        )
        .is_err()
    };
    assert!(refuse(&uneven_inputs, &uneven));
    let nodes = super::super::uneven_rerun::parse(
        super::super::uneven_rerun::REFINED_NODE_POLICY_BYTES,
        &inputs,
        &refined,
    )
    .unwrap();
    let rung = nodes
        .rung_profile(&refined, nodes.rungs()[0], nodes.conditions().to_vec())
        .unwrap();
    assert!(refuse(&inputs, &rung));
    // With the right pair, it still needs every uneven source summary.
    let refusal = assemble_refined(
        &policy,
        (&uneven_inputs, &uneven),
        &[],
        (&inputs, &refined),
        &[],
        &refined_policy,
    )
    .err()
    .unwrap()
    .to_string();
    assert!(refusal.contains("every source summary"), "{refusal}");
}

/// The refined runs' eight conditions no rung validated, and the October fills
/// at their refined nodes, in canonical order.
const REFINED_FILLED: [Condition; 11] = [
    (3, 0, 1),
    (7, 1, 8),
    (7, 5, 2),
    (12, 4, 9),
    (21, 3, 2),
    (23, 4, 8),
    (32, 9, 5),
    (34, 7, 14),
    (34, 10, 18),
    (34, 11, 28),
    (56, 0, 3),
];

#[test]
fn the_refined_policy_names_the_new_node_run_its_ladder_and_the_rule_fills() {
    let (inputs, refined) = refined_fixture();
    let policy = parse_refined(REFINED_POLICY_BYTES, &inputs, &refined).unwrap();
    let sources: Vec<_> = policy
        .sources
        .iter()
        .map(|source| (source.label.as_str(), source.rung))
        .collect();
    assert_eq!(
        sources,
        [
            ("uneven-refined-calibration-20261103-r2-1-n", 'n'),
            ("uneven-refined-rerun-20261107-r2-1-a", 'a'),
            ("uneven-refined-rerun-20261107-r2-1-b", 'b'),
            ("uneven-refined-rerun-20261107-r2-1-c", 'c'),
        ]
    );
    assert_eq!(
        policy.sources[0].policy_bytes,
        super::super::uneven_rerun::REFINED_NODE_POLICY_BYTES
    );
    assert!(policy.sources[1..].iter().all(
        |source| source.policy_bytes == super::super::uneven_rerun::REFINED_LADDER_POLICY_BYTES
    ));
    // The stated fills are exactly what the rule derives when only these
    // conditions lack a measured row.
    let all = conditions(&inputs);
    let measured: Vec<bool> = all.iter().map(|c| !REFINED_FILLED.contains(c)).collect();
    assert_eq!(derive_fills(&all, &measured).unwrap(), policy.fills);
    assert_eq!(
        policy
            .fills
            .iter()
            .map(|fill| fill.condition)
            .collect::<Vec<_>>(),
        REFINED_FILLED
    );
    // Only its exact bytes parse, and only on the refined inputs.
    let (uneven_inputs, uneven, _) = fixture();
    assert!(parse_refined(REFINED_POLICY_BYTES, &uneven_inputs, &uneven).is_err());
    assert!(parse_refined(POLICY_BYTES, &inputs, &refined).is_err());
    assert!(parse(REFINED_POLICY_BYTES, &uneven_inputs, &uneven).is_err());
    let mut changed: serde_json::Value = serde_json::from_slice(REFINED_POLICY_BYTES).unwrap();
    changed["fills"].as_array_mut().unwrap().pop();
    assert!(parse_refined(&serde_json::to_vec(&changed).unwrap(), &inputs, &refined).is_err());
    // The aligned policy: the same sources and fills, assembled as format 7.
    assert_eq!(policy.format_version(), 6);
    let aligned = parse_refined(REFINED_ALIGNED_POLICY_BYTES, &inputs, &refined).unwrap();
    assert_eq!(aligned.format_version(), 7);
    assert_ne!(aligned.identity(), policy.identity());
    assert_eq!(aligned.fills, policy.fills);
    assert_eq!(
        aligned
            .sources
            .iter()
            .map(|s| (&s.label, &s.summary_sha256, s.policy_bytes, s.rung))
            .collect::<Vec<_>>(),
        policy
            .sources
            .iter()
            .map(|s| (&s.label, &s.summary_sha256, s.policy_bytes, s.rung))
            .collect::<Vec<_>>()
    );
    assert!(parse_refined(REFINED_ALIGNED_POLICY_BYTES, &uneven_inputs, &uneven).is_err());
    // Only the exact bytes parse; the fixture states the format it assembles.
    let stated: serde_json::Value = serde_json::from_slice(REFINED_ALIGNED_POLICY_BYTES).unwrap();
    assert_eq!(stated["model_format_version"], 7);
    assert!(
        serde_json::from_slice::<serde_json::Value>(REFINED_POLICY_BYTES).unwrap()
            ["model_format_version"]
            .is_null()
    );
    // A fill on the refined inputs uses either refined format's blend.
    let target = case_at(&inputs, (23, 4, 8));
    let (lower_case, lower) = row(&inputs, &refined, (23, 4, 7), 1e-9);
    let (upper_case, upper) = row(&inputs, &refined, (23, 4, 9), 2e-9);
    let fill = |format: u32| {
        fill_row(
            &inputs,
            &refined,
            &target,
            (&lower_case, &lower),
            (&upper_case, &upper),
            format,
        )
    };
    assert!(fill(6).is_ok() && fill(7).is_ok() && fill(5).is_err());
}

/// Dry run of the refined assembly on the retained records:
/// `POWERSCOPE_ASSEMBLY_SOURCES` lists the uneven policy's five summaries and
/// `POWERSCOPE_REFINED_ASSEMBLY_SOURCES` the refined policy's four
/// (colon-separated, policy order); `POWERSCOPE_ASSEMBLY_OUTPUT` names a new
/// scratch directory. `POWERSCOPE_REFINED_ASSEMBLY_ALIGNED=1` assembles the
/// aligned policy (format 7); then `POWERSCOPE_REFINED_ASSEMBLY_COMPARE` may
/// name the format 6 model's folder, whose rows must equal these apart from
/// the fills. Reads the sources only; launches nothing.
#[test]
#[ignore = "reads the retained summaries named by POWERSCOPE_ASSEMBLY_SOURCES and POWERSCOPE_REFINED_ASSEMBLY_SOURCES"]
fn the_retained_sources_assemble_into_the_refined_model() {
    let (uneven_inputs, uneven, uneven_policy) = fixture();
    let (inputs, refined) = refined_fixture();
    let aligned = std::env::var("POWERSCOPE_REFINED_ASSEMBLY_ALIGNED").as_deref() == Ok("1");
    let policy_bytes = if aligned {
        REFINED_ALIGNED_POLICY_BYTES
    } else {
        REFINED_POLICY_BYTES
    };
    let format = if aligned { 7 } else { 6 };
    let policy = parse_refined(policy_bytes, &inputs, &refined).unwrap();
    let list = |name: &str| -> Vec<std::path::PathBuf> {
        std::env::var(name)
            .expect(name)
            .split(':')
            .map(Into::into)
            .collect()
    };
    let old = list("POWERSCOPE_ASSEMBLY_SOURCES");
    let new = list("POWERSCOPE_REFINED_ASSEMBLY_SOURCES");
    let output = std::env::var("POWERSCOPE_ASSEMBLY_OUTPUT").expect("POWERSCOPE_ASSEMBLY_OUTPUT");
    let old: Vec<&Path> = old.iter().map(|path| path.as_path()).collect();
    let sources: Vec<(RefinedSource, &Path)> = policy
        .sources
        .iter()
        .cloned()
        .zip(new.iter().map(|path| path.as_path()))
        .collect();
    let assembly = assemble_refined(
        &uneven_policy,
        (&uneven_inputs, &uneven),
        &old,
        (&inputs, &refined),
        &sources,
        &policy,
    )
    .unwrap();
    let counts = (0..9)
        .map(|source| {
            assembly
                .selection
                .iter()
                .filter(|chosen| **chosen == Some(source))
                .count()
        })
        .collect::<Vec<_>>();
    // October's 11,415 measured rows carried, then the new nodes' 20,404,
    // the ladder's 38 and 4, and 11 fills.
    assert_eq!(counts, [11_390, 18, 2, 2, 3, 20_404, 38, 4, 0]);
    assert_eq!(assembly.carried, 11_415);
    assert_eq!(assembly.fills.len(), 11);
    assert_eq!(assembly.model.format_version(), format);
    let published = publish_refined_at(
        Path::new(&output),
        "refined-assembly-dry-run",
        (&uneven_policy, &policy),
        (&uneven_inputs, &inputs),
        &refined,
        &assembly,
    )
    .unwrap();
    // The chunks reassemble the exact model bytes, and the model reads back.
    let directory = Path::new(&output).join("refined-assembly-dry-run");
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        let path = chunk["path"].as_str().unwrap();
        let chunk = std::fs::read(directory.join(path)).unwrap();
        assert_eq!(summary["artifact_sha256"][path], sha(&chunk));
        bytes.extend(chunk);
    }
    assert_eq!(sha(&bytes), published.model_sha256());
    assert_eq!(
        summary["library"]["encoding"],
        format!("ordered_concatenation_of_model_v{format}_bytes")
    );
    // Each source states the comparison revision its rows passed.
    let revisions: Vec<_> = summary["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["comparison_revision"].as_u64().unwrap())
        .collect();
    assert_eq!(revisions, [14, 14, 14, 14, 15, 15, 15, 15, 15]);
    let model = Model::parse(&bytes, published_sha(&published), &inputs, &refined).unwrap();
    assert_eq!(model.format_version(), format);
    if let Ok(folder) = std::env::var("POWERSCOPE_REFINED_ASSEMBLY_COMPARE") {
        let (other, _) = read_refined_model(Path::new(&folder), &inputs, &refined);
        let differing =
            crate::cell_current::model::diagnostics::differing_rows(&model, &other).unwrap();
        let fills: Vec<(u16, usize, usize)> = REFINED_FILLED
            .iter()
            .map(|&(event, slew, load)| (event, usize::from(slew), usize::from(load)))
            .collect();
        assert!(
            differing.iter().all(|node| fills.contains(node)),
            "{differing:?}"
        );
        println!("rows differing from the compared model: {differing:?}");
    }
    println!(
        "model {} bytes {} summary {} fills {}",
        published.model_sha256(),
        published.model_byte_len(),
        published.summary_sha256(),
        serde_json::to_string(&summary["fills"]).unwrap()
    );
}

fn published_sha(published: &AssemblyPublication) -> &Sha256 {
    &published.model_sha256
}

/// The refined model published in `archive`, read through its summary's
/// chunk list and hash: the model and its hash.
fn read_refined_model(
    archive: &std::path::Path,
    inputs: &InputManifest,
    refined: &ReferenceProfile,
) -> (crate::cell_current::model::Model, String) {
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(std::fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let hash = sha(&bytes);
    assert_eq!(hash, summary["library"]["sha256"].as_str().unwrap());
    let model = crate::cell_current::model::Model::parse(
        &bytes,
        &Sha256::try_new(hash.clone(), "model").unwrap(),
        inputs,
        refined,
    )
    .unwrap();
    (model, hash)
}

/// The blend a refined grader uses: production unless
/// `POWERSCOPE_REFINED_BLEND` names a test-only candidate
/// (`docs/development/uneven-grid-refined-miss-fix.md`).
fn refined_study_blend() -> crate::cell_current::model::diagnostics::StudyBlend {
    use crate::cell_current::model::diagnostics::StudyBlend;
    match std::env::var("POWERSCOPE_REFINED_BLEND").as_deref() {
        Err(std::env::VarError::NotPresent) => StudyBlend::Production,
        Ok("split") => StudyBlend::Split,
        Ok("aligned") => StudyBlend::Aligned,
        Ok("aligned_runs") => StudyBlend::AlignedRuns,
        Ok(other) => panic!("unknown POWERSCOPE_REFINED_BLEND {other}"),
        Err(error) => panic!("POWERSCOPE_REFINED_BLEND: {error}"),
    }
}

/// Every point checked against the refined model with
/// `diagnostics::refined_check_event`, event by event on six threads, in
/// event order and then the points' own order.
fn grade_refined_points(
    model: &crate::cell_current::model::Model,
    points: &[(Case, crate::cell_current::model::TableRow)],
    method: crate::cell_current::model::diagnostics::StudyBlend,
) -> Vec<serde_json::Value> {
    use crate::cell_current::model::diagnostics;
    use std::collections::{BTreeMap, HashMap};
    let tables: HashMap<u16, usize> = (0..diagnostics::event_table_count(model))
        .map(|index| (diagnostics::event_table_id(model, index), index))
        .collect();
    let cells: HashMap<u16, String> = crate::cell_current::events::catalogue()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    let mut by_event: BTreeMap<u16, Vec<_>> = BTreeMap::new();
    for point in points {
        by_event
            .entry(point.0.id().event().get())
            .or_default()
            .push(point.clone());
    }
    let events: Vec<u16> = by_event.keys().copied().collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut results: Vec<(u16, Vec<serde_json::Value>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let place = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&event) = events.get(place) else {
                            return done;
                        };
                        let checks = diagnostics::refined_check_event(
                            model,
                            tables[&event],
                            &cells[&event],
                            &REFINED_FILLED,
                            &by_event[&event],
                            method,
                        )
                        .unwrap();
                        done.push((event, checks));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    results.sort_by_key(|(event, _)| *event);
    results.into_iter().flat_map(|(_, checks)| checks).collect()
}

/// Grade a finished refined probe (`docs/development/uneven-grid-refined-probe.md`):
/// each validated point against the refined model's own blend, and each node
/// check against the model's stored row. Writes `graded/probe.jsonl` (one
/// line per validated condition, in policy order, with its `condition` and
/// `condition_index`), `graded/invalid.jsonl` and `result.json`; the fixed
/// rules are applied to these by the run's analysis script. Set
/// `POWERSCOPE_REFINED_PROBE_MODEL` (the model's folder), `_ATTEMPT` (the
/// probe rung's attempt folder) and `_OUTPUT` (a new folder). Reads saved
/// rows only; no simulator runs.
#[test]
#[ignore = "reads the retained refined model and probe rows named by POWERSCOPE_REFINED_PROBE_*"]
fn refined_probe_grade() {
    use crate::cell_current::model::parse_row_artifact;
    use crate::cell_current::{events, uneven_rerun, CaseKind};
    use std::io::Write;
    let variable = |name: &str| {
        std::path::PathBuf::from(std::env::var(format!("POWERSCOPE_REFINED_PROBE_{name}")).unwrap())
    };
    let output = variable("OUTPUT");
    std::fs::create_dir(&output).unwrap();
    std::fs::create_dir(output.join("graded")).unwrap();
    let (inputs, refined) = refined_fixture();
    let policy =
        uneven_rerun::parse(uneven_rerun::REFINED_PROBE_POLICY_BYTES, &inputs, &refined).unwrap();
    let profile = policy
        .rung_profile(&refined, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let stated: serde_json::Value =
        serde_json::from_slice(uneven_rerun::REFINED_PROBE_POLICY_BYTES).unwrap();
    let (model, hash) = read_refined_model(&variable("MODEL"), &inputs, &refined);
    // The probe was planned against its stated model. A regrade of the same
    // rows against a later model must name that model's hash in
    // `POWERSCOPE_REFINED_PROBE_REGRADE_MODEL` (format 7,
    // `docs/development/uneven-grid-refined-miss-fix.md`).
    let regrade = std::env::var("POWERSCOPE_REFINED_PROBE_REGRADE_MODEL").ok();
    match &regrade {
        None => assert_eq!(stated["model_sha256"], hash.as_str()),
        Some(named) => {
            assert_eq!(named, &hash);
            assert_ne!(stated["model_sha256"], hash.as_str());
        }
    }

    // Each validated row, read through its summary binding; its case record
    // names the raw the row came from.
    let attempt = variable("ATTEMPT");
    let run: serde_json::Value =
        serde_json::from_slice(&std::fs::read(attempt.join("summary.json")).unwrap()).unwrap();
    assert_eq!(run["profile_sha256"], policy.identity().as_str());
    let states = uneven_rerun::read_case_states_of_kind(&attempt, &run, "pilot").unwrap();
    let cases = events::refined_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    assert_eq!(
        states.iter().map(|state| state.0).collect::<Vec<_>>(),
        policy.conditions()
    );
    assert_eq!(cases.len(), states.len());
    let mut points = Vec::new();
    let mut places = Vec::new();
    let mut invalid = Vec::new();
    for (index, (case, (condition, validated))) in cases.iter().zip(&states).enumerate() {
        if !validated {
            invalid.push(serde_json::json!({
                "condition": [condition.0, condition.1, condition.2],
                "condition_index": index,
                "outcome": "invalid_in_run",
            }));
            continue;
        }
        let path = format!("rows/condition-{index:05}.bin");
        let bytes = std::fs::read(attempt.join(&path)).unwrap();
        assert_eq!(run["artifact_sha256"][&path], sha(&bytes).as_str());
        let row = parse_row_artifact(&bytes, &inputs, &profile).unwrap();
        assert_eq!(row.case_id(), case.id());
        let record: serde_json::Value = serde_json::from_slice(
            &std::fs::read(attempt.join(format!("cases/case-{index:04}.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(
            record["reference"]["event_identities"][2]["raw_sha256"],
            row.raw_sha256().as_str()
        );
        points.push((case.clone(), row));
        places.push((*condition, index));
    }

    let mut checks = grade_refined_points(&model, &points, refined_study_blend());
    assert_eq!(checks.len(), places.len());
    let mut node_checks = (0, 0);
    for (check, ((event, slew, load), index)) in checks.iter_mut().zip(&places) {
        assert_eq!(check["event"], *event);
        // Node checks sit on a node in both axes; every other point is a
        // cell centre, on neither.
        let node = *slew == events::REFINED_PROBE_NODE_CHECK;
        assert_eq!(check["outcome"] == "node", node);
        assert_eq!(check["on_slew_node"] == true, node);
        assert_eq!(check["on_load_node"] == true, node);
        if node {
            node_checks.0 += 1;
            node_checks.1 += usize::from(check["row_matches"] == true);
        } else {
            assert_eq!(check["slew_index"], *slew);
            assert_eq!(check["load_index"], *load);
        }
        check["condition"] = serde_json::json!([event, slew, load]);
        check["condition_index"] = serde_json::json!(index);
    }
    let write = |name: &str, lines: &[serde_json::Value]| {
        let mut file = std::fs::File::create_new(output.join("graded").join(name)).unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
    };
    write("probe.jsonl", &checks);
    write("invalid.jsonl", &invalid);
    let count = |outcome: &str| checks.iter().filter(|c| c["outcome"] == outcome).count();
    let result = serde_json::json!({
        "model_sha256": hash,
        "planned_model_sha256": stated["model_sha256"],
        "regrade": regrade.is_some(),
        "policy_sha256": policy.identity().as_str(),
        "attempt_summary_sha256": sha(&std::fs::read(attempt.join("summary.json")).unwrap()),
        "conditions": states.len(),
        "validated": points.len(),
        "invalid_in_run": invalid.len(),
        "node_checks": {"validated": node_checks.0, "rows_match": node_checks.1},
        "outcomes": {
            "pass": count("pass"),
            "fail": count("fail"),
            "blend_error": count("blend_error"),
            "invalid": count("invalid"),
            "comparison_error": count("comparison_error"),
            "node": count("node"),
        },
        "fill_adjacent": checks.iter().filter(|c| c["fill_adjacent"] == true).count(),
    });
    std::fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .unwrap();
    println!("{result}");
}

/// The refined model check (`docs/development/uneven-grid-refined-plan.md`,
/// after the run, step 3), on calibration rows only. Node check: each of the
/// interior probe's validated points, now a refined node, must have its probe
/// row as the stored row. Off-node check: the closer-load and closer-slew
/// pilots' validated anchors (their node checks left out), graded as the
/// probe was against the refined model's own blend. Set
/// `POWERSCOPE_REFINED_CHECK_MODEL`, `_PROBE_ATTEMPT`, `_CLOSER_SLEW_ATTEMPT`,
/// `_CLOSER_LOAD_ATTEMPT` and `_OUTPUT` (a new folder). Reads saved rows only;
/// no simulator runs.
#[test]
#[ignore = "reads the retained refined model and rows named by POWERSCOPE_REFINED_CHECK_*"]
fn refined_model_check() {
    use crate::cell_current::model::parse_row_artifact;
    use crate::cell_current::{uneven_rerun, CaseKind};
    use std::io::Write;
    let variable = |name: &str| {
        std::path::PathBuf::from(std::env::var(format!("POWERSCOPE_REFINED_CHECK_{name}")).unwrap())
    };
    let output = variable("OUTPUT");
    std::fs::create_dir(&output).unwrap();
    let (inputs, refined) = refined_fixture();
    let (uneven_inputs, uneven, _) = fixture();
    let (model, hash) = read_refined_model(&variable("MODEL"), &inputs, &refined);

    // The interior probe's validated rows, each read through its summary binding.
    let attempt = variable("PROBE_ATTEMPT");
    let policy = uneven_rerun::parse(
        uneven_rerun::INTERIOR_PROBE_POLICY_BYTES,
        &uneven_inputs,
        &uneven,
    )
    .unwrap();
    let profile = policy
        .rung_profile(&uneven, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let run: serde_json::Value =
        serde_json::from_slice(&std::fs::read(attempt.join("summary.json")).unwrap()).unwrap();
    assert_eq!(run["profile_sha256"], policy.identity().as_str());
    let states = uneven_rerun::read_case_states_of_kind(&attempt, &run, "pilot").unwrap();
    let cases = events::interior_probe_cases(&uneven_inputs, CaseKind::Pilot).unwrap();
    assert_eq!(states.len(), cases.len());
    let mut probe = Vec::new();
    for (index, (case, (_, validated))) in cases.iter().zip(&states).enumerate() {
        if !validated {
            continue;
        }
        let path = format!("rows/condition-{index:05}.bin");
        let row_bytes = std::fs::read(attempt.join(&path)).unwrap();
        assert_eq!(run["artifact_sha256"][&path], sha(&row_bytes).as_str());
        let row = parse_row_artifact(&row_bytes, &uneven_inputs, &profile).unwrap();
        assert_eq!(row.case_id(), case.id());
        probe.push((case.clone(), row));
    }

    // Each closer pilot's validated anchors, without its node checks.
    let anchors = |bytes: &[u8], attempt: std::path::PathBuf| {
        let (rows, invalid) = validated_off_grid_rows(bytes, &attempt);
        let policy: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        let checks: Vec<Condition> = policy["node_checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|check| condition(check).unwrap())
            .collect();
        let kept: Vec<_> = rows
            .into_iter()
            .filter(|(key, _)| !checks.contains(key))
            .map(|(_, point)| point)
            .collect();
        (kept, invalid.len())
    };
    let (closer_load, closer_load_invalid) = anchors(
        uneven_rerun::CLOSER_LOAD_POLICY_BYTES,
        variable("CLOSER_LOAD_ATTEMPT"),
    );
    let (closer_slew, closer_slew_invalid) = anchors(
        uneven_rerun::CLOSER_SLEW_POLICY_BYTES,
        variable("CLOSER_SLEW_ATTEMPT"),
    );

    let grade = |points: &[(Case, crate::cell_current::model::TableRow)]| {
        grade_refined_points(&model, points, refined_study_blend())
    };
    let write = |name: &str, checks: &[serde_json::Value]| {
        let mut file = std::fs::File::create_new(output.join(name)).unwrap();
        for check in checks {
            writeln!(file, "{check}").unwrap();
        }
    };
    let count = |checks: &[serde_json::Value], test: &dyn Fn(&serde_json::Value) -> bool| {
        checks.iter().filter(|check| test(check)).count()
    };
    // As the probe's analysis counts: a point's own outcome, with a blend
    // error counted as a failure (`comparison.outcome` says "mismatch").
    let node = |check: &serde_json::Value| check["outcome"] == "node";
    let failed = |check: &serde_json::Value| {
        matches!(check["outcome"].as_str(), Some("fail" | "blend_error"))
    };
    let graded = |check: &serde_json::Value| {
        matches!(
            check["outcome"].as_str(),
            Some("pass" | "fail" | "blend_error")
        )
    };

    let probe_checks = grade(&probe);
    write("node-check.jsonl", &probe_checks);
    let load_checks = grade(&closer_load);
    write("closer-load-anchors.jsonl", &load_checks);
    let slew_checks = grade(&closer_slew);
    write("closer-slew-anchors.jsonl", &slew_checks);

    let matched = count(&probe_checks, &|check| check["row_matches"] == true);
    let node_exact = matched == probe.len() && count(&probe_checks, &node) == probe.len();
    let off_node = |checks: &[serde_json::Value]| {
        serde_json::json!({
            "points": checks.len(),
            "graded": count(checks, &graded),
            "failed": count(checks, &failed),
            "on_node_in_both_axes": count(checks, &node),
            "on_slew_node": count(checks, &|check| check["on_slew_node"] == true),
            "on_load_node": count(checks, &|check| check["on_load_node"] == true),
            "fill_adjacent": count(checks, &|check| check["fill_adjacent"] == true),
        })
    };
    // The probe left fill-adjacent points out of its count, and a point on a
    // node in both axes would not be graded; neither may occur among anchors.
    for checks in [&load_checks, &slew_checks] {
        assert_eq!(count(checks, &graded), checks.len());
        assert_eq!(count(checks, &|check| check["fill_adjacent"] == true), 0);
    }
    let total_graded = count(&load_checks, &graded) + count(&slew_checks, &graded);
    let total_failed = count(&load_checks, &failed) + count(&slew_checks, &failed);
    let rate = total_failed as f64 / total_graded as f64;
    let result = serde_json::json!({
        "model_sha256": hash,
        "node_check": {
            "points": probe.len(),
            "on_node_in_both_axes": count(&probe_checks, &node),
            "rows_match": matched,
            "exact": node_exact,
        },
        "closer_load": off_node(&load_checks),
        "closer_load_invalid_conditions": closer_load_invalid,
        "closer_slew": off_node(&slew_checks),
        "closer_slew_invalid_conditions": closer_slew_invalid,
        "graded_anchors": total_graded,
        "failed_anchors": total_failed,
        "failure_rate": rate,
        "rule": "node check exact and at most 3% of graded anchors fail",
        "rule_met": node_exact && rate <= 0.03,
    });
    std::fs::write(
        output.join("result.json"),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .unwrap();
    println!("{result}");
}

/// Write, for each saved off-node row of the listed events, its four corner
/// rows, weights, saved row and the refined model's production prediction, one
/// JSON file per point, for offline study of the model's misses. Sources: the
/// refined probe and both closer pilots (node checks left out). Set
/// `POWERSCOPE_REFINED_DUMP_MODEL`, `_PROBE_ATTEMPT`, `_CLOSER_SLEW_ATTEMPT`,
/// `_CLOSER_LOAD_ATTEMPT`, `_EVENTS` (comma-separated ids) and `_OUTPUT` (a new
/// folder). Reads saved rows only; no simulator runs.
#[test]
#[ignore = "reads the retained refined model and rows named by POWERSCOPE_REFINED_DUMP_*"]
fn refined_point_dump() {
    use crate::cell_current::model::{diagnostics, parse_row_artifact};
    use crate::cell_current::{events, uneven_rerun, CaseKind};
    let variable = |name: &str| std::env::var(format!("POWERSCOPE_REFINED_DUMP_{name}")).unwrap();
    let path = |name: &str| std::path::PathBuf::from(variable(name));
    let output = path("OUTPUT");
    std::fs::create_dir(&output).unwrap();
    let wanted: Vec<u16> = variable("EVENTS")
        .split(',')
        .map(|id| id.trim().parse().unwrap())
        .collect();
    let (inputs, refined) = refined_fixture();
    let (model, hash) = read_refined_model(&path("MODEL"), &inputs, &refined);

    let mut points: Vec<(
        String,
        Condition,
        Case,
        crate::cell_current::model::TableRow,
    )> = Vec::new();
    let policy =
        uneven_rerun::parse(uneven_rerun::REFINED_PROBE_POLICY_BYTES, &inputs, &refined).unwrap();
    let profile = policy
        .rung_profile(&refined, policy.rungs()[0], policy.conditions().to_vec())
        .unwrap();
    let attempt = path("PROBE_ATTEMPT");
    let run: serde_json::Value =
        serde_json::from_slice(&std::fs::read(attempt.join("summary.json")).unwrap()).unwrap();
    assert_eq!(run["profile_sha256"], policy.identity().as_str());
    let states = uneven_rerun::read_case_states_of_kind(&attempt, &run, "pilot").unwrap();
    let cases = events::refined_probe_cases(&inputs, CaseKind::Pilot).unwrap();
    for (index, (case, (condition, validated))) in cases.iter().zip(&states).enumerate() {
        if !validated
            || !wanted.contains(&condition.0)
            || condition.1 == events::REFINED_PROBE_NODE_CHECK
        {
            continue;
        }
        let file = format!("rows/condition-{index:05}.bin");
        let bytes = std::fs::read(attempt.join(&file)).unwrap();
        assert_eq!(run["artifact_sha256"][&file], sha(&bytes).as_str());
        let row = parse_row_artifact(&bytes, &inputs, &profile).unwrap();
        assert_eq!(row.case_id(), case.id());
        points.push(("probe".into(), *condition, case.clone(), row));
    }
    for (source, bytes, attempt) in [
        (
            "closer-slew",
            uneven_rerun::CLOSER_SLEW_POLICY_BYTES,
            "CLOSER_SLEW_ATTEMPT",
        ),
        (
            "closer-load",
            uneven_rerun::CLOSER_LOAD_POLICY_BYTES,
            "CLOSER_LOAD_ATTEMPT",
        ),
    ] {
        let stated: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        let checks: Vec<Condition> = stated["node_checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|check| condition(check).unwrap())
            .collect();
        let (rows, _) = validated_off_grid_rows(bytes, &path(attempt));
        for (key, (case, row)) in rows {
            if wanted.contains(&key.0) && !checks.contains(&key) {
                points.push((source.into(), key, case, row));
            }
        }
    }

    let tables: std::collections::HashMap<u16, usize> = (0..diagnostics::event_table_count(&model))
        .map(|index| (diagnostics::event_table_id(&model, index), index))
        .collect();
    let mut index = Vec::new();
    for (source, (event, slew, load), case, row) in &points {
        let mut dump =
            diagnostics::refined_point_curves(&model, tables[event], (case, row)).unwrap();
        dump["source"] = serde_json::json!(source);
        dump["condition"] = serde_json::json!([event, slew, load]);
        dump["model_sha256"] = serde_json::json!(hash);
        let name = format!("{source}-e{event}-s{slew}-l{load}.json");
        std::fs::write(output.join(&name), serde_json::to_vec(&dump).unwrap()).unwrap();
        index.push(name);
    }
    std::fs::write(
        output.join("index.json"),
        serde_json::to_vec_pretty(&index).unwrap(),
    )
    .unwrap();
    println!("{} points", index.len());
}

/// Hide-one checks on the refined model's own rows, as the timing study did on
/// the uneven model: each node predicted from its neighbours one step either
/// side (`docs/development/uneven-grid-refined-miss-fix.md`). Reads the model in
/// `POWERSCOPE_REFINED_STUDY_MODEL` and writes `hide-one.jsonl` to the new
/// `POWERSCOPE_REFINED_STUDY_OUTPUT`; `POWERSCOPE_REFINED_BLEND` picks the
/// blend. No held-out data is read and no model or limit changes.
#[test]
#[ignore = "reads the retained refined model named by POWERSCOPE_REFINED_STUDY_MODEL"]
fn refined_hide_one_study() {
    use crate::cell_current::model::diagnostics;
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let method = refined_study_blend();
    let variable = |name: &str| {
        std::path::PathBuf::from(std::env::var(format!("POWERSCOPE_REFINED_STUDY_{name}")).unwrap())
    };
    let output = variable("OUTPUT");
    std::fs::create_dir(&output).unwrap();
    let (inputs, refined) = refined_fixture();
    let (model, hash) = read_refined_model(&variable("MODEL"), &inputs, &refined);
    let cells: std::collections::HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    let count = diagnostics::event_table_count(&model);
    let next = AtomicUsize::new(0);
    let mut results: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..6)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count {
                            return done;
                        }
                        let id = diagnostics::event_table_id(&model, index);
                        let (checks, _) = diagnostics::uneven_timing_study_event(
                            &model,
                            index,
                            &cells[&id],
                            &REFINED_FILLED,
                            method,
                        )
                        .unwrap();
                        eprintln!("event {id}: {} checks", checks.len());
                        done.push((index, checks));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    results.sort_by_key(|(index, _)| *index);
    let mut file = std::fs::File::create_new(output.join("hide-one.jsonl")).unwrap();
    for (_, checks) in &results {
        for check in checks {
            writeln!(file, "{check}").unwrap();
        }
    }
    std::fs::write(
        output.join("run.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "model_sha256": hash,
            "model_format_version": model.format_version(),
            "blend": format!("{method:?}"),
        }))
        .unwrap(),
    )
    .unwrap();
}
