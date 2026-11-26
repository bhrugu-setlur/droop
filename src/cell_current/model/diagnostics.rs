//! Calibration-only interpolation diagnostics, graded by the limits approved in
//! principle in `docs/development/acceptance-contract/combined-proposal.md`.
//!
//! Each check predicts one stored calibration row from surrounding stored rows
//! that exclude it, with both the pointwise and the activity-quantile blend.
//! These are diagnostics of calibration data only. They are not held-out
//! results, do not change any limit, and cannot establish an acceptance PASS.
//!
//! Check sets:
//! - `outer_420`: 3 x 3 models; the four edge midpoints and the center of
//!   every event from the outer corners (the original self-test).
//! - `closer_420`: 7 x 7 models; the same five physical points from their
//!   neighbours one sixth of the axis away.
//! - `subgrid_2772`: 7 x 7 models; the 33 points per event that are not on
//!   the even-indexed 4 x 4 subgrid, from that subgrid (one third apart).
//!
//! `run_weighting` repeats these checks with the production blend under index
//! (current) or log-coordinate bilinear weights and grades each prediction with
//! the acceptance comparison. It is a calibration-only experiment.

use serde_json::json;

use super::TableRow;
use super::{
    interpolate_discontinuous_rows, interpolate_rows, quantile, table_row, weights, EventTable,
    Model,
};
use crate::cell_current::metrics::absolute_current_difference;
use crate::cell_current::{Curve, Endpoints, Error, Result, Window};

const SUPPLY_V: f64 = 1.8;
const CHARGE_FLOOR_C: f64 = 0.1e-15;
const NOISE_FLOOR_C: f64 = 0.02e-15;
const BASELINE_FACTOR: f64 = 10.0;
const ENERGY_FRACTION: f64 = 0.1;
const SHAPE_FRACTION: f64 = 0.2;
const PEAK_FRACTION: f64 = 0.2;
const PEAK_FLOOR_A: f64 = 10e-6;
const AVERAGE_S: f64 = 10e-12;
const AVERAGE_STEP_S: f64 = 0.5e-12;
const TIMING_FRACTION: f64 = 0.1;
const TIMING_FLOOR_S: f64 = 20e-12;
const IDLE_FRACTION: f64 = 0.1;
const IDLE_FLOOR_A: f64 = 1e-9;
const TIMING_POINTS: [f64; 3] = [0.1, 0.5, 0.9];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckSet {
    Outer420,
    Closer420,
    Subgrid2772,
}

impl CheckSet {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Outer420 => "outer_420",
            Self::Closer420 => "closer_420",
            Self::Subgrid2772 => "subgrid_2772",
        }
    }

    pub(crate) fn for_axis_len(axis_len: usize) -> Vec<Self> {
        if axis_len == 3 {
            vec![Self::Outer420]
        } else {
            vec![Self::Closer420, Self::Subgrid2772]
        }
    }

    /// Target indices and the index distance to the anchors on each axis;
    /// a zero distance keeps that coordinate exact.
    fn targets(self, axis_len: usize) -> Result<Vec<(usize, usize, usize, usize)>> {
        let span = |index: usize, middle: usize| usize::from(index == middle);
        match (self, axis_len) {
            (Self::Outer420, 3) | (Self::Closer420, 7) => {
                let (m, last) = (axis_len / 2, axis_len - 1);
                Ok([(m, 0), (m, last), (0, m), (last, m), (m, m)]
                    .into_iter()
                    .map(|(i, j)| (i, j, span(i, m), span(j, m)))
                    .collect())
            }
            (Self::Subgrid2772, 7) => Ok((0..7)
                .flat_map(|i| (0..7).map(move |j| (i, j)))
                .filter(|(i, j)| i % 2 == 1 || j % 2 == 1)
                .map(|(i, j)| (i, j, i % 2, j % 2))
                .collect()),
            _ => Err(Error::case("diagnostic set does not match the model grid")),
        }
    }
}

/// How a check's position between its anchors becomes a bilinear fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Weighting {
    /// Halfway in grid index, which is halfway in physical units on the
    /// uniform grids. This is the production rule.
    Index,
    /// Position measured in ln(slew) and ln(load).
    Log,
}

impl Weighting {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Index => "index",
            Self::Log => "log",
        }
    }

    fn fraction(self, axis: &[f64], index: usize, offset: usize) -> f64 {
        match self {
            _ if offset == 0 => 0.0,
            Self::Index => 0.5,
            Self::Log => {
                let (low, high) = (axis[index - offset].ln(), axis[index + offset].ln());
                (axis[index].ln() - low) / (high - low)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Pointwise,
    Quantile,
    InverterPhasePrototype,
    InverterPhaseBudgetedPrototype,
}

impl Method {
    pub(crate) const ALL: [Self; 2] = [Self::Pointwise, Self::Quantile];

    fn name(self) -> &'static str {
        match self {
            Self::Pointwise => "pointwise",
            Self::Quantile => "quantile",
            Self::InverterPhasePrototype => "inverter_phase_prototype",
            Self::InverterPhaseBudgetedPrototype => "inverter_phase_budgeted_prototype",
        }
    }
}

struct Measures {
    energy_j: f64,
    excess_energy_j: f64,
    activity_c: f64,
    times_s: Option<Vec<f64>>,
    endpoints: Endpoints,
    baseline_charge_c: f64,
}

fn measures(curve: &Curve, endpoints: Endpoints, window: Window) -> Result<Measures> {
    let charge = curve.integral(window)?;
    let baseline = endpoints.initial_a() * (0.0 - window.start_s())
        + endpoints.final_a() * (window.end_s() - 0.0);
    let (activity_c, times_s) = quantile::activity_times(curve, endpoints, &TIMING_POINTS)?;
    Ok(Measures {
        energy_j: SUPPLY_V * charge,
        excess_energy_j: SUPPLY_V * (charge - baseline),
        activity_c,
        times_s,
        endpoints,
        baseline_charge_c: (endpoints.final_a() - endpoints.initial_a()).abs()
            * (window.end_s() - window.start_s()),
    })
}

/// Exact running charge of a piecewise-linear current with one-sided jumps.
struct Cumulative<'a> {
    curve: &'a Curve,
    charge: Vec<f64>,
}

impl<'a> Cumulative<'a> {
    fn new(curve: &'a Curve) -> Self {
        let points = curve.points();
        let mut charge = Vec::with_capacity(points.len());
        charge.push(0.0);
        for pair in points.windows(2) {
            let width = pair[1].t_s() - pair[0].t_s();
            charge.push(charge.last().unwrap() + 0.5 * (pair[0].value() + pair[1].value()) * width);
        }
        Self { curve, charge }
    }

    fn at(&self, t: f64) -> f64 {
        let points = self.curve.points();
        let index = points.partition_point(|point| point.t_s() <= t);
        if index == 0 {
            return 0.0;
        }
        let i = index - 1;
        if i + 1 >= points.len() {
            return self.charge[i];
        }
        let (start, end) = (points[i], points[i + 1]);
        let width = end.t_s() - start.t_s();
        let x = t - start.t_s();
        self.charge[i] + start.value() * x + (end.value() - start.value()) * x * x / (2.0 * width)
    }
}

/// Largest difference of 10 ps averaged currents and the reference's largest
/// averaged excursion from its own step baseline.
fn averaged_peak(
    predicted: &Curve,
    reference: &Curve,
    reference_endpoints: Endpoints,
    window: Window,
) -> (f64, f64) {
    let (predicted, reference_cumulative) =
        (Cumulative::new(predicted), Cumulative::new(reference));
    let half = AVERAGE_S / 2.0;
    let steps = ((window.end_s() - window.start_s() - AVERAGE_S) / AVERAGE_STEP_S).floor() as usize;
    let (mut worst, mut peak) = (0.0f64, 0.0f64);
    for step in 0..=steps {
        let t = window.start_s() + half + step as f64 * AVERAGE_STEP_S;
        let average = |cumulative: &Cumulative| {
            (cumulative.at(t + half) - cumulative.at(t - half)) / AVERAGE_S
        };
        let reference_average = average(&reference_cumulative);
        worst = worst.max((average(&predicted) - reference_average).abs());
        let base = if t < 0.0 {
            reference_endpoints.initial_a()
        } else {
            reference_endpoints.final_a()
        };
        peak = peak.max((reference_average - base).abs());
    }
    (worst, peak)
}

fn predict(
    model: &Model,
    table: &EventTable,
    method: Method,
    (i, j, di, dj): (usize, usize, usize, usize),
    weighting: Weighting,
) -> Result<(Curve, Endpoints)> {
    let rows = [
        table_row(table, i - di, j - dj)?,
        table_row(table, i + di, j - dj)?,
        table_row(table, i - di, j + dj)?,
        table_row(table, i + di, j + dj)?,
    ];
    let w = weights(
        weighting.fraction(&table.slew_axis_s, i, di),
        weighting.fraction(&table.load_axis_f, j, dj),
    )?;
    match method {
        Method::Quantile
            if model.record.format_version == super::INVERTER_PHASE_MODEL_FORMAT_VERSION =>
        {
            super::blend_rows(
                model.record.format_version,
                table.event_id,
                &rows,
                &table.time_grid_s,
                w,
                [
                    table.slew_axis_s[i - di],
                    table.slew_axis_s[i + di],
                    table.slew_axis_s[i - di],
                    table.slew_axis_s[i + di],
                ],
            )
        }
        Method::Quantile => {
            quantile::blend(rows.map(|row| (&row.supply_current_a, row.endpoints)), w)
        }
        Method::InverterPhasePrototype => super::phase_quantile::blend(
            rows.map(|row| (&row.supply_current_a, row.endpoints)),
            w,
            [
                table.slew_axis_s[i - di],
                table.slew_axis_s[i + di],
                table.slew_axis_s[i - di],
                table.slew_axis_s[i + di],
            ],
        ),
        Method::InverterPhaseBudgetedPrototype => super::phase_quantile::blend_budgeted(
            rows.map(|row| (&row.supply_current_a, row.endpoints)),
            w,
            [
                table.slew_axis_s[i - di],
                table.slew_axis_s[i + di],
                table.slew_axis_s[i - di],
                table.slew_axis_s[i + di],
            ],
        ),
        Method::Pointwise if model.record.discontinuous => {
            interpolate_discontinuous_rows(&rows, &table.time_grid_s, w)
        }
        Method::Pointwise => interpolate_rows(&rows, &table.time_grid_s, w),
    }
}

/// Grade every check of one set with both methods; one JSON row per check.
pub(crate) fn run(
    model: &Model,
    set: CheckSet,
    cell_name: &dyn Fn(u16) -> String,
) -> Result<Vec<serde_json::Value>> {
    run_methods(model, set, cell_name, &Method::ALL, false)
}

/// Evaluate only the canonical inverter events. Other cells retain their
/// previously checked original results; this does not run or select a model.
pub(crate) fn run_inverter_prototype(
    model: &Model,
    set: CheckSet,
    cell_name: &dyn Fn(u16) -> String,
    budgeted: bool,
) -> Result<Vec<serde_json::Value>> {
    run_methods(
        model,
        set,
        cell_name,
        &[
            Method::Quantile,
            if budgeted {
                Method::InverterPhaseBudgetedPrototype
            } else {
                Method::InverterPhasePrototype
            },
        ],
        true,
    )
}

fn run_methods(
    model: &Model,
    set: CheckSet,
    cell_name: &dyn Fn(u16) -> String,
    methods: &[Method],
    inverter_only: bool,
) -> Result<Vec<serde_json::Value>> {
    let catalogue = crate::cell_current::events::catalogue();
    let mut rows = Vec::new();
    for table in &model.record.events {
        if inverter_only
            && !catalogue.iter().any(|event| {
                event.id() == table.event_id && event.cell() == crate::cell_current::Cell::Inv1
            })
        {
            continue;
        }
        let window = Window::try_new(table.time_grid_s[0], *table.time_grid_s.last().unwrap())?;
        for target in set.targets(table.slew_axis_s.len())? {
            let (i, j, di, dj) = target;
            let stored = table_row(table, i, j)?;
            let reference = measures(&stored.supply_current_a, stored.endpoints, window)?;
            let normalizer = reference.activity_c.max(CHARGE_FLOOR_C);
            let eligible = reference.activity_c
                > NOISE_FLOOR_C.max(BASELINE_FACTOR * reference.baseline_charge_c);
            for method in methods {
                let started = std::time::Instant::now();
                let (curve, endpoints) = predict(model, table, *method, target, Weighting::Index)?;
                let interpolation_ns = started.elapsed().as_nanos();
                let predicted = measures(&curve, endpoints, window)?;
                let (_, integrated) =
                    absolute_current_difference(&curve, &stored.supply_current_a, window)?;
                let (averaged, reference_peak) =
                    averaged_peak(&curve, &stored.supply_current_a, stored.endpoints, window);
                let energy_limit = ENERGY_FRACTION * SUPPLY_V * normalizer;
                let timing_limit = reference
                    .times_s
                    .as_ref()
                    .map(|times| TIMING_FLOOR_S.max(TIMING_FRACTION * (times[2] - times[0])));
                let timing = eligible.then(|| {
                    match (&predicted.times_s, &reference.times_s, timing_limit) {
                        (Some(p), Some(r), Some(limit)) => {
                            p.iter().zip(r).all(|(p, r)| (p - r).abs() <= limit)
                        }
                        _ => false,
                    }
                });
                let idle =
                    |p: f64, r: f64| (p - r).abs() <= IDLE_FLOOR_A.max(IDLE_FRACTION * r.abs());
                let pass = json!({
                    "energy": (predicted.energy_j - reference.energy_j).abs() <= energy_limit,
                    "excess_energy": (predicted.excess_energy_j - reference.excess_energy_j).abs() <= energy_limit,
                    "shape": integrated <= SHAPE_FRACTION * normalizer,
                    "peak": averaged <= PEAK_FLOOR_A.max(PEAK_FRACTION * reference_peak),
                    "timing": timing,
                    "idle": idle(predicted.endpoints.initial_a(), reference.endpoints.initial_a())
                        && idle(predicted.endpoints.final_a(), reference.endpoints.final_a()),
                });
                let unresolved = !eligible && reference.activity_c > NOISE_FLOOR_C;
                let all = !unresolved
                    && pass
                        .as_object()
                        .unwrap()
                        .values()
                        .all(|value| value.as_bool() != Some(false));
                let mut row = json!({
                    "set": set.name(),
                    "event": table.event_id.get(),
                    "cell": cell_name(table.event_id.get()),
                    "target": [i, j],
                    "anchor_offset": [di, dj],
                    "method": method.name(),
                    "all": all,
                    "outcome": if unresolved { "invalid" } else if all { "pass" } else { "fail" },
                    "pass": pass,
                    "timing_state": if eligible { "eligible" } else if reference.activity_c > NOISE_FLOOR_C { "active_baseline_dominated" } else { "quiescent" },
                    "reference": {
                        "energy_j": reference.energy_j,
                        "excess_energy_j": reference.excess_energy_j,
                        "activity_c": reference.activity_c,
                        "times_s": reference.times_s,
                        "averaged_peak_excess_a": reference_peak,
                        "initial_a": reference.endpoints.initial_a(),
                        "final_a": reference.endpoints.final_a(),
                    },
                    "prediction": {
                        "energy_j": predicted.energy_j,
                        "excess_energy_j": predicted.excess_energy_j,
                        "activity_c": predicted.activity_c,
                        "times_s": predicted.times_s,
                        "initial_a": predicted.endpoints.initial_a(),
                        "final_a": predicted.endpoints.final_a(),
                    },
                    "errors": {
                        "integrated_absolute_current_c": integrated,
                        "averaged_10ps_current_a": averaged,
                    },
                });
                if inverter_only {
                    let points = curve
                        .points()
                        .iter()
                        .map(|p| [p.t_s(), p.value()])
                        .collect::<Vec<_>>();
                    let point_bytes = serde_json::to_vec(&points)
                        .map_err(|_| Error::case("prototype point serialization failed"))?;
                    row["prototype_resources"] = json!({
                        "curve_points": points.len(),
                        "json_point_array_bytes": point_bytes.len(),
                        "interpolation_ns": interpolation_ns,
                        "scope": "calibration-only points; not a complete acceptance artifact or held-out resource claim",
                    });
                }
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

/// Whether a check's anchors span an outermost grid cell on either axis.
fn region((i, j, di, dj): (usize, usize, usize, usize), axis_len: usize) -> &'static str {
    let outer = |index: usize, offset: usize| {
        offset > 0 && (index - offset == 0 || index + offset == axis_len - 1)
    };
    if outer(i, di) || outer(j, dj) {
        "outer"
    } else {
        "inner"
    }
}

/// Production blend under one weighting, graded by the acceptance comparison
/// against the stored calibration row. Calibration data only.
pub(crate) fn run_weighting(
    model: &Model,
    set: CheckSet,
    cell_name: &dyn Fn(u16) -> String,
    weighting: Weighting,
) -> Result<Vec<serde_json::Value>> {
    use crate::cell_current::metrics::proposed_acceptance::{compare_curves, ComparisonOutcome};
    let mut rows = Vec::new();
    for table in &model.record.events {
        let window = Window::try_new(table.time_grid_s[0], *table.time_grid_s.last().unwrap())?;
        let axis_len = table.slew_axis_s.len();
        for target in set.targets(axis_len)? {
            let (i, j, di, dj) = target;
            let stored = table_row(table, i, j)?;
            let (curve, endpoints) = predict(model, table, Method::Quantile, target, weighting)?;
            let comparison = compare_curves(
                &curve,
                endpoints,
                &stored.supply_current_a,
                stored.endpoints,
                window,
            )?;
            let value = serde_json::to_value(&comparison)
                .map_err(|_| Error::case("comparison serialization failed"))?;
            let mut failed = Vec::new();
            for (name, check) in value.as_object().unwrap() {
                if check["passed"] == false {
                    failed.push(name.clone());
                }
            }
            if let Some(timing) = value["timing"].as_object() {
                for (name, check) in timing {
                    if check["passed"] == false {
                        failed.push(format!("timing_{name}"));
                    }
                }
            }
            rows.push(json!({
                "set": set.name(),
                "weighting": weighting.name(),
                "event": table.event_id.get(),
                "cell": cell_name(table.event_id.get()),
                "target": [i, j],
                "anchor_offset": [di, dj],
                "region": region(target, axis_len),
                "outcome": match comparison.outcome {
                    ComparisonOutcome::Pass => "pass",
                    ComparisonOutcome::Mismatch => "fail",
                    ComparisonOutcome::InvalidReference => "invalid",
                },
                "failed_checks": failed,
                "comparison": value,
                // Final currents along the load axis at the target slew, to
                // show whether the heaviest loads settle within the window.
                "final_a_by_load": (0..table.load_axis_f.len())
                    .map(|k| table_row(table, i, k).map(|row| row.endpoints.final_a()))
                    .collect::<Result<Vec<_>>>()?,
                "predicted_final_a": endpoints.final_a(),
            }));
        }
    }
    Ok(rows)
}

/// Heavy-load settling tails: excess current over the lightest-load final
/// current at the last three nanoseconds, its apparent decay time, and the
/// extra time that decay would need to fall below 0.1 nA. Calibration only.
pub(crate) fn settling_tails(
    model: &Model,
    cell_name: &dyn Fn(u16) -> String,
) -> Result<Vec<serde_json::Value>> {
    let mut rows = Vec::new();
    for table in &model.record.events {
        let end = *table.time_grid_s.last().unwrap();
        let last = table.load_axis_f.len() - 1;
        for i in [0, table.slew_axis_s.len() / 2, table.slew_axis_s.len() - 1] {
            let leakage = table_row(table, i, 0)?.endpoints.final_a();
            for k in [last - 2, last - 1, last] {
                let row = table_row(table, i, k)?;
                let excess = [2e-9, 1e-9, 0.0]
                    .map(|back| {
                        row.supply_current_a
                            .value_at(end - back)
                            .map(|v| v - leakage)
                    })
                    .into_iter()
                    .collect::<Result<Vec<_>>>()?;
                let tau = (excess[1].abs() > excess[2].abs() && excess[2].abs() > 0.0)
                    .then(|| 1e-9 / (excess[1].abs() / excess[2].abs()).ln());
                let extra = tau.map(|tau| (tau * (excess[2].abs() / 1e-10).ln()).max(0.0));
                rows.push(json!({
                    "event": table.event_id.get(),
                    "cell": cell_name(table.event_id.get()),
                    "slew_s": table.slew_axis_s[i],
                    "load_f": table.load_axis_f[k],
                    "window_end_s": end,
                    "leakage_a": leakage,
                    "final_a": row.endpoints.final_a(),
                    "excess_at_end_minus_2ns_1ns_0_a": excess,
                    "decay_time_s": tau,
                    "extra_time_to_0_1na_s": extra,
                }));
            }
        }
    }
    Ok(rows)
}

/// Outcome counts per set, weighting and region, with failed-check counts
/// and per-cell totals.
pub(crate) fn summarize_weighting(rows: &[serde_json::Value]) -> serde_json::Value {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for row in rows {
        let key = |extra: &str| {
            format!(
                "{} {} {}{extra}",
                row["set"].as_str().unwrap(),
                row["weighting"].as_str().unwrap(),
                row["region"].as_str().unwrap()
            )
        };
        for key in [key(""), key(&format!(" {}", row["cell"].as_str().unwrap()))] {
            let entry = groups.entry(key).or_default();
            *entry.entry("total".into()).or_default() += 1;
            *entry
                .entry(row["outcome"].as_str().unwrap().to_owned())
                .or_default() += 1;
            for check in row["failed_checks"].as_array().unwrap() {
                *entry
                    .entry(format!("failed {}", check.as_str().unwrap()))
                    .or_default() += 1;
            }
        }
    }
    json!(groups)
}

/// Pass counts per set, method and check, and per cell for all checks.
pub(crate) fn summarize(rows: &[serde_json::Value]) -> serde_json::Value {
    use std::collections::BTreeMap;
    let mut totals: BTreeMap<(String, String), BTreeMap<String, (usize, usize)>> = BTreeMap::new();
    let mut cells: BTreeMap<(String, String, String), (usize, usize)> = BTreeMap::new();
    for row in rows {
        let key = (
            row["set"].as_str().unwrap().to_owned(),
            row["method"].as_str().unwrap().to_owned(),
        );
        let entry = totals.entry(key.clone()).or_default();
        for (check, value) in row["pass"].as_object().unwrap() {
            if let Some(passed) = value.as_bool() {
                let count = entry.entry(check.clone()).or_default();
                count.0 += usize::from(passed);
                count.1 += 1;
            }
        }
        let all = entry.entry("all".into()).or_default();
        all.0 += usize::from(row["all"].as_bool().unwrap());
        all.1 += 1;
        let cell = cells
            .entry((key.0, key.1, row["cell"].as_str().unwrap().to_owned()))
            .or_default();
        cell.0 += usize::from(row["all"].as_bool().unwrap());
        cell.1 += 1;
    }
    let format = |(passed, total): (usize, usize)| format!("{passed}/{total}");
    json!({
        "checks": totals.into_iter().map(|((set, method), checks)| json!({
            "set": set, "method": method,
            "passed": checks.into_iter().map(|(k, v)| (k, format(v))).collect::<BTreeMap<_, _>>(),
        })).collect::<Vec<_>>(),
        "all_by_cell": cells.into_iter().map(|((set, method, cell), v)| json!({
            "set": set, "method": method, "cell": cell, "passed": format(v),
        })).collect::<Vec<_>>(),
    })
}

/// Production blend format for a calibration input/profile pair. The pilot
/// analysis blends with its base calibration profile's rule.
pub(crate) fn production_format_version(
    inputs: &crate::cell_current::InputManifest,
    profile: &crate::cell_current::ReferenceProfile,
) -> Result<u32> {
    super::new_model_format_version(inputs, profile)
}

/// One validated pilot condition resampled like a calibration model row,
/// with its matched finest final-control current at the row's knot times.
/// Read-only pilot design analysis; it never enters a model.
pub(crate) struct PilotSample {
    slew_index: u8,
    load_index: u8,
    slew_s: f64,
    load_f: f64,
    row: super::TableRow,
    control: Curve,
}

impl PilotSample {
    pub(crate) fn new(
        reference: &crate::cell_current::metrics::ValidatedReference,
        final_control: &crate::cell_current::Trace,
        profile: &crate::cell_current::ReferenceProfile,
        slew_s: f64,
        load_f: f64,
    ) -> Result<Self> {
        let id = reference.case_id();
        let supply_current_a =
            crate::cell_current::metrics::resample_finest_pilot_current(reference, profile)?;
        let mut times: Vec<f64> = supply_current_a.points().iter().map(|p| p.t_s()).collect();
        times.dedup();
        let control = Curve::new(
            times
                .into_iter()
                .map(|t| {
                    crate::cell_current::Point::try_new(
                        t,
                        final_control.supply_current_a().value_at(t)?,
                    )
                })
                .collect::<Result<Vec<_>>>()?,
        )?;
        Ok(Self {
            slew_index: id.slew_index(),
            load_index: id.load_index(),
            slew_s,
            load_f,
            row: super::TableRow {
                case_id: id.clone(),
                raw_sha256: reference.finest_trace().provenance().raw_sha256().clone(),
                supply_current_a,
                endpoints: reference.finest_trace().endpoints(),
            },
            control,
        })
    }
}

/// Pilot ladders: geometric steps of 2^(1/2), slew at the lightest load and
/// load at the fastest slew.
const PILOT_SLEW_LADDER: usize = 11;
const PILOT_LOAD_LADDER: usize = 13;
/// Settling band around the event's light-load final current.
const PILOT_SETTLING_BAND_A: f64 = 0.1e-9;
/// End of the calibration window the pilot extends.
const CALIBRATION_WINDOW_END_S: f64 = 8e-9;

/// Hide-one checks along each pilot ladder. Every interior point is predicted
/// from the points `span` steps either side (span 1 spans a factor 2, span 2
/// a factor 4) with the production blend under linear physical-coordinate
/// weights, and graded by the acceptance comparison over the whole window.
/// A check whose target or either anchor is unvalidated is reported skipped.
pub(crate) fn pilot_hide_one(
    format_version: u32,
    event_id: crate::cell_current::EventId,
    cell: &str,
    time_grid_s: &[f64],
    samples: &[PilotSample],
) -> Result<Vec<serde_json::Value>> {
    use crate::cell_current::metrics::proposed_acceptance::{compare_curves, ComparisonOutcome};
    let window = Window::try_new(time_grid_s[0], *time_grid_s.last().unwrap())?;
    let find = |slew: u8, load: u8| {
        samples
            .iter()
            .find(|s| s.slew_index == slew && s.load_index == load)
    };
    let mut rows = Vec::new();
    for (axis, len) in [("slew", PILOT_SLEW_LADDER), ("load", PILOT_LOAD_LADDER)] {
        let at = |k: usize| match axis {
            "slew" => find(k as u8, 0),
            _ => find(0, k as u8),
        };
        for span in [1usize, 2] {
            for k in span..len - span {
                let mut row = json!({
                    "event": event_id.get(), "cell": cell, "axis": axis,
                    "span_steps": span, "span_ratio": 2f64.powf(span as f64),
                    "target_index": k, "anchor_indices": [k - span, k + span],
                });
                let (Some(lo), Some(target), Some(hi)) = (at(k - span), at(k), at(k + span)) else {
                    row["outcome"] = json!("skipped");
                    rows.push(row);
                    continue;
                };
                let coordinate = |s: &PilotSample| match axis {
                    "slew" => s.slew_s,
                    _ => s.load_f,
                };
                let w = (coordinate(target) - coordinate(lo)) / (coordinate(hi) - coordinate(lo));
                let (anchors, weights, slews) = match axis {
                    "slew" => (
                        [&lo.row, &hi.row, &lo.row, &hi.row],
                        super::weights(w, 0.0)?,
                        [lo.slew_s, hi.slew_s, lo.slew_s, hi.slew_s],
                    ),
                    _ => (
                        [&lo.row, &lo.row, &hi.row, &hi.row],
                        super::weights(0.0, w)?,
                        [lo.slew_s; 4],
                    ),
                };
                row["target"] = json!({"slew_s": target.slew_s, "load_f": target.load_f});
                row["upper_weight"] = json!(w);
                // A blend or comparison error is itself a finding; record it.
                // If the on-grid-line form (two zero weights) fails, retry the
                // same two anchors with each weight split between its two
                // identical copies, which is the same mixture without zeros.
                let mut blended = super::blend_rows(
                    format_version,
                    event_id,
                    &anchors,
                    time_grid_s,
                    weights,
                    slews,
                );
                if let Err(error) = &blended {
                    row["zero_weight_blend_error"] = json!(error.to_string());
                    let split = match axis {
                        "slew" => super::weights(w, 0.5)?,
                        _ => super::weights(0.5, w)?,
                    };
                    blended = super::blend_rows(
                        format_version,
                        event_id,
                        &anchors,
                        time_grid_s,
                        split,
                        slews,
                    );
                    row["blend_variant"] = json!("split_duplicate_weights");
                }
                let graded = blended.map_err(|error| ("blend_error", error)).and_then(
                    |(curve, endpoints)| {
                        compare_curves(
                            &curve,
                            endpoints,
                            &target.row.supply_current_a,
                            target.row.endpoints,
                            window,
                        )
                        .map_err(|error| ("comparison_error", error))
                    },
                );
                let comparison = match graded {
                    Ok(comparison) => comparison,
                    Err((outcome, error)) => {
                        row["outcome"] = json!(outcome);
                        row["error"] = json!(error.to_string());
                        // Labelled fallback only: the plain activity-quantile
                        // blend used for the other cells, to show whether the
                        // data interpolates when the production rule errors.
                        if outcome == "blend_error"
                            && format_version != super::FINE_GRID_MODEL_FORMAT_VERSION
                        {
                            row["fallback_quantile_blend"] = match super::blend_rows(
                                super::FINE_GRID_MODEL_FORMAT_VERSION,
                                event_id,
                                &anchors,
                                time_grid_s,
                                weights,
                                slews,
                            )
                            .and_then(|(curve, endpoints)| {
                                compare_curves(
                                    &curve,
                                    endpoints,
                                    &target.row.supply_current_a,
                                    target.row.endpoints,
                                    window,
                                )
                            }) {
                                Ok(fallback) => json!({
                                    "outcome": match fallback.outcome {
                                        ComparisonOutcome::Pass => "pass",
                                        ComparisonOutcome::Mismatch => "fail",
                                        ComparisonOutcome::InvalidReference => "invalid",
                                    },
                                    "comparison": serde_json::to_value(&fallback)
                                        .map_err(|_| Error::case("comparison serialization failed"))?,
                                }),
                                Err(error) => {
                                    json!({"outcome": "error", "error": error.to_string()})
                                }
                            };
                        }
                        rows.push(row);
                        continue;
                    }
                };
                let value = serde_json::to_value(&comparison)
                    .map_err(|_| Error::case("comparison serialization failed"))?;
                let mut failed = Vec::new();
                for (name, check) in value.as_object().unwrap() {
                    if check["passed"] == false {
                        failed.push(name.clone());
                    }
                }
                if let Some(timing) = value["timing"].as_object() {
                    for (name, check) in timing {
                        if check["passed"] == false {
                            failed.push(format!("timing_{name}"));
                        }
                    }
                }
                row["outcome"] = json!(match comparison.outcome {
                    ComparisonOutcome::Pass => "pass",
                    ComparisonOutcome::Mismatch => "fail",
                    ComparisonOutcome::InvalidReference => "invalid",
                });
                row["failed_checks"] = json!(failed);
                row["comparison"] = value;
                rows.push(row);
            }
        }
    }
    Ok(rows)
}

/// Settling against the matched final control: the residual between the
/// switching current and the static final-state control at the same time.
/// The settling time is the start of the last continuous stretch with the
/// residual within 0.1 nA after the event; a residual still outside at the
/// window end is unresolved. Absolute currents and their last-nanosecond
/// drift are reported separately. No asymptote or decay time is fitted.
pub(crate) fn pilot_settling(
    event_id: crate::cell_current::EventId,
    cell: &str,
    samples: &[PilotSample],
) -> Result<Vec<serde_json::Value>> {
    let mut rows = Vec::new();
    for sample in samples {
        let curve = &sample.row.supply_current_a;
        let points: Vec<_> = curve.points().iter().filter(|p| p.t_s() >= 0.0).collect();
        let residuals = points
            .iter()
            .map(|p| Ok((p.t_s(), p.value() - sample.control.value_at(p.t_s())?)))
            .collect::<Result<Vec<_>>>()?;
        let last_outside = residuals
            .iter()
            .rposition(|(_, r)| r.abs() > PILOT_SETTLING_BAND_A);
        let settled_s = match last_outside {
            None => Some(0.0),
            Some(index) if index + 1 < residuals.len() => Some(residuals[index + 1].0),
            Some(_) => None,
        };
        let end = points.last().map_or(0.0, |p| p.t_s());
        // Fixed sample times inside the window, then its last nanosecond.
        let mut times: Vec<f64> = [CALIBRATION_WINDOW_END_S, 12e-9, 16e-9, 24e-9, 32e-9, 40e-9]
            .into_iter()
            .filter(|t| *t < end - 1e-9)
            .collect();
        times.extend([end - 1e-9, end]);
        let event = times
            .iter()
            .map(|t| curve.value_at(*t))
            .collect::<Result<Vec<_>>>()?;
        let control = times
            .iter()
            .map(|t| sample.control.value_at(*t))
            .collect::<Result<Vec<_>>>()?;
        let last = times.len() - 1;
        rows.push(json!({
            "event": event_id.get(), "cell": cell,
            "slew_index": sample.slew_index, "load_index": sample.load_index,
            "slew_s": sample.slew_s, "load_f": sample.load_f,
            "times_s": times,
            "event_a": event,
            "final_control_a": control,
            "residual_a": event.iter().zip(&control).map(|(e, c)| e - c).collect::<Vec<_>>(),
            "event_drift_last_ns_a": event[last - 1] - event[last],
            "control_drift_last_ns_a": control[last - 1] - control[last],
            "settled_s": settled_s,
            "state": match settled_s {
                None => "unresolved",
                Some(t) if t <= CALIBRATION_WINDOW_END_S => "settled_by_8ns",
                Some(_) => "settled_by_window_end",
            },
        }));
    }
    Ok(rows)
}

/// Hide-one outcome counts by event, axis and span, with failing targets.
pub(crate) fn summarize_pilot(
    hide_one: &[serde_json::Value],
    settling: &[serde_json::Value],
) -> serde_json::Value {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<String, BTreeMap<String, serde_json::Value>> = BTreeMap::new();
    for row in hide_one {
        for key in [
            format!(
                "all {} span {}",
                row["axis"].as_str().unwrap(),
                row["span_steps"]
            ),
            format!(
                "event {} {} span {}",
                row["event"],
                row["axis"].as_str().unwrap(),
                row["span_steps"]
            ),
        ] {
            let entry = groups.entry(key).or_default();
            let outcome = row["outcome"].as_str().unwrap().to_owned();
            let count = entry.entry(outcome.clone()).or_insert(json!(0));
            *count = json!(count.as_u64().unwrap() + 1);
            if outcome == "fail" {
                let targets = entry.entry("failed_targets".into()).or_insert(json!([]));
                targets
                    .as_array_mut()
                    .unwrap()
                    .push(row["target_index"].clone());
                for check in row["failed_checks"].as_array().unwrap() {
                    let name = format!("failed {}", check.as_str().unwrap());
                    let count = entry.entry(name).or_insert(json!(0));
                    *count = json!(count.as_u64().unwrap() + 1);
                }
            }
        }
    }
    let mut states: BTreeMap<String, usize> = BTreeMap::new();
    for row in settling {
        *states
            .entry(format!(
                "event {} {}",
                row["event"],
                row["state"].as_str().unwrap()
            ))
            .or_default() += 1;
        *states
            .entry(format!("all {}", row["state"].as_str().unwrap()))
            .or_default() += 1;
    }
    json!({"hide_one": groups, "settling": states})
}

/// Shares around each timing mark, so a mark's sensitivity can be read directly.
/// Entries 1, 4 and 7 are the marks of `TIMING_POINTS`.
const STUDY_SHARES: [f64; 9] = [0.09, 0.10, 0.11, 0.49, 0.50, 0.51, 0.89, 0.90, 0.91];

/// A row's total activity and its times at `STUDY_SHARES`; `None` when idle.
#[derive(Debug, Clone)]
struct RowMarks {
    activity_c: f64,
    times_s: Option<Vec<f64>>,
}

fn row_marks(table: &EventTable) -> Result<Vec<RowMarks>> {
    table
        .rows
        .iter()
        .map(|row| {
            let (activity_c, times_s) =
                quantile::activity_times(&row.supply_current_a, row.endpoints, &STUDY_SHARES)?;
            Ok(RowMarks {
                activity_c,
                times_s,
            })
        })
        .collect()
}

/// Which blend a timing study run grades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StudyBlend {
    Production,
    /// The test-only comparator `quantile::blend_by_sign`.
    BySign,
    /// The approved inverter phase blend on every cell, a comparator in
    /// `docs/development/uneven-grid-interior-diagnosis.md`. No model uses it
    /// beyond the inverter.
    PhaseAll,
    /// Production dispatch with the test-only split staircase
    /// (`quantile::blend_split`), a candidate in
    /// `docs/development/uneven-grid-refined-miss-fix.md`.
    Split,
    /// Production dispatch with lobe-aligned fractions
    /// (`quantile::blend_aligned`), the second candidate there.
    Aligned,
    /// Production dispatch with run-consistent lobe alignment
    /// (`quantile::blend_aligned_runs`), the third candidate there.
    AlignedRuns,
}

/// Whether `super::blend_rows` sends this event to the inverter phase blend.
fn phase_blended(format_version: u32, event_id: crate::cell_current::EventId) -> bool {
    matches!(
        format_version,
        super::INVERTER_PHASE_MODEL_FORMAT_VERSION
            | super::UNEVEN_GRID_MODEL_FORMAT_VERSION
            | super::UNEVEN_REFINED_MODEL_FORMAT_VERSION
            | super::UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION
    ) && crate::cell_current::events::catalogue()
        .iter()
        .any(|event| event.id() == event_id && event.cell() == crate::cell_current::Cell::Inv1)
}

/// Predict node (i, j) from the rows `di` and `dj` steps either side, with
/// physical linear weights, and grade it against the row. See
/// `docs/development/uneven-grid-timing-study.md`.
fn hidden_node_check(
    format_version: u32,
    table: &EventTable,
    marks: &[RowMarks],
    (i, j, di, dj): (usize, usize, usize, usize),
    method: StudyBlend,
) -> Result<serde_json::Value> {
    let (slew, load) = (&table.slew_axis_s, &table.load_axis_f);
    let fraction = |axis: &[f64], k: usize, d: usize| {
        if d == 0 {
            0.0
        } else {
            (axis[k] - axis[k - d]) / (axis[k + d] - axis[k - d])
        }
    };
    let (u, v) = (fraction(slew, i, di), fraction(load, j, dj));
    let corners = [
        (i - di, j - dj),
        (i + di, j - dj),
        (i - di, j + dj),
        (i + di, j + dj),
    ];
    let rows = [
        table_row(table, corners[0].0, corners[0].1)?,
        table_row(table, corners[1].0, corners[1].1)?,
        table_row(table, corners[2].0, corners[2].1)?,
        table_row(table, corners[3].0, corners[3].1)?,
    ];
    let slews = [slew[i - di], slew[i + di], slew[i - di], slew[i + di]];
    let target = table_row(table, i, j)?;
    let result = json!({
        "slew_index": i, "load_index": j, "span": [di, dj], "weights": [u, v],
        "slew_s": slew[i], "load_f": load[j],
        "anchor_ratio": [slew[i + di] / slew[i - di], load[j + dj] / load[j - dj]],
    });
    let w = weights(u, v)?;
    // The same mixture without zero weights, as in `pilot_hide_one`.
    let retry = if di == 0 || dj == 0 {
        Some(weights(
            if di == 0 { 0.5 } else { u },
            if dj == 0 { 0.5 } else { v },
        )?)
    } else {
        None
    };
    let hidden = &marks[i * load.len() + j];
    grade_blend_against_row(
        format_version,
        table,
        marks,
        (corners, rows, slews),
        (w, retry),
        (target, hidden),
        method,
        result,
    )
}

/// Blend four rows as the model does and grade the result against `target`
/// with the acceptance comparison, adding the timing study's measures.
#[allow(clippy::too_many_arguments)]
fn grade_blend_against_row(
    format_version: u32,
    table: &EventTable,
    marks: &[RowMarks],
    (corners, rows, slews): ([(usize, usize); 4], [&TableRow; 4], [f64; 4]),
    (w, retry): ([f64; 4], Option<[f64; 4]>),
    (target, hidden): (&TableRow, &RowMarks),
    method: StudyBlend,
    mut result: serde_json::Value,
) -> Result<serde_json::Value> {
    use crate::cell_current::metrics::proposed_acceptance::{
        compare_curves, ComparisonOutcome, Timing,
    };
    let load = &table.load_axis_f;
    let blend = |mixture: [f64; 4]| match method {
        StudyBlend::Production => super::blend_rows(
            format_version,
            table.event_id,
            &rows,
            &table.time_grid_s,
            mixture,
            slews,
        ),
        StudyBlend::BySign => quantile::blend_by_sign(
            rows.map(|row| (&row.supply_current_a, row.endpoints)),
            mixture,
        ),
        StudyBlend::PhaseAll => super::phase_quantile::blend_budgeted(
            rows.map(|row| (&row.supply_current_a, row.endpoints)),
            mixture,
            slews,
        ),
        StudyBlend::Split => {
            let curves = rows.map(|row| (&row.supply_current_a, row.endpoints));
            if phase_blended(format_version, table.event_id) {
                super::phase_quantile::blend_budgeted_split(curves, mixture, slews)
            } else {
                quantile::blend_split(curves, mixture)
            }
        }
        StudyBlend::Aligned => {
            let curves = rows.map(|row| (&row.supply_current_a, row.endpoints));
            if phase_blended(format_version, table.event_id) {
                super::phase_quantile::blend_budgeted_aligned(curves, mixture, slews)
            } else {
                quantile::blend_aligned(curves, mixture)
            }
        }
        StudyBlend::AlignedRuns => {
            let curves = rows.map(|row| (&row.supply_current_a, row.endpoints));
            if phase_blended(format_version, table.event_id) {
                super::phase_quantile::blend_budgeted_aligned_runs(curves, mixture, slews)
            } else {
                quantile::blend_aligned_runs(curves, mixture)
            }
        }
    };
    let mut blended = blend(w);
    if let (Err(error), Some(retry)) = (&blended, retry) {
        result["zero_weight_blend_error"] = json!(error.to_string());
        blended = blend(retry);
    }
    let (curve, endpoints) = match blended {
        Ok(blended) => blended,
        Err(error) => {
            result["outcome"] = json!("blend_error");
            result["error"] = json!(error.to_string());
            return Ok(result);
        }
    };
    let window = Window::try_new(table.time_grid_s[0], *table.time_grid_s.last().unwrap())?;
    let comparison = match compare_curves(
        &curve,
        endpoints,
        &target.supply_current_a,
        target.endpoints,
        window,
    ) {
        Ok(comparison) => comparison,
        Err(error) => {
            result["outcome"] = json!("comparison_error");
            result["error"] = json!(error.to_string());
            return Ok(result);
        }
    };
    result["outcome"] = json!(match comparison.outcome {
        ComparisonOutcome::Pass => "pass",
        ComparisonOutcome::Mismatch => "fail",
        ComparisonOutcome::InvalidReference => "invalid",
    });
    let value = serde_json::to_value(&comparison)
        .map_err(|_| Error::case("comparison serialization failed"))?;
    let mut failed = Vec::new();
    for (name, check) in value.as_object().unwrap() {
        if check["passed"] == false {
            failed.push(name.clone());
        }
    }
    if let Some(timing) = value["timing"].as_object() {
        for (name, check) in timing {
            if check["passed"] == false {
                failed.push(format!("timing_{name}"));
            }
        }
    }
    result["failed_checks"] = json!(failed);
    result["comparison"] = value;

    // The blend's timing weights: `quantile::blend` fades a nearly quiet row.
    let at = |(a, b): (usize, usize)| &marks[a * load.len() + b];
    let largest = corners
        .iter()
        .map(|&c| at(c).activity_c)
        .fold(0.0, f64::max);
    let mut timing = [0.0; 4];
    if largest > 0.0 {
        for (k, &corner) in corners.iter().enumerate() {
            timing[k] = w[k] * (at(corner).activity_c / (0.01 * largest)).min(1.0);
        }
    }
    let timing_sum: f64 = timing.iter().sum();
    let (activity_c, times_s) = quantile::activity_times(&curve, endpoints, &STUDY_SHARES)?;
    let mean_activity_c: f64 = corners
        .iter()
        .zip(w)
        .map(|(&corner, weight)| weight * at(corner).activity_c)
        .sum();
    result["activity_c"] = json!({
        "target": hidden.activity_c, "prediction": activity_c, "weighted_mean": mean_activity_c,
    });
    let (Timing::Available { .. }, Some(true_times), Some(predicted), true) = (
        comparison.timing,
        hidden.times_s.as_ref(),
        times_s.as_ref(),
        timing_sum > 0.0,
    ) else {
        return Ok(result);
    };
    let reached = quantile::activity_shares(&curve, endpoints, true_times)?
        .ok_or_else(|| Error::case("active prediction has no activity shares"))?;
    let mut measures = Vec::with_capacity(TIMING_POINTS.len());
    for (k, share) in TIMING_POINTS.iter().enumerate() {
        let index = 3 * k + 1;
        let (mut transport, mut lowest, mut highest) = (0.0, f64::INFINITY, f64::NEG_INFINITY);
        for (corner_index, &corner) in corners.iter().enumerate() {
            if w[corner_index] == 0.0 {
                continue;
            }
            let Some(times) = at(corner).times_s.as_ref() else {
                continue;
            };
            transport += timing[corner_index] / timing_sum * times[index];
            lowest = lowest.min(times[index]);
            highest = highest.max(times[index]);
        }
        measures.push(json!({
            "share": share,
            "target_s": true_times[index],
            "prediction_s": predicted[index],
            "transport_s": transport,
            "anchor_min_s": lowest,
            "anchor_max_s": highest,
            "spread_s": (true_times[index + 1] - true_times[index])
                .max(true_times[index] - true_times[index - 1]),
            "prediction_share_at_target": reached[index],
        }));
    }
    result["marks"] = json!(measures);
    Ok(result)
}

/// The timing study's checks and row marks for one event of a stored model. A
/// check touching a filled node, or a filled row's marks, is labelled as such.
pub(crate) fn uneven_timing_study_event(
    model: &Model,
    table_index: usize,
    cell: &str,
    filled: &[(u16, u8, u8)],
    method: StudyBlend,
) -> Result<(Vec<serde_json::Value>, Vec<serde_json::Value>)> {
    let table = &model.record.events[table_index];
    let event = table.event_id.get();
    let marks = row_marks(table)?;
    let is_filled = |(a, b): (usize, usize)| filled.contains(&(event, a as u8, b as u8));
    let (slews, loads) = (table.slew_axis_s.len(), table.load_axis_f.len());
    let mut checks = Vec::new();
    let mut stored = Vec::with_capacity(marks.len());
    for i in 0..slews {
        for j in 0..loads {
            let row = &marks[i * loads + j];
            stored.push(json!({
                "event": event, "cell": cell, "slew_index": i, "load_index": j,
                "slew_s": table.slew_axis_s[i], "load_f": table.load_axis_f[j],
                "filled": is_filled((i, j)), "activity_c": row.activity_c,
                "shares": STUDY_SHARES, "times_s": row.times_s,
            }));
            for (di, dj) in [(1, 0), (0, 1), (1, 1)] {
                if i < di || i + di >= slews || j < dj || j + dj >= loads {
                    continue;
                }
                let touches_fill = [
                    (i, j),
                    (i - di, j - dj),
                    (i + di, j - dj),
                    (i - di, j + dj),
                    (i + di, j + dj),
                ]
                .into_iter()
                .any(is_filled);
                let mut check = if touches_fill {
                    json!({
                        "slew_index": i, "load_index": j, "span": [di, dj],
                        "outcome": "skipped_fill",
                    })
                } else {
                    hidden_node_check(
                        model.record.format_version,
                        table,
                        &marks,
                        (i, j, di, dj),
                        method,
                    )?
                };
                check["event"] = json!(event);
                check["cell"] = json!(cell);
                checks.push(check);
            }
        }
    }
    Ok((checks, stored))
}

/// Grade one event's interior-probe rows against the model at their points
/// (`docs/development/uneven-grid-interior-probe.md`), with the production
/// blend, the acceptance comparison and the timing study's measures. A point
/// touching a filled node is graded and labelled.
pub(crate) fn interior_probe_event(
    model: &Model,
    table_index: usize,
    cell: &str,
    filled: &[(u16, u8, u8)],
    points: &[(crate::cell_current::Case, TableRow)],
    method: StudyBlend,
) -> Result<Vec<serde_json::Value>> {
    interior_probe_table(
        model.record.format_version,
        &model.record.events[table_index],
        cell,
        filled,
        points,
        method,
    )
}

fn interior_probe_table(
    format_version: u32,
    table: &EventTable,
    cell: &str,
    filled: &[(u16, u8, u8)],
    points: &[(crate::cell_current::Case, TableRow)],
    method: StudyBlend,
) -> Result<Vec<serde_json::Value>> {
    let marks = row_marks(table)?;
    let mut checks = Vec::with_capacity(points.len());
    for (case, row) in points {
        let slew = super::locate_axis(&table.slew_axis_s, case.slew_s(), "probe slew_s")?;
        let load = super::locate_axis(&table.load_axis_f, case.load_f(), "probe load_f")?;
        if case.id().event() != table.event_id
            || row.case_id != *case.id()
            || (slew.0, load.0)
                != (
                    usize::from(case.id().slew_index()),
                    usize::from(case.id().load_index()),
                )
            || slew.1 != slew.0 + 1
            || load.1 != load.0 + 1
        {
            return Err(Error::case(
                "an interior-probe point must lie inside the model cell it names",
            ));
        }
        checks.push(grade_point_in_cell(
            format_version,
            table,
            &marks,
            cell,
            filled,
            (case, row),
            (slew, load),
            method,
        )?);
    }
    Ok(checks)
}

/// Grade one point lying in the table cell that `slew` and `load` locate.
fn grade_point_in_cell(
    format_version: u32,
    table: &EventTable,
    marks: &[RowMarks],
    cell: &str,
    filled: &[(u16, u8, u8)],
    (case, row): (&crate::cell_current::Case, &TableRow),
    ((slew_lower, slew_upper, u), (load_lower, load_upper, v)): (
        (usize, usize, f64),
        (usize, usize, f64),
    ),
    method: StudyBlend,
) -> Result<serde_json::Value> {
    let event = table.event_id.get();
    let corners = [
        (slew_lower, load_lower),
        (slew_upper, load_lower),
        (slew_lower, load_upper),
        (slew_upper, load_upper),
    ];
    let rows = [
        table_row(table, corners[0].0, corners[0].1)?,
        table_row(table, corners[1].0, corners[1].1)?,
        table_row(table, corners[2].0, corners[2].1)?,
        table_row(table, corners[3].0, corners[3].1)?,
    ];
    let (activity_c, times_s) =
        quantile::activity_times(&row.supply_current_a, row.endpoints, &STUDY_SHARES)?;
    let target = RowMarks {
        activity_c,
        times_s,
    };
    let slews =
        [corners[0], corners[1], corners[2], corners[3]].map(|(slew, _)| table.slew_axis_s[slew]);
    let fill_adjacent = corners
        .iter()
        .any(|(slew, load)| filled.contains(&(event, *slew as u8, *load as u8)));
    let result = json!({
        "event": event, "cell": cell,
        "slew_index": slew_lower, "load_index": load_lower,
        "slew_s": case.slew_s(), "load_f": case.load_f(), "weights": [u, v],
        "anchor_ratio": [
            table.slew_axis_s[slew_upper] / table.slew_axis_s[slew_lower],
            table.load_axis_f[load_upper] / table.load_axis_f[load_lower],
        ],
        "fill_adjacent": fill_adjacent,
        // With the window, these give the baseline-dominated threshold.
        "row_endpoints_a": [row.endpoints.initial_a(), row.endpoints.final_a()],
        "window_s": [table.time_grid_s[0], table.time_grid_s[table.time_grid_s.len() - 1]],
    });
    grade_blend_against_row(
        format_version,
        table,
        marks,
        (corners, rows, slews),
        (weights(u, v)?, None),
        (row, &target),
        method,
        result,
    )
}

/// The four anchors of one closer-slew or closer-load target: `[lower slew,
/// upper slew]` of `[lower load, upper load]`, with their two slews and two
/// loads. Closer-slew anchors sit at the cell's load nodes.
pub(crate) struct CloserAnchors {
    pub(crate) slews_s: [f64; 2],
    pub(crate) loads_f: [f64; 2],
    pub(crate) rows: [[TableRow; 2]; 2],
}

/// A target's four anchor conditions: lower slew then upper slew, each at the
/// lower load node then the upper. `slew_cell` and `load_cell` name its cell.
pub(crate) fn closer_anchor_keys(event: u16, slew_cell: u8, load_cell: u8) -> [(u16, u8, u8); 4] {
    let first = crate::cell_current::events::CLOSER_SLEW_FIRST_ANCHOR + 2 * slew_cell;
    [
        (event, first, load_cell),
        (event, first, load_cell + 1),
        (event, first + 1, load_cell),
        (event, first + 1, load_cell + 1),
    ]
}

/// A closer-load target's four anchor conditions, in the order of
/// `closer_anchor_keys`: lower slew then upper, each at the lower load anchor
/// (index `2 load_cell`) then the upper.
pub(crate) fn closer_load_anchor_keys(
    event: u16,
    slew_cell: u8,
    load_cell: u8,
) -> [(u16, u8, u8); 4] {
    let first = crate::cell_current::events::CLOSER_LOAD_FIRST_ANCHOR + 2 * slew_cell;
    let lower = 2 * load_cell;
    [
        (event, first, lower),
        (event, first, lower + 1),
        (event, first + 1, lower),
        (event, first + 1, lower + 1),
    ]
}

/// Assemble a target's anchors from saved rows by name. Refuses a missing key
/// and a row that names another condition.
pub(crate) fn closer_anchors(
    rows: &std::collections::BTreeMap<(u16, u8, u8), (crate::cell_current::Case, TableRow)>,
    keys: [(u16, u8, u8); 4],
) -> Result<CloserAnchors> {
    let anchor = |key: (u16, u8, u8)| {
        let (case, row) = rows
            .get(&key)
            .ok_or_else(|| Error::case("a closer-slew anchor is missing"))?;
        let id = &row.case_id;
        if (id.event().get(), id.slew_index(), id.load_index()) != key || id != case.id() {
            return Err(Error::case(
                "a closer-slew anchor row names another condition",
            ));
        }
        Ok((case, row))
    };
    let [lower_lower, lower_upper, upper_lower, upper_upper] = keys.map(anchor);
    let (lower_lower, lower_upper) = (lower_lower?, lower_upper?);
    let (upper_lower, upper_upper) = (upper_lower?, upper_upper?);
    if lower_lower.0.slew_s() != lower_upper.0.slew_s()
        || upper_lower.0.slew_s() != upper_upper.0.slew_s()
        || lower_lower.0.load_f() != upper_lower.0.load_f()
        || lower_upper.0.load_f() != upper_upper.0.load_f()
    {
        return Err(Error::case(
            "closer-slew anchors do not form one slew and load cell",
        ));
    }
    Ok(CloserAnchors {
        slews_s: [lower_lower.0.slew_s(), upper_lower.0.slew_s()],
        loads_f: [lower_lower.0.load_f(), lower_upper.0.load_f()],
        rows: [
            [lower_lower.1.clone(), lower_upper.1.clone()],
            [upper_lower.1.clone(), upper_upper.1.clone()],
        ],
    })
}

/// Grade one closer-slew or closer-load target
/// (`docs/development/uneven-grid-closer-slew-pilot.md`,
/// `docs/development/uneven-grid-closer-load-pilot.md`). The anchors replace
/// the model cell's two slew columns and two load nodes, and everything else
/// is the probe's grading, so production nodes given as anchors reproduce the
/// probe's result.
pub(crate) fn closer_slew_point(
    model: &Model,
    table_index: usize,
    cell: &str,
    target: (&crate::cell_current::Case, &TableRow),
    anchors: CloserAnchors,
) -> Result<serde_json::Value> {
    closer_slew_table(
        model.record.format_version,
        &model.record.events[table_index],
        cell,
        target,
        anchors,
    )
}

fn closer_slew_table(
    format_version: u32,
    table: &EventTable,
    cell: &str,
    (case, row): (&crate::cell_current::Case, &TableRow),
    anchors: CloserAnchors,
) -> Result<serde_json::Value> {
    let (load_lower, load_upper, _) =
        super::locate_axis(&table.load_axis_f, case.load_f(), "target load_f")?;
    let [slew_lower, slew_upper] = anchors.slews_s;
    let [anchor_lower, anchor_upper] = anchors.loads_f;
    if case.id().event() != table.event_id
        || row.case_id != *case.id()
        || usize::from(case.id().load_index()) != load_lower
        || load_upper != load_lower + 1
        || !(slew_lower < case.slew_s() && case.slew_s() < slew_upper)
        || !(table.load_axis_f[load_lower] <= anchor_lower
            && anchor_lower < case.load_f()
            && case.load_f() < anchor_upper
            && anchor_upper <= table.load_axis_f[load_upper])
    {
        return Err(Error::case(
            "a closer target must lie between its anchors in the load cell it names",
        ));
    }
    // Production's fractions: the two-node table is too short for
    // `locate_axis`, whose arithmetic these repeat, so node loads give its `v`.
    let u = (case.slew_s() - slew_lower) / (slew_upper - slew_lower);
    let v = (case.load_f() - anchor_lower) / (anchor_upper - anchor_lower);
    let [[lower_lower, lower_upper], [upper_lower, upper_upper]] = anchors.rows;
    let cell_table = EventTable {
        event_id: table.event_id,
        time_grid_s: table.time_grid_s.clone(),
        slew_axis_s: anchors.slews_s.to_vec(),
        load_axis_f: anchors.loads_f.to_vec(),
        rows: vec![lower_lower, lower_upper, upper_lower, upper_upper],
    };
    let marks = row_marks(&cell_table)?;
    let mut graded = grade_point_in_cell(
        format_version,
        &cell_table,
        &marks,
        cell,
        &[],
        (case, row),
        ((0, 1, u), (0, 1, v)),
        StudyBlend::Production,
    )?;
    // The cell's own coordinates, not the two-node table's.
    graded["slew_index"] = json!(case.id().slew_index());
    graded["load_index"] = json!(load_lower);
    Ok(graded)
}

/// The lower nodes of the model cell holding a point.
pub(crate) fn enclosing_cell(
    model: &Model,
    table_index: usize,
    case: &crate::cell_current::Case,
) -> Result<(usize, usize)> {
    let table = &model.record.events[table_index];
    let (slew, _, _) = super::locate_axis(&table.slew_axis_s, case.slew_s(), "point slew_s")?;
    let (load, _, _) = super::locate_axis(&table.load_axis_f, case.load_f(), "point load_f")?;
    Ok((slew, load))
}

/// A node's stored row under another case id, for checking the grader against
/// production.
pub(crate) fn stored_row(
    model: &Model,
    table_index: usize,
    slew: usize,
    load: usize,
    case_id: crate::cell_current::CaseId,
) -> Result<TableRow> {
    let mut row = table_row(&model.record.events[table_index], slew, load)?.clone();
    row.case_id = case_id;
    Ok(row)
}

/// One slew node of a stored model's event table.
pub(crate) fn slew_node(model: &Model, table_index: usize, slew: usize) -> f64 {
    model.record.events[table_index].slew_axis_s[slew]
}

/// One load node of a stored model's event table.
pub(crate) fn load_node(model: &Model, table_index: usize, load: usize) -> f64 {
    model.record.events[table_index].load_axis_f[load]
}

/// The refined grid's model check (`docs/development/uneven-grid-refined-plan.md`,
/// after the run, step 3): each measured point of one event, wherever it lies
/// in the table. A point on a node in both axes is a node check: whether the
/// stored row's curve and endpoints equal the measured row's. Any other point
/// is graded as the interior probe was, against the model's own blend over the
/// cell (or node line) that `locate_axis` gives, the rule predictions use.
pub(crate) fn refined_check_event(
    model: &Model,
    table_index: usize,
    cell: &str,
    filled: &[(u16, u8, u8)],
    points: &[(crate::cell_current::Case, TableRow)],
    method: StudyBlend,
) -> Result<Vec<serde_json::Value>> {
    let table = &model.record.events[table_index];
    let marks = row_marks(table)?;
    let mut checks = Vec::with_capacity(points.len());
    for (case, row) in points {
        if case.id().event() != table.event_id || row.case_id != *case.id() {
            return Err(Error::case(
                "a model-check point must be its own row in its event's table",
            ));
        }
        let slew = super::locate_axis(&table.slew_axis_s, case.slew_s(), "point slew_s")?;
        let load = super::locate_axis(&table.load_axis_f, case.load_f(), "point load_f")?;
        let (on_slew, on_load) = (slew.0 == slew.1, load.0 == load.1);
        let mut check = if on_slew && on_load {
            let stored = table_row(table, slew.0, load.0)?;
            json!({
                "event": table.event_id.get(), "cell": cell,
                "slew_index": slew.0, "load_index": load.0,
                "slew_s": case.slew_s(), "load_f": case.load_f(),
                "outcome": "node",
                "row_matches": stored.supply_current_a == row.supply_current_a
                    && stored.endpoints == row.endpoints,
            })
        } else {
            grade_point_in_cell(
                model.record.format_version,
                table,
                &marks,
                cell,
                filled,
                (case, row),
                (slew, load),
                method,
            )?
        };
        check["on_slew_node"] = json!(on_slew);
        check["on_load_node"] = json!(on_load);
        checks.push(check);
    }
    Ok(checks)
}

/// Whether a re-simulated node's saved curve and endpoints equal the stored
/// node's. The closer-slew pilot checks its route with this.
pub(crate) fn node_row_matches(
    model: &Model,
    table_index: usize,
    slew: usize,
    load: usize,
    row: &TableRow,
) -> Result<bool> {
    let stored = table_row(&model.record.events[table_index], slew, load)?;
    Ok(stored.supply_current_a == row.supply_current_a && stored.endpoints == row.endpoints)
}

/// One off-node point's four corner rows, bilinear weights, saved row and
/// production prediction, as plain (time, current) lists for offline study of
/// the refined model's misses. Reads only; changes no model.
pub(crate) fn refined_point_curves(
    model: &Model,
    table_index: usize,
    (case, row): (&crate::cell_current::Case, &TableRow),
) -> Result<serde_json::Value> {
    let table = &model.record.events[table_index];
    if case.id().event() != table.event_id || row.case_id != *case.id() {
        return Err(Error::case(
            "a dumped point must be its own row in its event's table",
        ));
    }
    let (slew_lower, slew_upper, u) =
        super::locate_axis(&table.slew_axis_s, case.slew_s(), "point slew_s")?;
    let (load_lower, load_upper, v) =
        super::locate_axis(&table.load_axis_f, case.load_f(), "point load_f")?;
    let corners = [
        (slew_lower, load_lower),
        (slew_upper, load_lower),
        (slew_lower, load_upper),
        (slew_upper, load_upper),
    ];
    let rows = [
        table_row(table, corners[0].0, corners[0].1)?,
        table_row(table, corners[1].0, corners[1].1)?,
        table_row(table, corners[2].0, corners[2].1)?,
        table_row(table, corners[3].0, corners[3].1)?,
    ];
    let slews = corners.map(|(slew, _)| table.slew_axis_s[slew]);
    let w = weights(u, v)?;
    let (prediction, endpoints) = super::blend_rows(
        model.record.format_version,
        table.event_id,
        &rows,
        &table.time_grid_s,
        w,
        slews,
    )?;
    let curve = |curve: &Curve, endpoints: Endpoints| {
        json!({
            "initial_a": endpoints.initial_a(),
            "final_a": endpoints.final_a(),
            "points": curve
                .points()
                .iter()
                .map(|point| [point.t_s(), point.value()])
                .collect::<Vec<_>>(),
        })
    };
    Ok(json!({
        "event": table.event_id.get(),
        "slew_s": case.slew_s(),
        "load_f": case.load_f(),
        "fractions": [u, v],
        "weights": w,
        "corners": corners.iter().zip(rows).map(|((slew, load), corner)| json!({
            "slew_index": slew,
            "load_index": load,
            "slew_s": table.slew_axis_s[*slew],
            "load_f": table.load_axis_f[*load],
            "row": curve(&corner.supply_current_a, corner.endpoints),
        })).collect::<Vec<_>>(),
        "target": curve(&row.supply_current_a, row.endpoints),
        "prediction": curve(&prediction, endpoints),
    }))
}

/// Every node, as (event, slew index, load index), whose stored row differs
/// between two models of the same grid, or `None` if their tables differ in
/// shape. Used to show a re-assembled model keeps its measured rows.
pub(crate) fn differing_rows(left: &Model, right: &Model) -> Option<Vec<(u16, usize, usize)>> {
    let (a, b) = (&left.record.events, &right.record.events);
    if a.len() != b.len() {
        return None;
    }
    let mut differing = Vec::new();
    for (x, y) in a.iter().zip(b) {
        if x.event_id != y.event_id
            || x.slew_axis_s != y.slew_axis_s
            || x.load_axis_f != y.load_axis_f
            || x.time_grid_s != y.time_grid_s
            || x.rows.len() != y.rows.len()
        {
            return None;
        }
        let loads = x.load_axis_f.len();
        for (index, (p, q)) in x.rows.iter().zip(&y.rows).enumerate() {
            if p != q {
                differing.push((x.event_id.get(), index / loads, index % loads));
            }
        }
    }
    Some(differing)
}

/// The study's activity and times on a curve, to compare with a graded point.
pub(crate) fn study_marks(curve: &Curve, endpoints: Endpoints) -> Result<(f64, Option<Vec<f64>>)> {
    quantile::activity_times(curve, endpoints, &STUDY_SHARES)
}

/// The stored model's number of event tables.
pub(crate) fn event_table_count(model: &Model) -> usize {
    model.record.events.len()
}

/// The event id of one stored table.
pub(crate) fn event_table_id(model: &Model, table_index: usize) -> u16 {
    model.record.events[table_index].event_id.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 x 3 event whose current is a main pulse from 0 to 40 ps and a tail
    /// lobe from 300 to 330 ps. The lobe's share of the activity falls with the
    /// slew index, so the true t90 jumps out of the lobe between nodes.
    fn plateau_table(tail_a: [f64; 3]) -> EventTable {
        pulse_table(100e-6, tail_a)
    }

    fn pulse_table(main_a: f64, tail_a: [f64; 3]) -> EventTable {
        use super::super::TableRow;
        use crate::cell_current::{CaseId, CaseKind, EventId, Point};
        let event_id = EventId::try_new(3).unwrap();
        let grid: Vec<f64> = (-100..=600).map(|k| k as f64 * 1e-12).collect();
        let mut rows = Vec::new();
        for (i, tail) in tail_a.iter().enumerate() {
            for j in 0..3 {
                let points = grid
                    .iter()
                    .map(|&t| {
                        let value = if (0.0..=40e-12).contains(&t) {
                            main_a
                        } else if (300e-12..=330e-12).contains(&t) {
                            *tail
                        } else {
                            0.0
                        };
                        Point::try_new(t, value).unwrap()
                    })
                    .collect();
                rows.push(TableRow {
                    case_id: CaseId::try_new(event_id, CaseKind::Calibration, i as u8, j as u8)
                        .unwrap(),
                    raw_sha256: crate::cell_current::types::Sha256::try_new("0".repeat(64), "test")
                        .unwrap(),
                    supply_current_a: Curve::with_jumps(points).unwrap(),
                    endpoints: Endpoints::try_new(0.0, 0.0).unwrap(),
                });
            }
        }
        EventTable {
            event_id,
            time_grid_s: grid,
            slew_axis_s: vec![10e-12, 20e-12, 30e-12],
            load_axis_f: vec![1e-15, 2e-15, 3e-15],
            rows,
        }
    }

    /// A probe row is graded against the blend of the four corners of the cell
    /// it names. A row like its corners passes, one with a smaller tail lobe
    /// misses t90, and a point outside its named cell is refused.
    #[test]
    fn interior_probe_grading_reads_the_named_cell_and_finds_a_miss() {
        use crate::cell_current::{Case, CaseId, CaseKind};
        let table = plateau_table([23.5e-6; 3]);
        let point = |target: &EventTable, slew: u8, load: u8, slew_s: f64, load_f: f64| {
            let id = CaseId::try_new(table.event_id, CaseKind::Pilot, slew, load).unwrap();
            let mut row = table_row(target, 0, 0).unwrap().clone();
            row.case_id = id.clone();
            (Case::try_new(id, slew_s, load_f).unwrap(), row)
        };
        let grade = |points: &[(Case, TableRow)]| {
            interior_probe_table(
                super::super::UNEVEN_GRID_MODEL_FORMAT_VERSION,
                &table,
                "test",
                &[(3, 1, 2)],
                points,
                StudyBlend::Production,
            )
        };
        let graded = grade(&[
            point(&table, 0, 0, 15e-12, 1.5e-15),
            point(&table, 1, 1, 25e-12, 2.5e-15),
        ])
        .unwrap();
        assert_eq!(graded[0]["outcome"], "pass", "{}", graded[0]);
        for weight in graded[0]["weights"].as_array().unwrap() {
            assert!((weight.as_f64().unwrap() - 0.5).abs() < 1e-12);
        }
        assert_eq!(graded[0]["fill_adjacent"], false);
        assert_eq!(graded[0]["row_endpoints_a"], json!([0.0, 0.0]));
        assert_eq!(graded[0]["window_s"], json!([-100e-12, 600e-12]));
        assert_eq!(graded[1]["fill_adjacent"], true);
        let smaller = plateau_table([5.6e-6; 3]);
        let missed = grade(&[point(&smaller, 0, 0, 15e-12, 1.5e-15)]).unwrap();
        assert_eq!(missed[0]["outcome"], "fail", "{}", missed[0]);
        assert!(missed[0]["failed_checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "timing_t90_s"));
        assert!(grade(&[point(&table, 1, 0, 15e-12, 1.5e-15)]).is_err());
    }

    /// Given a cell's own nodes as anchors, the closer-slew grader must give
    /// the probe grader's result, for the quantile and the phase blend.
    #[test]
    fn closer_slew_grading_of_production_nodes_is_the_probe_grading() {
        use crate::cell_current::{Case, CaseId, CaseKind, EventId};
        for event in [3, 0] {
            let mut table = plateau_table([23.5e-6, 13.2e-6, 5.6e-6]);
            table.event_id = EventId::try_new(event).unwrap();
            let id = CaseId::try_new(table.event_id, CaseKind::Pilot, 1, 1).unwrap();
            for target in [&plateau_table([9.0e-6; 3]), &plateau_table([5.6e-6; 3])] {
                let mut row = table_row(target, 0, 0).unwrap().clone();
                row.case_id = id.clone();
                let case = Case::try_new(id.clone(), 25e-12, 2.5e-15).unwrap();
                let probe = interior_probe_table(
                    super::super::UNEVEN_GRID_MODEL_FORMAT_VERSION,
                    &table,
                    "test",
                    &[],
                    &[(case.clone(), row.clone())],
                    StudyBlend::Production,
                )
                .unwrap()
                .remove(0);
                let node = |slew, load| table_row(&table, slew, load).unwrap().clone();
                let closer = closer_slew_table(
                    super::super::UNEVEN_GRID_MODEL_FORMAT_VERSION,
                    &table,
                    "test",
                    (&case, &row),
                    CloserAnchors {
                        slews_s: [table.slew_axis_s[1], table.slew_axis_s[2]],
                        loads_f: [table.load_axis_f[1], table.load_axis_f[2]],
                        rows: [[node(1, 1), node(1, 2)], [node(2, 1), node(2, 2)]],
                    },
                )
                .unwrap();
                assert_eq!(closer, probe);
                assert!(probe["outcome"] == "pass" || probe["outcome"] == "fail");
            }
        }
    }

    /// The anchors decide the prediction and its slew and load weights, and a
    /// target must lie between them in the load cell it names.
    #[test]
    fn closer_slew_grading_uses_its_anchors_and_refuses_a_misplaced_target() {
        use crate::cell_current::{Case, CaseId, CaseKind};
        let table = plateau_table([23.5e-6; 3]);
        let id = CaseId::try_new(table.event_id, CaseKind::Pilot, 0, 0).unwrap();
        let mut row = table_row(&table, 0, 0).unwrap().clone();
        row.case_id = id.clone();
        let different = plateau_table([5.6e-6; 3]);
        let anchors = |slews_s, loads_f, source: &EventTable| {
            let node = |slew, load| table_row(source, slew, load).unwrap().clone();
            CloserAnchors {
                slews_s,
                loads_f,
                rows: [[node(0, 0), node(0, 1)], [node(1, 0), node(1, 1)]],
            }
        };
        let nodes = [1e-15, 2e-15];
        let grade = |slew_s, load_f, anchors| {
            closer_slew_table(
                super::super::UNEVEN_GRID_MODEL_FORMAT_VERSION,
                &table,
                "test",
                (&Case::try_new(id.clone(), slew_s, load_f).unwrap(), &row),
                anchors,
            )
        };
        let good = grade(15e-12, 1.5e-15, anchors([12e-12, 22e-12], nodes, &table)).unwrap();
        assert_eq!(good["outcome"], "pass", "{good}");
        assert!((good["weights"][0].as_f64().unwrap() - 0.3).abs() < 1e-12);
        assert!((good["weights"][1].as_f64().unwrap() - 0.5).abs() < 1e-12);
        assert!((good["anchor_ratio"][0].as_f64().unwrap() - 22.0 / 12.0).abs() < 1e-12);
        assert_eq!(good["slew_index"], 0);
        let bad = grade(
            15e-12,
            1.5e-15,
            anchors([12e-12, 22e-12], nodes, &different),
        )
        .unwrap();
        assert_eq!(bad["outcome"], "fail", "{bad}");
        assert!(grade(11e-12, 1.5e-15, anchors([12e-12, 22e-12], nodes, &table)).is_err());
        assert!(grade(12e-12, 1.5e-15, anchors([12e-12, 22e-12], nodes, &table)).is_err());
        assert!(grade(15e-12, 2.5e-15, anchors([12e-12, 22e-12], nodes, &table)).is_err());

        // Closer loads inside the cell set the load weight and ratio; the
        // target keeps its model load cell.
        let closer = [1.2e-15, 1.6e-15];
        let inside = grade(15e-12, 1.5e-15, anchors([12e-12, 22e-12], closer, &table)).unwrap();
        assert_eq!(inside["outcome"], "pass", "{inside}");
        assert!((inside["weights"][1].as_f64().unwrap() - 0.75).abs() < 1e-12);
        assert!((inside["anchor_ratio"][1].as_f64().unwrap() - 4.0 / 3.0).abs() < 1e-12);
        assert_eq!(inside["load_index"], 0);
        // A target outside its load anchors, or anchors outside its load
        // cell, is refused.
        for loads_f in [
            [1.6e-15, 1.8e-15],
            [1.2e-15, 1.5e-15],
            [0.9e-15, 1.8e-15],
            [1.2e-15, 2.1e-15],
        ] {
            assert!(grade(15e-12, 1.5e-15, anchors([12e-12, 22e-12], loads_f, &table)).is_err());
        }
    }

    /// Four anchors that differ in height and width, so a swapped anchor, a
    /// wrong weight or a wrong slew moves the prediction. Assembly works by
    /// name, and the prediction must be production's blend of the corners a
    /// hand calculation gives, for the quantile and the phase blend.
    #[test]
    fn closer_slew_anchors_are_assembled_by_name_and_weighted_as_production() {
        use crate::cell_current::{Case, CaseId, CaseKind, EventId, Point};
        use std::collections::BTreeMap;
        let format = super::super::UNEVEN_GRID_MODEL_FORMAT_VERSION;
        for event in [3u16, 0] {
            let mut table = pulse_table(100e-6, [0.0; 3]);
            table.event_id = EventId::try_new(event).unwrap();
            let grid = table.time_grid_s.clone();
            let slews_s = [24e-12, 33.6e-12];
            let row = |id: CaseId, side: usize, node: usize| {
                let (height, end) = (
                    (100 + 40 * side + 15 * node) as f64 * 1e-6,
                    (30 + 12 * side + 5 * node) as f64 * 1e-12,
                );
                let points = grid
                    .iter()
                    .map(|&t| {
                        let value = if (0.0..=end).contains(&t) {
                            height
                        } else {
                            0.0
                        };
                        Point::try_new(t, value).unwrap()
                    })
                    .collect();
                TableRow {
                    case_id: id,
                    raw_sha256: crate::cell_current::types::Sha256::try_new("0".repeat(64), "test")
                        .unwrap(),
                    supply_current_a: Curve::with_jumps(points).unwrap(),
                    endpoints: Endpoints::try_new(0.0, 0.0).unwrap(),
                }
            };
            // Slew cell 1, load cell 0 of a 1, 2, 3 fF axis: closer-slew
            // anchors at the load nodes, closer-load anchors inside the cell.
            // Keys are pinned by value: the rows below are built from them.
            let variants = [
                (
                    closer_anchor_keys(event, 1, 0),
                    [(event, 7, 0), (event, 7, 1), (event, 8, 0), (event, 8, 1)],
                    [table.load_axis_f[0], table.load_axis_f[1]],
                ),
                (
                    closer_load_anchor_keys(event, 1, 0),
                    [
                        (event, 18, 0),
                        (event, 18, 1),
                        (event, 19, 0),
                        (event, 19, 1),
                    ],
                    [1.1e-15, 1.6e-15],
                ),
            ];
            for (keys, pinned, loads_f) in variants {
                assert_eq!(keys, pinned);
                let mut rows = BTreeMap::new();
                for (place, key) in keys.iter().enumerate() {
                    let (side, node) = (place / 2, place % 2);
                    let id =
                        CaseId::try_new(table.event_id, CaseKind::Pilot, key.1, key.2).unwrap();
                    let case = Case::try_new(id.clone(), slews_s[side], loads_f[node]).unwrap();
                    rows.insert(*key, (case, row(id, side, node)));
                }
                let id = CaseId::try_new(table.event_id, CaseKind::Pilot, 1, 0).unwrap();
                let target = row(id.clone(), 0, 0);
                let case = Case::try_new(id, 28e-12, 1.2e-15).unwrap();

                let anchors = closer_anchors(&rows, keys).unwrap();
                assert_eq!(anchors.slews_s, slews_s);
                assert_eq!(anchors.loads_f, loads_f);
                // Every corner against its keyed source, and the expected blend
                // from those sources, so it cannot follow an assembly mistake.
                let [lower_lower, lower_upper, upper_lower, upper_upper] =
                    keys.map(|key| &rows[&key].1);
                assert_eq!(anchors.rows[0][0], *lower_lower);
                assert_eq!(anchors.rows[0][1], *lower_upper);
                assert_eq!(anchors.rows[1][0], *upper_lower);
                assert_eq!(anchors.rows[1][1], *upper_upper);
                let u = (case.slew_s() - slews_s[0]) / (slews_s[1] - slews_s[0]);
                let v = (case.load_f() - loads_f[0]) / (loads_f[1] - loads_f[0]);
                let (curve, endpoints) = super::super::blend_rows(
                    format,
                    table.event_id,
                    &[lower_lower, upper_lower, lower_upper, upper_upper],
                    &grid,
                    weights(u, v).unwrap(),
                    [slews_s[0], slews_s[1], slews_s[0], slews_s[1]],
                )
                .unwrap();
                let expected = quantile::activity_times(&curve, endpoints, &STUDY_SHARES)
                    .unwrap()
                    .0;
                let predicted = |anchors: CloserAnchors| {
                    closer_slew_table(format, &table, "test", (&case, &target), anchors).unwrap()
                        ["activity_c"]["prediction"]
                        .clone()
                };
                assert_eq!(predicted(anchors), json!(expected));

                // Each mistake moves the prediction away from the hand calculation.
                let named = || closer_anchors(&rows, keys).unwrap();
                let mut swapped_loads = named();
                swapped_loads.rows[0].swap(0, 1);
                swapped_loads.rows[1].swap(0, 1);
                let mut swapped_slews = named();
                swapped_slews.rows.swap(0, 1);
                let mut wrong_slews = named();
                wrong_slews.slews_s = [20e-12, 40e-12];
                let mut wrong_loads = named();
                wrong_loads.loads_f = [loads_f[0], 0.9 * loads_f[1]];
                for wrong in [swapped_loads, swapped_slews, wrong_slews, wrong_loads] {
                    assert_ne!(predicted(wrong), json!(expected), "event {event}");
                }

                // A row under another name and a missing anchor are refused.
                let mut renamed = rows.clone();
                renamed.get_mut(&keys[3]).unwrap().1 = rows[&keys[0]].1.clone();
                assert!(closer_anchors(&renamed, keys).is_err());
                let mut missing = rows.clone();
                missing.remove(&keys[2]);
                assert!(closer_anchors(&missing, keys).is_err());
            }
        }
    }

    /// A quiet prediction of an active reference fails with no scalar over its
    /// allowance, so the outcome and not `failed_checks` decides a failure.
    #[test]
    fn a_quiet_prediction_fails_with_no_failed_scalar_check() {
        use crate::cell_current::{Case, CaseId, CaseKind};
        // 0.475 uA and 0.525 uA for 40 ps: 0.019 and 0.021 fC either side of
        // the 0.02 fC noise floor.
        let table = pulse_table(0.475e-6, [0.0; 3]);
        let active = pulse_table(0.525e-6, [0.0; 3]);
        let id = CaseId::try_new(table.event_id, CaseKind::Pilot, 0, 0).unwrap();
        let mut row = table_row(&active, 0, 0).unwrap().clone();
        row.case_id = id.clone();
        let graded = interior_probe_table(
            super::super::UNEVEN_GRID_MODEL_FORMAT_VERSION,
            &table,
            "test",
            &[],
            &[(Case::try_new(id, 15e-12, 1.5e-15).unwrap(), row)],
            StudyBlend::Production,
        )
        .unwrap();
        assert_eq!(graded[0]["outcome"], "fail", "{}", graded[0]);
        assert_eq!(graded[0]["failed_checks"], json!([]));
    }

    #[test]
    fn hidden_node_check_finds_a_mark_blended_into_a_plateau() {
        // Lobe shares about 15%, 9% and 4%: t90 sits in the lobe only at the
        // first node, so the hidden middle node's mark is near the pulse's end.
        let table = plateau_table([23.5e-6, 13.2e-6, 5.6e-6]);
        let marks = row_marks(&table).unwrap();
        let check = hidden_node_check(
            super::super::FINE_GRID_MODEL_FORMAT_VERSION,
            &table,
            &marks,
            (1, 1, 1, 0),
            StudyBlend::Production,
        )
        .unwrap();
        assert_eq!(check["outcome"], "fail", "{check}");
        let failed = check["failed_checks"].as_array().unwrap();
        assert!(failed.contains(&json!("timing_t90_s")), "{check}");
        assert!(!failed.contains(&json!("timing_t10_s")), "{check}");
        assert!((check["weights"][0].as_f64().unwrap() - 0.5).abs() < 1e-12);
        let mark = &check["marks"][2];
        let value = |name: &str| mark[name].as_f64().unwrap();
        // The true mark is before the gap; the anchors straddle it and the
        // transported mark lands between them, inside the gap.
        assert!(value("target_s") < 45e-12, "{mark}");
        assert!(
            value("anchor_min_s") < 45e-12 && value("anchor_max_s") > 300e-12,
            "{mark}"
        );
        assert!(
            value("transport_s") > 45e-12 && value("transport_s") < 300e-12,
            "{mark}"
        );
        let error = check["comparison"]["timing"]["t90_s"]["error"]
            .as_f64()
            .unwrap();
        assert!((error - (value("prediction_s") - value("target_s")).abs()).abs() < 1e-15);
        // The hidden row reaches 90% near the pulse's end and the next point
        // of share lies across the gap.
        assert!(value("spread_s") > 200e-12, "{mark}");
        let reached = value("prediction_share_at_target");
        assert!(reached < 0.9, "{mark}");
    }

    #[test]
    fn hidden_node_check_reproduces_a_node_between_identical_rows() {
        let table = plateau_table([13.2e-6; 3]);
        let marks = row_marks(&table).unwrap();
        for span in [(1, 0), (0, 1), (1, 1)] {
            let check = hidden_node_check(
                super::super::FINE_GRID_MODEL_FORMAT_VERSION,
                &table,
                &marks,
                (1, 1, span.0, span.1),
                StudyBlend::Production,
            )
            .unwrap();
            assert_eq!(check["outcome"], "pass", "{check}");
        }
    }

    fn pilot_sample(slew_index: u8, load_index: u8, tail_a: f64, tau_s: f64) -> PilotSample {
        use crate::cell_current::{CaseId, CaseKind, EventId, Point};
        let grid: Vec<f64> = (0..=240).map(|k| -8e-9 + k as f64 * 0.1e-9).collect();
        let leakage = 2e-12;
        // A 100 uA, 0.2 ns pulse at the event and an optional decaying tail.
        let points = grid
            .iter()
            .map(|&t| {
                let pulse = if (0.0..0.2e-9).contains(&t) {
                    -100e-6
                } else {
                    0.0
                };
                let tail = if t >= 0.2e-9 {
                    tail_a * (-(t - 0.2e-9) / tau_s).exp()
                } else {
                    0.0
                };
                Point::try_new(t, leakage + pulse + tail).unwrap()
            })
            .collect();
        let curve = Curve::new(points).unwrap();
        let final_a = curve.points().last().unwrap().value();
        PilotSample {
            slew_index,
            load_index,
            slew_s: 10e-12 * 2f64.powf(slew_index as f64 / 2.0),
            load_f: 0.5e-15 * 2f64.powf(load_index as f64 / 2.0),
            row: super::super::TableRow {
                case_id: CaseId::try_new(
                    EventId::try_new(3).unwrap(),
                    CaseKind::Pilot,
                    slew_index,
                    load_index,
                )
                .unwrap(),
                raw_sha256: crate::cell_current::types::Sha256::try_new("0".repeat(64), "test")
                    .unwrap(),
                supply_current_a: curve,
                endpoints: Endpoints::try_new(leakage, final_a).unwrap(),
            },
            control: Curve::new(vec![
                Point::try_new(-8e-9, leakage).unwrap(),
                Point::try_new(16e-9, leakage).unwrap(),
            ])
            .unwrap(),
        }
    }

    #[test]
    fn pilot_ladders_use_linear_physical_weights_and_skip_missing_points() {
        let event = crate::cell_current::EventId::try_new(3).unwrap();
        let grid: Vec<f64> = (0..=240).map(|k| -8e-9 + k as f64 * 0.1e-9).collect();
        let mut samples: Vec<_> = (0..11).map(|k| pilot_sample(k, 0, 0.0, 1e-9)).collect();
        samples.extend(
            (1..13)
                .filter(|&k| k != 6)
                .map(|k| pilot_sample(0, k, 0.0, 1e-9)),
        );
        let rows = pilot_hide_one(
            super::super::FINE_GRID_MODEL_FORMAT_VERSION,
            event,
            "nand2",
            &grid,
            &samples,
        )
        .unwrap();
        // 9 + 7 slew checks and 11 + 9 load checks.
        assert_eq!(rows.len(), 36);
        for row in &rows {
            let skipped = row["axis"] == "load"
                && [
                    row["target_index"].as_u64(),
                    row["anchor_indices"][0].as_u64(),
                    row["anchor_indices"][1].as_u64(),
                ]
                .contains(&Some(6));
            if skipped {
                assert_eq!(row["outcome"], "skipped");
                continue;
            }
            // Identical anchors reproduce the target exactly.
            assert_eq!(row["outcome"], "pass", "{row}");
            let expected = if row["span_steps"] == 1 {
                2f64.sqrt() - 1.0
            } else {
                1.0 / 3.0
            };
            assert!((row["upper_weight"].as_f64().unwrap() - expected).abs() < 1e-12);
        }
        // Three checks per span use load step 6 as target or anchor.
        assert_eq!(rows.iter().filter(|r| r["outcome"] == "skipped").count(), 6);
        let summary = summarize_pilot(&rows, &[]);
        assert_eq!(summary["hide_one"]["all load span 1"]["skipped"], 3);
    }

    #[test]
    fn pilot_settling_finds_the_last_crossing_and_flags_unsettled_tails() {
        let event = crate::cell_current::EventId::try_new(3).unwrap();
        let samples = [
            pilot_sample(0, 0, 0.0, 1e-9),
            // 10 nA decaying with 1 ns: inside 0.1 nA after about 4.8 ns.
            pilot_sample(0, 13, 10e-9, 1e-9),
            // 10 nA decaying with 4 ns: still about 0.2 nA at +16 ns.
            pilot_sample(0, 14, 10e-9, 4e-9),
        ];
        let rows = pilot_settling(event, "nand2", &samples).unwrap();
        assert_eq!(rows[0]["state"], "settled_by_8ns");
        assert_eq!(rows[1]["state"], "settled_by_8ns");
        let settled = rows[1]["settled_s"].as_f64().unwrap();
        assert!((4.5e-9..5.1e-9).contains(&settled), "{settled}");
        assert_eq!(rows[2]["state"], "unresolved");
        assert!(rows[2]["settled_s"].is_null());
        // Measured against the matched control, not the sample's own late value.
        let residuals = rows[2]["residual_a"].as_array().unwrap();
        assert!(residuals.last().unwrap().as_f64().unwrap() > 0.1e-9);
        assert_eq!(
            rows[2]["times_s"].as_array().unwrap().len(),
            residuals.len()
        );
        assert!(rows[2]["event_drift_last_ns_a"].as_f64().unwrap() > 0.0);
        assert_eq!(rows[2]["control_drift_last_ns_a"], 0.0);
    }

    #[test]
    fn log_weighting_measures_position_in_log_coordinates() {
        let axis = [1.0, 10.0, 100.0, 1000.0];
        assert_eq!(Weighting::Index.fraction(&axis, 1, 1), 0.5);
        assert!((Weighting::Log.fraction(&axis, 1, 1) - 0.5).abs() < 1e-12);
        let linear = [10.0, 258.0, 507.0];
        let log = Weighting::Log.fraction(&linear, 1, 1);
        assert!((log - (25.8f64.ln() / 50.7f64.ln())).abs() < 1e-12 && log > 0.8);
        assert_eq!(Weighting::Log.fraction(&linear, 1, 0), 0.0);
        assert_eq!(region((1, 3, 1, 0), 7), "outer");
        assert_eq!(region((3, 5, 0, 1), 7), "outer");
        assert_eq!(region((3, 3, 1, 1), 7), "inner");
        assert_eq!(region((1, 3, 0, 0), 7), "inner");
    }
}
