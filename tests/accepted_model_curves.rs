// Checks the accepted-model curve access used by whole-chip estimates against the
// held-out predictions saved before the November 10 acceptance run: accumulated
// charge agrees within 1e-12 relative.
//
// Ignored by default: it reads the 2.5 GB model library named by
// DROOP_ACCEPTED_MODEL (the model's assembly folder with summary.json).
use droop::cell_current::accepted::AcceptedModel;
use serde_json::Value;
use std::path::Path;

const PREDICTIONS: &str =
    "docs/benchmarks/results/2026-11-10-cell-current-refined-held-out-acceptance/attempt/predictions";

/// Charge (C) of a PWL curve from its first point up to time `t`.
fn charge_until(curve: &[(f64, f64)], t: f64) -> f64 {
    let mut total = 0.0;
    for pair in curve.windows(2) {
        let ((t0, i0), (t1, i1)) = (pair[0], pair[1]);
        if t1 <= t {
            total += (t1 - t0) * (i0 + i1) / 2.0;
        } else if t0 < t {
            let i_t = i0 + (t - t0) / (t1 - t0) * (i1 - i0);
            total += (t - t0) * (i0 + i_t) / 2.0;
        }
    }
    total
}

#[test]
#[ignore = "reads the accepted model library named by DROOP_ACCEPTED_MODEL"]
fn curves_reproduce_every_saved_held_out_prediction() {
    let folder = std::env::var("DROOP_ACCEPTED_MODEL").expect("set DROOP_ACCEPTED_MODEL");
    let model = AcceptedModel::load(Path::new(&folder)).expect("load the accepted model");
    let index: Value =
        serde_json::from_slice(&std::fs::read(Path::new(PREDICTIONS).join("index.json")).unwrap())
            .unwrap();
    let entries = index["predictions"].as_array().unwrap();
    assert_eq!(entries.len(), 336);
    let mut worst: f64 = 0.0;
    for entry in entries {
        let path = Path::new(PREDICTIONS).join(entry["path"].as_str().unwrap());
        let saved: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let event = saved["case_id"]["event"].as_u64().unwrap() as u16;
        let curve = model
            .curve(
                event,
                saved["slew_s"].as_f64().unwrap(),
                saved["load_f"].as_f64().unwrap(),
            )
            .expect("held-out points lie inside the calibrated axes");
        let points: Vec<(f64, f64)> = saved["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pair| (pair[0].as_f64().unwrap(), pair[1].as_f64().unwrap()))
            .collect();
        // Same rows and blend as `predict`. Values can differ in the last binary
        // digit and the saved files merge some points that share one time (which
        // can drop a zero-width spike), so compare the curves as functions: the
        // charge accumulated up to every 10 ps over the curves' whole span
        // (-8 ns to 16 ns), to 1e-12 of the curve's total charge.
        let total = charge_until(&points, f64::INFINITY).abs();
        for step in 0..=2400 {
            let t = -8e-9 + step as f64 * 1e-11;
            let (got, want) = (charge_until(&curve, t), charge_until(&points, t));
            worst = worst.max((got - want).abs() / total);
            assert!(
                (got - want).abs() <= 1e-12 * total,
                "{} at {t:e} s",
                entry["path"]
            );
        }
    }
    println!("largest relative charge difference {worst:e}");
    assert!(
        model.curve(0, 2e-9, 1e-14).is_err(),
        "slews past the axes are refused"
    );
}
