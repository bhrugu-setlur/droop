//! Activity-quantile blending for fine-grid and uneven-grid models (formats 3
//! to 7; format 7 uses `Variant::AlignedRuns`, below).
//!
//! Each surrounding row is described by where its activity happens rather than
//! by its value at each instant. For row k, excess current is
//! `e_k(t) = I_k(t) - B_k(t)`, where the step baseline `B_k` is the initial
//! endpoint before t = 0 and the final endpoint from t = 0. Activity
//! `A_k(t)` integrates `|e_k|`, and signed charge `S_k(t)` integrates `e_k`.
//! At each activity fraction f the blend averages the time at which each row
//! reaches `f * A_k` and the signed charge it has delivered by then. The
//! predicted signed charge curve is differentiated into piecewise-constant
//! excess current and added to the linearly blended step baseline.
//!
//! Consequences relied on by callers and tests:
//! - Total signed charge, and therefore energy, equals the pointwise blend.
//! - A pulse family that only shifts in time and scales in charge is
//!   reproduced exactly at its interpolated time, including sharp edges.
//! - Interior intervals where a row carries no activity become explicit
//!   quiet intervals in time rather than being smeared across the gap.
//! - A row with no activity contributes its (zero) charge but no timing; a
//!   nearly quiet row's timing influence fades linearly below
//!   `QUIET_TIMING_FRACTION` of the largest surrounding activity.
//! - Opposite-sign rows keep their signed charge, so they can cancel. Format 7
//!   aligns rows whose sign runs match first, so their runs do not cancel.

use super::super::types::validate_finite;
use super::super::{Curve, Endpoints, Error, Point, Result};

/// Uniform fraction knots per prediction, in addition to each row's quiet
/// interval boundaries. Each blended step carries at most 1/4096 of the
/// timing-weighted activity.
pub(super) const QUANTILE_FRACTIONS: usize = 4096;

/// Rows below this share of the largest surrounding activity lose timing
/// influence in proportion. Neighbouring calibration rows are expected to
/// differ far less; the rule exists so that numerical noise in an almost idle
/// row cannot place the blended activity at arbitrary times.
pub(super) const QUIET_TIMING_FRACTION: f64 = 0.01;

/// One interval on which excess current is linear and does not change sign.
#[derive(Debug, Clone, Copy)]
struct Piece {
    t0: f64,
    t1: f64,
    abs0: f64,
    abs1: f64,
    sign: f64,
    activity0: f64,
    area: f64,
    signed0: f64,
}

#[derive(Debug)]
struct Activity {
    pieces: Vec<Piece>,
    total: f64,
    /// Activity levels of interior intervals with no activity and positive width.
    plateaus: Vec<f64>,
}

impl Activity {
    fn new(curve: &Curve, endpoints: Endpoints) -> Result<Self> {
        let mut pieces: Vec<Piece> = Vec::with_capacity(curve.points().len() * 2);
        let mut activity = 0.0;
        let mut signed = 0.0;
        let mut push = |t0: f64, t1: f64, e0: f64, e1: f64| -> Result<()> {
            if t1 <= t0 {
                return Ok(());
            }
            let sum = e0 + e1;
            let sign = if sum > 0.0 {
                1.0
            } else if sum < 0.0 {
                -1.0
            } else {
                0.0
            };
            let area = if sign == 0.0 {
                0.0
            } else {
                0.5 * (e0.abs() + e1.abs()) * (t1 - t0)
            };
            validate_finite(area, "quantile piece activity")?;
            pieces.push(Piece {
                t0,
                t1,
                abs0: e0.abs(),
                abs1: e1.abs(),
                sign,
                activity0: activity,
                area,
                signed0: signed,
            });
            activity += area;
            signed += sign * area;
            validate_finite(activity, "quantile cumulative activity")?;
            validate_finite(signed, "quantile cumulative signed charge")
        };
        let baseline = |t0: f64| {
            if t0 < 0.0 {
                endpoints.initial_a()
            } else {
                endpoints.final_a()
            }
        };
        for pair in curve.points().windows(2) {
            let (start, end) = (pair[0], pair[1]);
            // Equal times are a one-sided jump and carry no charge.
            if end.t_s() <= start.t_s() {
                continue;
            }
            let mut spans = vec![(start.t_s(), start.value(), end.t_s(), end.value())];
            if start.t_s() < 0.0 && 0.0 < end.t_s() {
                let at_zero = start.value()
                    + (end.value() - start.value()) * (0.0 - start.t_s())
                        / (end.t_s() - start.t_s());
                spans = vec![
                    (start.t_s(), start.value(), 0.0, at_zero),
                    (0.0, at_zero, end.t_s(), end.value()),
                ];
            }
            for (t0, i0, t1, i1) in spans {
                let base = baseline(t0);
                let (e0, e1) = (i0 - base, i1 - base);
                if e0 * e1 < 0.0 {
                    let crossing = t0 + (t1 - t0) * e0 / (e0 - e1);
                    if t0 < crossing && crossing < t1 {
                        push(t0, crossing, e0, 0.0)?;
                        push(crossing, t1, 0.0, e1)?;
                        continue;
                    }
                }
                push(t0, t1, e0, e1)?;
            }
        }
        if pieces.is_empty() {
            return Err(Error::numeric(
                "quantile row has no positive-width interval",
            ));
        }
        let mut plateaus = Vec::new();
        let mut index = 0;
        while index < pieces.len() {
            if pieces[index].area != 0.0 {
                index += 1;
                continue;
            }
            let level = pieces[index].activity0;
            while index < pieces.len() && pieces[index].area == 0.0 {
                index += 1;
            }
            if level > 0.0 && level < activity {
                plateaus.push(level);
            }
        }
        Ok(Self {
            pieces,
            total: activity,
            plateaus,
        })
    }

    fn start(&self) -> f64 {
        self.pieces[0].t0
    }

    fn end(&self) -> f64 {
        self.pieces[self.pieces.len() - 1].t1
    }
}

/// Offset x in [0, t1 - t0] where the piece's activity integral reaches r.
fn solve(piece: &Piece, r: f64) -> f64 {
    let width = piece.t1 - piece.t0;
    if piece.area <= 0.0 || r <= 0.0 {
        return 0.0;
    }
    if r >= piece.area {
        return width;
    }
    let (p, q) = (piece.abs0, piece.abs1);
    let x = if p == q {
        r / p
    } else {
        // p x + (q - p) x^2 / (2 width) = r, in the cancellation-free form.
        let discriminant = (p * p + 2.0 * (q - p) * r / width).max(0.0);
        2.0 * r / (p + discriminant.sqrt())
    };
    x.clamp(0.0, width)
}

/// Forward-only queries for increasing activity levels.
struct Cursor<'a> {
    activity: &'a Activity,
    first: usize,
    last: usize,
}

impl<'a> Cursor<'a> {
    fn new(activity: &'a Activity) -> Self {
        Self {
            activity,
            first: 0,
            last: 0,
        }
    }

    /// Earliest time with cumulative activity at least `level`, and the signed
    /// charge delivered by then. Like `last_at_or_below`, it treats levels within
    /// rounding of a piece end as reaching that end, so a level rounded just above
    /// an idle interval still starts that interval instead of skipping it.
    fn first_reaching(&mut self, level: f64) -> (f64, f64) {
        let pieces = &self.activity.pieces;
        let tolerance = 4.0 * f64::EPSILON * self.activity.total;
        while self.first + 1 < pieces.len()
            && pieces[self.first].activity0 + pieces[self.first].area < level - tolerance
        {
            self.first += 1;
        }
        let piece = &pieces[self.first];
        let r = (level - piece.activity0).clamp(0.0, piece.area);
        (piece.t0 + solve(piece, r), piece.signed0 + piece.sign * r)
    }

    /// Latest time with cumulative activity at most `level`. Levels within
    /// rounding of an idle interval's level (for example a fraction computed
    /// as level / total and scaled back) reach the end of that interval.
    fn last_at_or_below(&mut self, level: f64) -> f64 {
        let pieces = &self.activity.pieces;
        let tolerance = 4.0 * f64::EPSILON * self.activity.total;
        while self.last + 1 < pieces.len() && pieces[self.last + 1].activity0 <= level + tolerance {
            self.last += 1;
        }
        let piece = &pieces[self.last];
        if piece.area == 0.0 {
            return piece.t1;
        }
        piece.t0 + solve(piece, (level - piece.activity0).clamp(0.0, piece.area))
    }
}

/// Total activity of one curve about its step baseline and the first times at
/// which it reaches each activity fraction; `None` for an idle curve.
#[cfg(test)]
pub(super) fn activity_times(
    curve: &Curve,
    endpoints: Endpoints,
    fractions: &[f64],
) -> Result<(f64, Option<Vec<f64>>)> {
    let activity = Activity::new(curve, endpoints)?;
    if activity.total == 0.0 {
        return Ok((0.0, None));
    }
    let mut cursor = Cursor::new(&activity);
    let times = fractions
        .iter()
        .map(|fraction| cursor.first_reaching(fraction * activity.total).0)
        .collect();
    Ok((activity.total, Some(times)))
}

/// Share of a curve's activity reached by each time; `None` for an idle curve.
#[cfg(test)]
pub(super) fn activity_shares(
    curve: &Curve,
    endpoints: Endpoints,
    times: &[f64],
) -> Result<Option<Vec<f64>>> {
    let activity = Activity::new(curve, endpoints)?;
    if activity.total == 0.0 {
        return Ok(None);
    }
    let last = activity.pieces.len() - 1;
    Ok(Some(
        times
            .iter()
            .map(|&t| {
                let index = activity.pieces.partition_point(|p| p.t1 <= t).min(last);
                let piece = &activity.pieces[index];
                let width = piece.t1 - piece.t0;
                let x = (t - piece.t0).clamp(0.0, width);
                let reached = if piece.area == 0.0 {
                    0.0
                } else {
                    piece.abs0 * x + (piece.abs1 - piece.abs0) * x * x / (2.0 * width)
                };
                (piece.activity0 + reached) / activity.total
            })
            .collect(),
    ))
}

/// A row with only the excess of one sign kept, split at baseline crossings.
#[cfg(test)]
fn excess_of_sign(curve: &Curve, endpoints: Endpoints, sign: f64) -> Result<Curve> {
    let activity = Activity::new(curve, endpoints)?;
    let mut points: Vec<Point> = Vec::with_capacity(activity.pieces.len() * 2);
    for piece in &activity.pieces {
        let base = if piece.t0 < 0.0 {
            endpoints.initial_a()
        } else {
            endpoints.final_a()
        };
        let (start, end) = if piece.sign == sign {
            (base + sign * piece.abs0, base + sign * piece.abs1)
        } else {
            (base, base)
        };
        let continues = points
            .last()
            .is_some_and(|point| point.t_s() == piece.t0 && point.value() == start);
        if !continues {
            points.push(Point::try_new(piece.t0, start)?);
        }
        points.push(Point::try_new(piece.t1, end)?);
    }
    Curve::with_jumps(points)
}

/// Timing study prototype: blend the rows' positive and negative excess
/// separately and add them, so opposite signs at one activity fraction cannot
/// cancel. No model uses it (`docs/development/uneven-grid-timing-study.md`).
#[cfg(test)]
pub(super) fn blend_by_sign(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    let family = |sign: f64| -> Result<(Curve, Endpoints)> {
        let curves = rows
            .iter()
            .map(|(curve, endpoints)| excess_of_sign(curve, *endpoints, sign))
            .collect::<Result<Vec<_>>>()?;
        blend(
            [
                (&curves[0], rows[0].1),
                (&curves[1], rows[1].1),
                (&curves[2], rows[2].1),
                (&curves[3], rows[3].1),
            ],
            weights,
        )
    };
    let (positive, endpoints) = family(1.0)?;
    let (negative, _) = family(-1.0)?;
    let mut times = positive
        .points()
        .iter()
        .chain(negative.points())
        .map(|point| point.t_s())
        .collect::<Vec<_>>();
    times.sort_by(f64::total_cmp);
    times.dedup();
    // Both curves are constant between these times, and `value_at` reads the
    // interval to the right of a time.
    let mut points: Vec<Point> = Vec::with_capacity(times.len() * 2);
    for pair in times.windows(2) {
        let base = if pair[0] < 0.0 {
            endpoints.initial_a()
        } else {
            endpoints.final_a()
        };
        let value = positive.value_at(pair[0])? + negative.value_at(pair[0])? - base;
        let continues = points
            .last()
            .is_some_and(|point| point.t_s() == pair[0] && point.value() == value);
        if !continues {
            points.push(Point::try_new(pair[0], value)?);
        }
        points.push(Point::try_new(pair[1], value)?);
    }
    Ok((Curve::with_jumps(points)?, endpoints))
}

/// Blend up to four rows with bilinear weights. Rows with zero weight are
/// ignored except that all rows set the quiet-timing reference activity, so
/// the rule does not depend on the query position inside one grid cell.
pub(super) fn blend(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_fractions::<QUANTILE_FRACTIONS>(rows, weights)
}

/// Internal fraction budget for the phase prototype. The production entry
/// point above retains its exact4096-step rule and operation order.
pub(super) fn blend_fractions<const FRACTIONS: usize>(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_fractions_with::<FRACTIONS>(rows, weights, Variant::Production)
}

/// Which blend `blend_fractions_with` builds. `Production` is formats 3 to 6's
/// blend and `AlignedRuns` format 7's; `Split` and `Aligned` are test-only
/// candidates in `docs/development/uneven-grid-refined-miss-fix.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Variant {
    Production,
    /// Each step keeps the rows' weighted activity (`staircase_split`).
    Split,
    /// Rows' activity fractions are warped so their major lobes end together
    /// (`lobe_warps`) before pairing. Test-only (`blend_aligned`).
    #[cfg_attr(not(test), allow(dead_code))]
    Aligned,
    /// Format 7: rows are paired at aligned fractions only when every active
    /// row has the same kept sign runs (`consistent_lobes`).
    AlignedRuns,
}

/// Test-only candidate (`docs/development/uneven-grid-refined-miss-fix.md`):
/// the production blend, except that each step carries the rows' weighted
/// activity as well as their weighted signed charge, so rows of opposite sign
/// no longer cancel inside a step. No model uses it.
#[cfg(test)]
pub(super) fn blend_split(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_fractions_with::<QUANTILE_FRACTIONS>(rows, weights, Variant::Split)
}

/// Test-only candidate: the production blend with lobe-aligned fractions
/// (`lobe_warps`). No model uses it.
#[cfg(test)]
pub(super) fn blend_aligned(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_fractions_with::<QUANTILE_FRACTIONS>(rows, weights, Variant::Aligned)
}

/// The run-consistent lobe-aligned blend (`consistent_lobes`), model format 7
/// (`docs/development/uneven-grid-refined-miss-fix.md`).
pub(super) fn blend_aligned_runs(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_fractions_with::<QUANTILE_FRACTIONS>(rows, weights, Variant::AlignedRuns)
}

/// `Variant::Production` is the production blend, unchanged. `Split` builds
/// the curve with `staircase_split` from the same knots and their weighted
/// activity. `Aligned` and `AlignedRuns` pair rows at lobe-aligned fractions
/// (`lobe_warps`); when the rows' lobes do not match, each runs the production
/// code path unchanged.
pub(super) fn blend_fractions_with<const FRACTIONS: usize>(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    variant: Variant,
) -> Result<(Curve, Endpoints)> {
    let split = variant == Variant::Split;
    if FRACTIONS == 0 || FRACTIONS > QUANTILE_FRACTIONS {
        return Err(Error::case("invalid quantile fraction budget"));
    }
    let mut initial_a = 0.0;
    let mut final_a = 0.0;
    for ((_, endpoints), weight) in rows.iter().zip(weights) {
        initial_a += weight * endpoints.initial_a();
        final_a += weight * endpoints.final_a();
    }
    validate_finite(initial_a, "quantile blended initial endpoint")?;
    validate_finite(final_a, "quantile blended final endpoint")?;
    let endpoints = Endpoints::try_new(initial_a, final_a)?;

    let activities = rows
        .iter()
        .map(|(curve, row_endpoints)| Activity::new(curve, *row_endpoints))
        .collect::<Result<Vec<_>>>()?;
    let (start, end) = (activities[0].start(), activities[0].end());
    if activities
        .iter()
        .any(|activity| activity.start() != start || activity.end() != end)
    {
        return Err(Error::case(
            "quantile rows must cover the same event window",
        ));
    }
    let largest = activities
        .iter()
        .map(|activity| activity.total)
        .fold(0.0, f64::max);
    let mut timing = [0.0; 4];
    if largest > 0.0 {
        for (index, activity) in activities.iter().enumerate() {
            timing[index] =
                weights[index] * (activity.total / (QUIET_TIMING_FRACTION * largest)).min(1.0);
        }
    }
    let timing_sum: f64 = timing.iter().sum();
    if timing_sum <= 0.0 {
        return Ok((baseline_curve(start, end, endpoints)?, endpoints));
    }
    for value in &mut timing {
        *value /= timing_sum;
    }

    let warps = match variant {
        Variant::Aligned => lobe_warps(&activities, weights, &timing, false),
        Variant::AlignedRuns => lobe_warps(&activities, weights, &timing, true),
        Variant::Production | Variant::Split => None,
    };
    let mut fractions = (0..=FRACTIONS)
        .map(|index| index as f64 / FRACTIONS as f64)
        .collect::<Vec<_>>();
    // With warps, each plateau keeps its exact level at its common fraction.
    let mut exact: Vec<(f64, usize, f64)> = Vec::new();
    for (row, (activity, weight)) in activities.iter().zip(timing).enumerate() {
        if weight > 0.0 {
            match &warps {
                None => {
                    fractions.extend(activity.plateaus.iter().map(|level| level / activity.total))
                }
                Some(warps) => {
                    for level in &activity.plateaus {
                        let common = warps[row].common(level / activity.total);
                        fractions.push(common);
                        exact.push((common, row, *level));
                    }
                }
            }
        }
    }
    fractions.sort_by(f64::total_cmp);
    fractions.dedup();
    exact.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next_exact = 0;

    let mut cursors = activities.iter().map(Cursor::new).collect::<Vec<_>>();
    let mut knots: Vec<(f64, f64)> = Vec::with_capacity(fractions.len() + 16);
    // Weighted activity at each knot, kept only for the split candidate: each
    // row has reached `fraction` of its own activity there.
    let mut knot_activity: Vec<f64> = Vec::new();
    let mean_activity: f64 = activities
        .iter()
        .zip(weights)
        .map(|(activity, weight)| weight * activity.total)
        .sum();
    let last_index = fractions.len() - 1;
    for (index, fraction) in fractions.iter().enumerate() {
        let (mut first_time, mut last_time, mut charge) = (0.0, 0.0, 0.0);
        while next_exact < exact.len() && exact[next_exact].0 < *fraction {
            next_exact += 1;
        }
        for (row, cursor) in cursors.iter_mut().enumerate() {
            if weights[row] == 0.0 || activities[row].total == 0.0 {
                continue;
            }
            let level = match &warps {
                None => fraction * activities[row].total,
                Some(warps) => exact[next_exact..]
                    .iter()
                    .take_while(|entry| entry.0 == *fraction)
                    .find(|entry| entry.1 == row)
                    .map(|entry| entry.2)
                    .unwrap_or_else(|| warps[row].own(*fraction) * activities[row].total),
            };
            let (time, signed) = cursor.first_reaching(level);
            let latest = cursor.last_at_or_below(level);
            first_time += timing[row] * time;
            last_time += timing[row] * latest;
            charge += weights[row] * signed;
        }
        validate_finite(first_time, "quantile blended time")?;
        validate_finite(last_time, "quantile blended time")?;
        validate_finite(charge, "quantile blended charge")?;
        if index == 0 {
            knots.push((last_time, charge));
        } else if index == last_index {
            knots.push((first_time, charge));
        } else {
            knots.push((first_time, charge));
            if last_time > first_time {
                knots.push((last_time, charge));
            }
        }
        if split {
            knot_activity.resize(knots.len(), fraction * mean_activity);
        }
    }
    if split {
        return staircase_split(start, end, &knots, &knot_activity, endpoints);
    }
    staircase(start, end, &knots, endpoints)
}

/// Thresholds tried in order for the lobe-aligned candidate: the finest at
/// which every active row has the same major-lobe sign sequence is used.
const LOBE_THRESHOLDS: [f64; 5] = [0.002, 0.005, 0.01, 0.02, 0.05];

/// A piecewise-linear map between a row's own activity fractions and the
/// common fractions at which its major lobes end. Both lists start at 0, end
/// at 1 and increase strictly.
#[derive(Debug, Clone)]
struct LobeWarp {
    own: Vec<f64>,
    common: Vec<f64>,
}

impl LobeWarp {
    fn identity() -> Self {
        Self {
            own: vec![0.0, 1.0],
            common: vec![0.0, 1.0],
        }
    }

    /// The row's own fraction at common fraction `g`.
    fn own(&self, g: f64) -> f64 {
        piecewise(&self.common, &self.own, g)
    }

    /// The common fraction at the row's own fraction `f`.
    fn common(&self, f: f64) -> f64 {
        piecewise(&self.own, &self.common, f)
    }
}

fn piecewise(from: &[f64], to: &[f64], x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let j = from
        .partition_point(|value| *value <= x)
        .saturating_sub(1)
        .min(from.len() - 2);
    let (a, b, c, d) = (from[j], from[j + 1], to[j], to[j + 1]);
    (c + (x - a) * (d - c) / (b - a)).clamp(c, d)
}

/// A row's major lobes at threshold `theta`, as (sign, end fraction). Sign
/// runs are maximal runs of same-signed pieces with activity; a run below
/// `theta` of the row's activity joins the lobe before it (or the first lobe).
fn major_lobes(activity: &Activity, theta: f64) -> Vec<(f64, f64)> {
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for piece in &activity.pieces {
        if piece.area == 0.0 {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.0 == piece.sign => run.1 += piece.area,
            _ => runs.push((piece.sign, piece.area)),
        }
    }
    let mut lobes: Vec<(f64, f64)> = Vec::new();
    let mut pending = 0.0;
    for (sign, area) in runs {
        if area / activity.total >= theta {
            match lobes.last_mut() {
                Some(lobe) if lobe.0 == sign => lobe.1 += area + pending,
                _ => lobes.push((sign, area + pending)),
            }
            pending = 0.0;
        } else if let Some(lobe) = lobes.last_mut() {
            lobe.1 += area;
        } else {
            pending += area;
        }
    }
    let mut reached = 0.0;
    for lobe in &mut lobes {
        reached += lobe.1;
        lobe.1 = reached / activity.total;
    }
    if let Some(lobe) = lobes.last_mut() {
        lobe.1 = 1.0;
    }
    lobes
}

/// A row's sign runs at or above `floor` of its activity, as (sign, area). A
/// smaller run joins the kept run before it (leading ones join the first kept
/// run), and adjacent same-signed kept runs merge.
fn kept_runs(activity: &Activity, floor: f64) -> Vec<(f64, f64)> {
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for piece in &activity.pieces {
        if piece.area == 0.0 {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.0 == piece.sign => run.1 += piece.area,
            _ => runs.push((piece.sign, piece.area)),
        }
    }
    let mut kept: Vec<(f64, f64)> = Vec::new();
    let mut pending = 0.0;
    for (sign, area) in runs {
        if area / activity.total >= floor {
            match kept.last_mut() {
                Some(run) if run.0 == sign => run.1 += area + pending,
                _ => kept.push((sign, area + pending)),
            }
            pending = 0.0;
        } else if let Some(run) = kept.last_mut() {
            run.1 += area;
        } else {
            pending += area;
        }
    }
    kept
}

/// Format 7's floor: a sign run below this share of its row's activity joins
/// the run before it (`kept_runs`).
const ALIGNED_RUN_FLOOR: f64 = 0.002;

/// Format 7's lobes (Claude Fable 5.1, round 2): each active row's sign runs
/// kept at `ALIGNED_RUN_FLOOR`. When every active row has the same sign pattern
/// of at least two kept runs, each kept run is a lobe, as (sign, end fraction)
/// with the last end exactly 1; otherwise `None`. Fable's spec also tried the
/// coarser thresholds of `LOBE_THRESHOLDS`, but every kept run is at least the
/// floor, so the floor always decided and they are left out (independent
/// review r1, P2).
fn consistent_lobes(activities: &[Activity], active: &[usize]) -> Option<Vec<Vec<(f64, f64)>>> {
    let kept: Vec<Vec<(f64, f64)>> = active
        .iter()
        .map(|&row| kept_runs(&activities[row], ALIGNED_RUN_FLOOR))
        .collect();
    let pattern = |runs: &[(f64, f64)]| runs.iter().map(|run| run.0).collect::<Vec<_>>();
    if kept[0].len() < 2 || kept.iter().any(|runs| pattern(runs) != pattern(&kept[0])) {
        return None;
    }
    Some(
        active
            .iter()
            .zip(kept)
            .map(|(&row, runs)| {
                let total = activities[row].total;
                let mut reached = 0.0;
                let mut lobes: Vec<(f64, f64)> = runs
                    .into_iter()
                    .map(|(sign, area)| {
                        reached += area;
                        (sign, reached / total)
                    })
                    .collect();
                if let Some(lobe) = lobes.last_mut() {
                    lobe.1 = 1.0;
                }
                lobes
            })
            .collect(),
    )
}

/// Warps for the lobe-aligned blends. Candidate A: at the finest threshold
/// where every active row (positive weight and activity) has the same
/// major-lobe sign sequence of at least two lobes. Format 7 (`consistent`):
/// `consistent_lobes`. Each lobe end moves to the timing-weighted mean of the
/// rows' end fractions. `None` (the production blend) when the lobes do not
/// match or fewer than two rows are active.
fn lobe_warps(
    activities: &[Activity],
    weights: [f64; 4],
    timing: &[f64; 4],
    consistent: bool,
) -> Option<Vec<LobeWarp>> {
    let active: Vec<usize> = (0..4)
        .filter(|&row| weights[row] > 0.0 && activities[row].total > 0.0)
        .collect();
    if active.len() < 2 {
        return None;
    }
    let signs = |lobes: &[(f64, f64)]| lobes.iter().map(|lobe| lobe.0).collect::<Vec<_>>();
    let chosen = if consistent {
        consistent_lobes(activities, &active)
    } else {
        LOBE_THRESHOLDS.iter().find_map(|&theta| {
            let lobes: Vec<Vec<(f64, f64)>> = active
                .iter()
                .map(|&row| major_lobes(&activities[row], theta))
                .collect();
            (lobes[0].len() >= 2 && lobes.iter().all(|row| signs(row) == signs(&lobes[0])))
                .then_some(lobes)
        })
    };
    if let Some(lobes) = chosen {
        let count = lobes[0].len();
        let mut common = vec![0.0; count + 1];
        for (j, value) in common.iter_mut().enumerate().take(count).skip(1) {
            *value = active
                .iter()
                .zip(&lobes)
                .map(|(&row, row_lobes)| timing[row] * row_lobes[j - 1].1)
                .sum();
        }
        common[count] = 1.0;
        let mut warps = vec![LobeWarp::identity(); 4];
        for (&row, row_lobes) in active.iter().zip(&lobes) {
            let mut own = vec![0.0];
            own.extend(row_lobes.iter().map(|lobe| lobe.1));
            warps[row] = LobeWarp {
                own,
                common: common.clone(),
            };
        }
        return Some(warps);
    }
    None
}

/// The split candidate's staircase. Between two knots the blend delivers
/// signed charge dS and activity dA >= |dS|. Production puts dS on one step,
/// so its activity there is only |dS|. Here the step carries (dA + dS) / 2 of
/// positive and (dA - dS) / 2 of negative excess at the same magnitude, in two
/// parts, so both signed charge and activity are kept. The part with the
/// previous step's sign comes first. Zero-width steps pass their charge and
/// activity to the next step, as in `staircase`.
#[cfg(test)]
fn staircase_split(
    start: f64,
    end: f64,
    knots: &[(f64, f64)],
    activity: &[f64],
    endpoints: Endpoints,
) -> Result<(Curve, Endpoints)> {
    if activity.len() != knots.len() {
        return Err(Error::numeric(
            "split staircase needs one activity per knot",
        ));
    }
    // (t0, t1, signed charge, activity) per positive-width step.
    let mut steps: Vec<(f64, f64, f64, f64)> = Vec::with_capacity(knots.len() + 4);
    let mut time = start;
    let first = knots[0].0.clamp(start, end);
    if first > time {
        steps.push((time, first, 0.0, 0.0));
        time = first;
    }
    let (mut charge, mut reached) = (knots[0].1, activity[0]);
    let (mut pending_charge, mut pending_activity) = (0.0, 0.0);
    let mut last_step = None;
    for (&(knot_time, knot_charge), &knot_activity) in knots[1..].iter().zip(&activity[1..]) {
        let knot_time = knot_time.clamp(time, end);
        pending_charge += knot_charge - charge;
        pending_activity += knot_activity - reached;
        charge = knot_charge;
        reached = knot_activity;
        if knot_time > time {
            last_step = Some(steps.len());
            steps.push((time, knot_time, pending_charge, pending_activity));
            pending_charge = 0.0;
            pending_activity = 0.0;
            time = knot_time;
        }
    }
    if pending_charge != 0.0 || pending_activity != 0.0 {
        let index = last_step.ok_or_else(|| {
            Error::numeric("quantile blend has signed charge but no positive-width step")
        })?;
        steps[index].2 += pending_charge;
        steps[index].3 += pending_activity;
    }
    if end > time {
        steps.push((time, end, 0.0, 0.0));
    }

    let mut segments: Vec<(f64, f64, f64)> = Vec::with_capacity(steps.len() * 2);
    let mut previous_sign = 1.0;
    for (t0, t1, signed, active) in steps {
        let width = t1 - t0;
        let active = active.max(signed.abs());
        let positive = 0.5 * (active + signed);
        let negative = 0.5 * (active - signed);
        if positive <= 0.0 || negative <= 0.0 {
            if signed != 0.0 {
                previous_sign = signed.signum();
            }
            segments.push((t0, t1, signed / width));
            continue;
        }
        let magnitude = active / width;
        let (first_sign, first_charge) = if previous_sign > 0.0 {
            (1.0, positive)
        } else {
            (-1.0, negative)
        };
        let middle = t0 + width * first_charge / active;
        if !(t0 < middle && middle < t1) {
            segments.push((t0, t1, signed / width));
            continue;
        }
        segments.push((t0, middle, first_sign * magnitude));
        segments.push((middle, t1, -first_sign * magnitude));
        previous_sign = -first_sign;
    }

    let mut points: Vec<Point> = Vec::with_capacity(segments.len() * 2 + 4);
    for (t0, t1, excess) in segments {
        let spans = if t0 < 0.0 && 0.0 < t1 {
            vec![(t0, 0.0), (0.0, t1)]
        } else {
            vec![(t0, t1)]
        };
        for (s0, s1) in spans {
            let base = if s0 < 0.0 {
                endpoints.initial_a()
            } else {
                endpoints.final_a()
            };
            let value = base + excess;
            validate_finite(value, "quantile predicted current")?;
            let continues = points
                .last()
                .is_some_and(|point| point.t_s() == s0 && point.value() == value);
            if !continues {
                points.push(Point::try_new(s0, value)?);
            }
            points.push(Point::try_new(s1, value)?);
        }
    }
    Ok((Curve::with_jumps(points)?, endpoints))
}

#[cfg(not(test))]
fn staircase_split(
    _: f64,
    _: f64,
    _: &[(f64, f64)],
    _: &[f64],
    _: Endpoints,
) -> Result<(Curve, Endpoints)> {
    Err(Error::case("the split blend is a test-only candidate"))
}

/// Convert blended (time, signed charge) knots into a one-sided current curve.
/// Zero-width steps, which can only arise from rounding, pass their charge to
/// the next positive-width step so total signed charge is kept.
fn staircase(
    start: f64,
    end: f64,
    knots: &[(f64, f64)],
    endpoints: Endpoints,
) -> Result<(Curve, Endpoints)> {
    let mut segments: Vec<(f64, f64, f64)> = Vec::with_capacity(knots.len() + 4);
    let mut time = start;
    let first = knots[0].0.clamp(start, end);
    if first > time {
        segments.push((time, first, 0.0));
        time = first;
    }
    let mut charge = knots[0].1;
    let mut pending = 0.0;
    let mut last_step = None;
    for &(knot_time, knot_charge) in &knots[1..] {
        let knot_time = knot_time.clamp(time, end);
        pending += knot_charge - charge;
        charge = knot_charge;
        if knot_time > time {
            last_step = Some(segments.len());
            segments.push((time, knot_time, pending / (knot_time - time)));
            pending = 0.0;
            time = knot_time;
        }
    }
    if pending != 0.0 {
        let index = last_step.ok_or_else(|| {
            Error::numeric("quantile blend has signed charge but no positive-width step")
        })?;
        let (t0, t1, excess) = segments[index];
        segments[index] = (t0, t1, excess + pending / (t1 - t0));
    }
    if end > time {
        segments.push((time, end, 0.0));
    }

    let mut points: Vec<Point> = Vec::with_capacity(segments.len() * 2 + 4);
    for (t0, t1, excess) in segments {
        let spans = if t0 < 0.0 && 0.0 < t1 {
            vec![(t0, 0.0), (0.0, t1)]
        } else {
            vec![(t0, t1)]
        };
        for (s0, s1) in spans {
            let base = if s0 < 0.0 {
                endpoints.initial_a()
            } else {
                endpoints.final_a()
            };
            let value = base + excess;
            validate_finite(value, "quantile predicted current")?;
            let continues = points
                .last()
                .is_some_and(|point| point.t_s() == s0 && point.value() == value);
            if !continues {
                points.push(Point::try_new(s0, value)?);
            }
            points.push(Point::try_new(s1, value)?);
        }
    }
    // A continued span leaves a redundant interior knot at the same value;
    // it never produces three knots at one time.
    Ok((Curve::with_jumps(points)?, endpoints))
}

fn baseline_curve(start: f64, end: f64, endpoints: Endpoints) -> Result<Curve> {
    let mut points = Vec::with_capacity(4);
    if start < 0.0 && 0.0 < end {
        points.push(Point::try_new(start, endpoints.initial_a())?);
        points.push(Point::try_new(0.0, endpoints.initial_a())?);
        if endpoints.final_a() != endpoints.initial_a() {
            points.push(Point::try_new(0.0, endpoints.final_a())?);
        }
        points.push(Point::try_new(end, endpoints.final_a())?);
    } else {
        let value = if start < 0.0 {
            endpoints.initial_a()
        } else {
            endpoints.final_a()
        };
        points.push(Point::try_new(start, value)?);
        points.push(Point::try_new(end, value)?);
    }
    Curve::with_jumps(points)
}

#[cfg(test)]
mod tests {
    use super::{blend, solve, Activity, Cursor, Piece, QUANTILE_FRACTIONS};
    use crate::cell_current::{Curve, Endpoints, Point, Window};

    const START: f64 = -2e-9;
    const END: f64 = 2e-9;

    fn endpoints(initial: f64, final_a: f64) -> Endpoints {
        Endpoints::try_new(initial, final_a).unwrap()
    }

    /// Step baseline plus rectangular excess pulses given as (start, end, amplitude).
    fn pulses(e: Endpoints, pulses: &[(f64, f64, f64)]) -> Curve {
        let base = |t: f64| if t < 0.0 { e.initial_a() } else { e.final_a() };
        let mut knots = vec![START, 0.0, END];
        for (t0, t1, _) in pulses {
            knots.extend([*t0, *t1]);
        }
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        let excess = |t: f64, right: bool| {
            pulses
                .iter()
                .filter(|(t0, t1, _)| {
                    if right {
                        *t0 <= t && t < *t1
                    } else {
                        *t0 < t && t <= *t1
                    }
                })
                .map(|(_, _, amplitude)| amplitude)
                .sum::<f64>()
        };
        let mut points = Vec::new();
        for (index, t) in knots.iter().enumerate() {
            let left = if *t <= 0.0 && *t > START {
                e.initial_a()
            } else {
                base(*t)
            };
            let left = left + excess(*t, false);
            let right = base(*t) + excess(*t, true);
            if index > 0 {
                points.push(Point::try_new(*t, left).unwrap());
            }
            if index + 1 < knots.len() && (index == 0 || right != left) {
                points.push(Point::try_new(*t, right).unwrap());
            }
        }
        Curve::with_jumps(points).unwrap()
    }

    fn window() -> Window {
        Window::try_new(START, END).unwrap()
    }

    fn excess_integral(curve: &Curve, e: Endpoints) -> f64 {
        curve.integral(window()).unwrap()
            - e.initial_a() * (0.0 - START)
            - e.final_a() * (END - 0.0)
    }

    fn value(curve: &Curve, t: f64) -> f64 {
        curve.value_at(t).unwrap()
    }

    #[test]
    fn shifted_and_scaled_sharp_pulse_is_reproduced_at_the_interpolated_time() {
        let e = endpoints(1e-9, 3e-9);
        let a = pulses(e, &[(100e-12, 200e-12, 1e-3)]);
        let b = pulses(e, &[(300e-12, 400e-12, 3e-3)]);
        let (curve, blended) = blend([(&a, e), (&b, e), (&a, e), (&b, e)], [0.25; 4]).unwrap();
        assert_eq!(blended, e);
        // Average start 200 ps, same width, average amplitude 2 mA.
        for t in [205e-12, 250e-12, 295e-12] {
            assert!((value(&curve, t) - (3e-9 + 2e-3)).abs() < 1e-12, "{t}");
        }
        for t in [-1e-9, 150e-12, 195e-12, 305e-12, 1e-9] {
            let base = if t < 0.0 { 1e-9 } else { 3e-9 };
            assert!((value(&curve, t) - base).abs() < 1e-15, "{t}");
        }
        let expected = 0.5 * (excess_integral(&a, e) + excess_integral(&b, e));
        assert!((excess_integral(&curve, e) - expected).abs() < 1e-24);
    }

    #[test]
    fn signed_charge_and_total_current_match_the_pointwise_blend() {
        let rows = [
            (
                endpoints(1e-9, 2e-9),
                vec![(50e-12, 90e-12, 2e-4), (400e-12, 700e-12, -3e-5)],
            ),
            (endpoints(1.5e-9, 2.5e-9), vec![(70e-12, 100e-12, 3e-4)]),
            (
                endpoints(0.5e-9, 4e-9),
                vec![(-300e-12, -100e-12, 1e-5), (60e-12, 80e-12, 5e-4)],
            ),
            (endpoints(1e-9, 1e-9), vec![(40e-12, 120e-12, 1e-4)]),
        ];
        let curves = rows.iter().map(|(e, p)| pulses(*e, p)).collect::<Vec<_>>();
        let weights = [0.1, 0.2, 0.3, 0.4];
        let (curve, blended) = blend(
            [
                (&curves[0], rows[0].0),
                (&curves[1], rows[1].0),
                (&curves[2], rows[2].0),
                (&curves[3], rows[3].0),
            ],
            weights,
        )
        .unwrap();
        let pointwise_total: f64 = curves
            .iter()
            .zip(weights)
            .map(|(curve, w)| w * curve.integral(window()).unwrap())
            .sum();
        let total = curve.integral(window()).unwrap();
        assert!((total - pointwise_total).abs() < 1e-12 * pointwise_total.abs());
        let initial: f64 = rows
            .iter()
            .zip(weights)
            .map(|((e, _), w)| w * e.initial_a())
            .sum();
        assert!((blended.initial_a() - initial).abs() < 1e-24);
    }

    #[test]
    fn opposite_sign_rows_keep_signed_charge_and_cancel() {
        let e = endpoints(2e-9, 2e-9);
        let up = pulses(e, &[(100e-12, 200e-12, 1e-3)]);
        let down = pulses(e, &[(100e-12, 200e-12, -1e-3)]);
        let (curve, _) = blend([(&up, e), (&down, e), (&up, e), (&down, e)], [0.25; 4]).unwrap();
        assert!(curve
            .points()
            .iter()
            .all(|p| (p.value() - 2e-9).abs() < 1e-15));
        let (curve, _) = blend(
            [(&up, e), (&down, e), (&up, e), (&down, e)],
            [0.4, 0.1, 0.4, 0.1],
        )
        .unwrap();
        assert!((value(&curve, 150e-12) - (2e-9 + 0.6e-3)).abs() < 1e-12);
    }

    #[test]
    fn quiet_rows_contribute_charge_but_not_timing() {
        let e = endpoints(1e-9, 4e-9);
        let active = pulses(e, &[(100e-12, 200e-12, 2e-3)]);
        let quiet = pulses(e, &[]);
        let (curve, blended) = blend(
            [(&quiet, e), (&quiet, e), (&quiet, e), (&quiet, e)],
            [0.25; 4],
        )
        .unwrap();
        assert_eq!(blended, e);
        assert_eq!(value(&curve, -1e-12), 1e-9);
        assert_eq!(value(&curve, 0.0), 4e-9);
        assert_eq!(curve.points().len(), 4);

        let (curve, _) = blend(
            [(&active, e), (&quiet, e), (&active, e), (&quiet, e)],
            [0.25; 4],
        )
        .unwrap();
        assert!((value(&curve, 150e-12) - (4e-9 + 1e-3)).abs() < 1e-12);
        assert!((value(&curve, 99e-12) - 4e-9).abs() < 1e-15);
        assert!((value(&curve, 201e-12) - 4e-9).abs() < 1e-15);

        // Numerical noise far away in an almost idle row cannot move the pulse.
        let noisy = pulses(e, &[(-1.5e-9, -1.4e-9, 1e-9)]);
        let (curve, _) = blend(
            [(&active, e), (&noisy, e), (&active, e), (&noisy, e)],
            [0.25; 4],
        )
        .unwrap();
        assert!((value(&curve, 150e-12) - (4e-9 + 1e-3)).abs() < 1e-9);
        assert!((value(&curve, 99e-12) - 4e-9).abs() < 1e-12);
    }

    #[test]
    fn interior_quiet_intervals_stay_quiet_at_the_interpolated_gap() {
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(0.0, 100e-12, 1e-3), (500e-12, 600e-12, 1e-3)]);
        let b = pulses(e, &[(200e-12, 300e-12, 1e-3), (900e-12, 1000e-12, 1e-3)]);
        let (curve, _) = blend([(&a, e), (&b, e), (&a, e), (&b, e)], [0.25; 4]).unwrap();
        // Blended pulses: 100-200 ps and 700-800 ps; the gap is exactly idle.
        for t in [150e-12, 750e-12] {
            assert!((value(&curve, t) - 1e-3).abs() < 1e-12, "{t}");
        }
        // Idle up to signed-charge rounding (about 1e-16 of the pulse charge).
        for t in [201e-12, 450e-12, 699e-12] {
            assert!(value(&curve, t).abs() < 1e-15, "{t}");
        }
        assert!(curve.points().len() <= 2 * (QUANTILE_FRACTIONS + 8));
    }

    #[test]
    fn idle_interval_knots_survive_inexact_activity_fractions() {
        let e = endpoints(0.0, 0.0);
        // Charges 0.37 fC, 1.13 fC and 0.29 fC make every idle level inexact.
        let a = pulses(
            e,
            &[
                (0.0, 37e-12, 1e-5),
                (400e-12, 513e-12, 1e-5),
                (900e-12, 929e-12, 1e-5),
            ],
        );
        let b = pulses(
            e,
            &[
                (100e-12, 137e-12, 1e-5),
                (700e-12, 813e-12, 1e-5),
                (1300e-12, 1329e-12, 1e-5),
            ],
        );
        let (curve, _) = blend([(&a, e), (&b, e), (&a, e), (&b, e)], [0.25; 4]).unwrap();
        // Blended pulses: 50-87 ps, 550-663 ps and 1100-1129 ps.
        for t in [60e-12, 600e-12, 1110e-12] {
            assert!((value(&curve, t) - 1e-5).abs() < 1e-12, "{t}");
        }
        for t in [88e-12, 300e-12, 549e-12, 664e-12, 900e-12, 1099e-12] {
            assert!(value(&curve, t).abs() < 1e-15, "{t}");
        }
    }

    #[test]
    fn a_level_one_rounding_step_below_an_idle_interval_reaches_its_end() {
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(0.0, 37e-12, 1e-5), (400e-12, 513e-12, 1e-5)]);
        let activity = Activity::new(&a, e).unwrap();
        assert_eq!(activity.plateaus.len(), 1);
        let level = activity.plateaus[0];
        let below = f64::from_bits(level.to_bits() - 1);
        let mut cursor = Cursor::new(&activity);
        assert!((cursor.first_reaching(below).0 - 37e-12).abs() < 1e-20);
        assert_eq!(cursor.last_at_or_below(below), 400e-12);
    }

    #[test]
    fn a_level_one_rounding_step_above_an_idle_interval_keeps_its_start() {
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(0.0, 37e-12, 1e-5), (400e-12, 513e-12, 1e-5)]);
        let activity = Activity::new(&a, e).unwrap();
        let level = activity.plateaus[0];
        let above = f64::from_bits(level.to_bits() + 1);
        let mut cursor = Cursor::new(&activity);
        assert!((cursor.first_reaching(above).0 - 37e-12).abs() < 1e-20);
        assert!((cursor.last_at_or_below(above) - 400e-12).abs() < 1e-20);
    }

    #[test]
    fn identical_rows_keep_an_idle_gap_when_fractions_round_upward() {
        // Independent reviewer's counterexample (GPT-6 Astra, September 25, 2026).
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(0.0, 24e-12, 1e-3), (400e-12, 513e-12, 1e-3)]);
        let (curve, _) = blend([(&a, e), (&a, e), (&a, e), (&a, e)], [0.25; 4]).unwrap();
        for t in [30e-12, 200e-12, 399e-12] {
            assert!(value(&curve, t).abs() < 1e-15, "{t}: {}", value(&curve, t));
        }
    }

    #[test]
    fn activity_splits_the_baseline_step_and_zero_crossings() {
        // A 1 A to -1 A ramp from -1 s to 1 s with endpoints 0 A: two triangles.
        let ramp = Curve::new(vec![
            Point::try_new(-1.0, 1.0).unwrap(),
            Point::try_new(1.0, -1.0).unwrap(),
        ])
        .unwrap();
        let activity = Activity::new(&ramp, endpoints(0.0, 0.0)).unwrap();
        assert!((activity.total - 1.0).abs() < 1e-15);
        let signed = activity
            .pieces
            .last()
            .map(|p| p.signed0 + p.sign * p.area)
            .unwrap();
        assert!(signed.abs() < 1e-15);
        // Constant 1 A with endpoints 1 A then 0 A: activity only after t = 0.
        let flat = Curve::new(vec![
            Point::try_new(-1.0, 1.0).unwrap(),
            Point::try_new(1.0, 1.0).unwrap(),
        ])
        .unwrap();
        let activity = Activity::new(&flat, endpoints(1.0, 0.0)).unwrap();
        assert!((activity.total - 1.0).abs() < 1e-15);
        assert_eq!(activity.pieces[0].area, 0.0);
    }

    #[test]
    fn the_sign_blend_keeps_activity_that_the_production_blend_cancels() {
        let e = endpoints(0.0, 0.0);
        // From 25% to 50% of activity the first row is positive, the second negative.
        let a = pulses(e, &[(0.0, 100e-12, 1e-3), (200e-12, 300e-12, -1e-3)]);
        let b = pulses(e, &[(0.0, 100e-12, 0.5e-3), (200e-12, 300e-12, -1.5e-3)]);
        let rows = [(&a, e), (&b, e), (&a, e), (&b, e)];
        let total = |curve: &Curve| Activity::new(curve, e).unwrap().total;
        let (production, _) = blend(rows, [0.25; 4]).unwrap();
        assert!(total(&production) < 0.9 * total(&a));
        let (by_sign, blended) = super::blend_by_sign(rows, [0.25; 4]).unwrap();
        assert_eq!(blended, e);
        assert!((total(&by_sign) / total(&a) - 1.0).abs() < 1e-3);
        assert!((value(&by_sign, 50e-12) - 0.75e-3).abs() < 1e-9);
        assert!((value(&by_sign, 250e-12) + 1.25e-3).abs() < 1e-9);
        // Rows that agree in sign give the production result.
        let c = pulses(e, &[(100e-12, 200e-12, 1e-3), (400e-12, 500e-12, -2e-3)]);
        let d = pulses(e, &[(300e-12, 400e-12, 3e-3), (600e-12, 700e-12, -1e-3)]);
        let rows = [(&c, e), (&d, e), (&c, e), (&d, e)];
        let (by_sign, _) = super::blend_by_sign(rows, [0.25; 4]).unwrap();
        assert!(
            (excess_integral(&by_sign, e) - excess_integral(&blend(rows, [0.25; 4]).unwrap().0, e))
                .abs()
                < 1e-24
        );
        assert!((value(&by_sign, 250e-12) - 2e-3).abs() < 1e-9);
        assert!((value(&by_sign, 550e-12) + 1.5e-3).abs() < 1e-9);
    }

    /// The split candidate keeps the weighted activity and the production
    /// signed charge, so its marks sit at the rows' weighted times; rows that
    /// agree in sign give the production curve.
    #[test]
    fn the_split_blend_keeps_activity_and_signed_charge() {
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(0.0, 100e-12, 1e-3), (200e-12, 300e-12, -1e-3)]);
        let b = pulses(e, &[(0.0, 100e-12, 0.5e-3), (200e-12, 300e-12, -1.5e-3)]);
        let rows = [(&a, e), (&b, e), (&a, e), (&b, e)];
        let total = |curve: &Curve| Activity::new(curve, e).unwrap().total;
        let (production, _) = blend(rows, [0.25; 4]).unwrap();
        let (split, blended) = super::blend_split(rows, [0.25; 4]).unwrap();
        assert_eq!(blended, e);
        assert!(total(&production) < 0.9 * total(&a));
        assert!((total(&split) / total(&a) - 1.0).abs() < 1e-9);
        let charge = |curve: &Curve| excess_integral(curve, e);
        assert!((charge(&split) - charge(&production)).abs() < 1e-24);
        let shares = [0.1, 0.5, 0.9];
        let times = |curve: &Curve| super::activity_times(curve, e, &shares).unwrap().1.unwrap();
        let (ta, tb, ts) = (times(&a), times(&b), times(&split));
        for k in 0..3 {
            assert!((ts[k] - 0.5 * (ta[k] + tb[k])).abs() < 1e-13, "{k}: {ts:?}");
        }
        // Equal and opposite rows: production is flat, the split keeps both.
        let up = pulses(e, &[(100e-12, 200e-12, 1e-3)]);
        let down = pulses(e, &[(100e-12, 200e-12, -1e-3)]);
        let rows = [(&up, e), (&down, e), (&up, e), (&down, e)];
        let (split, _) = super::blend_split(rows, [0.25; 4]).unwrap();
        assert!(charge(&split).abs() < 1e-24);
        assert!((total(&split) - 1e-13).abs() < 1e-22);
        // Rows whose sign agrees at every activity fraction (a third positive,
        // then negative) give the production result.
        let c = pulses(e, &[(100e-12, 200e-12, 1e-3), (400e-12, 500e-12, -2e-3)]);
        let d = pulses(e, &[(150e-12, 250e-12, 2e-3), (500e-12, 600e-12, -4e-3)]);
        let rows = [(&c, e), (&d, e), (&c, e), (&d, e)];
        let (split, _) = super::blend_split(rows, [0.3, 0.2, 0.3, 0.2]).unwrap();
        let (production, _) = blend(rows, [0.3, 0.2, 0.3, 0.2]).unwrap();
        for t in [150e-12, 220e-12, 350e-12, 450e-12, 520e-12, 580e-12] {
            assert!((value(&split, t) - value(&production, t)).abs() < 1e-12);
        }
    }

    /// Format 7's blend: where two rows' negative first lobes end at 10.4%
    /// and 9.9% of activity, production loses activity to cancellation there
    /// and the aligned blend does not, at the same signed charge. Rows whose
    /// kept sign runs differ, and a lone row, give the production curve.
    #[test]
    fn the_aligned_runs_blend_pairs_matching_lobes_and_otherwise_is_production() {
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(-300e-12, -200e-12, -0.116e-3), (0.0, 100e-12, 1e-3)]);
        let b = pulses(e, &[(-300e-12, -200e-12, -0.110e-3), (0.0, 100e-12, 1e-3)]);
        let total = |curve: &Curve| Activity::new(curve, e).unwrap().total;
        let charge = |curve: &Curve| excess_integral(curve, e);
        let rows = [(&a, e), (&b, e), (&a, e), (&b, e)];
        let (production, _) = blend(rows, [0.25; 4]).unwrap();
        let (aligned, blended) = super::blend_aligned_runs(rows, [0.25; 4]).unwrap();
        assert_eq!(blended, e);
        let mean = 0.5 * (total(&a) + total(&b));
        assert!(total(&production) < mean * (1.0 - 1e-3));
        assert!((total(&aligned) / mean - 1.0).abs() < 1e-9);
        assert!((charge(&aligned) - charge(&production)).abs() < 1e-24);
        // No charge cancels, so the blend's own first lobe holds the rows'
        // weighted first-lobe charge over their weighted activity; production's
        // holds less.
        let share = |curve: &Curve| {
            super::activity_shares(curve, e, &[-150e-12])
                .unwrap()
                .unwrap()[0]
        };
        let expected = (0.116 + 0.110) / (1.116 + 1.110);
        assert!(
            (share(&aligned) - expected).abs() < 1e-12,
            "{}",
            share(&aligned)
        );
        assert!(share(&production) < expected - 1e-3);
        // A third run of 1% in one row only: the runs differ, so production.
        let c = pulses(
            e,
            &[
                (-300e-12, -200e-12, -0.110e-3),
                (0.0, 100e-12, 1e-3),
                (200e-12, 210e-12, -0.11e-3),
            ],
        );
        let rows = [(&a, e), (&c, e), (&a, e), (&c, e)];
        assert_eq!(
            super::blend_aligned_runs(rows, [0.25; 4]).unwrap(),
            blend(rows, [0.25; 4]).unwrap()
        );
        // Four distinct rows that match align; a zero-weight row with other
        // runs is ignored; a quiet row (under 1% of the largest activity)
        // whose runs differ still blocks alignment.
        let d = pulses(
            e,
            &[(-300e-12, -200e-12, -0.113e-3), (0.0, 100e-12, 1.1e-3)],
        );
        let f = pulses(
            e,
            &[(-300e-12, -200e-12, -0.105e-3), (0.0, 100e-12, 0.9e-3)],
        );
        let rows = [(&a, e), (&b, e), (&d, e), (&f, e)];
        let weights = [0.1, 0.2, 0.3, 0.4];
        let (four, _) = super::blend_aligned_runs(rows, weights).unwrap();
        let mean: f64 = [&a, &b, &d, &f]
            .iter()
            .zip(weights)
            .map(|(curve, weight)| weight * total(curve))
            .sum();
        assert!((total(&four) / mean - 1.0).abs() < 1e-9);
        assert_ne!(four, blend(rows, weights).unwrap().0);
        let rows = [(&a, e), (&b, e), (&a, e), (&c, e)];
        let weights = [0.5, 0.5, 0.0, 0.0];
        assert_eq!(
            super::blend_aligned_runs(rows, weights).unwrap(),
            super::blend_aligned_runs([(&a, e), (&b, e), (&a, e), (&b, e)], weights).unwrap()
        );
        let quiet = pulses(e, &[(0.0, 1e-12, 0.5e-3)]);
        assert!(total(&quiet) < 0.01 * total(&a));
        let rows = [(&a, e), (&b, e), (&quiet, e), (&b, e)];
        let weights = [0.3, 0.3, 0.1, 0.3];
        assert_eq!(
            super::blend_aligned_runs(rows, weights).unwrap(),
            blend(rows, weights).unwrap()
        );
        // A lone row is the production blend of that row.
        let rows = [(&a, e), (&b, e), (&a, e), (&b, e)];
        assert_eq!(
            super::blend_aligned_runs(rows, [1.0, 0.0, 0.0, 0.0]).unwrap(),
            blend(rows, [1.0, 0.0, 0.0, 0.0]).unwrap()
        );
    }

    #[test]
    fn the_sign_blend_keeps_a_step_between_adjacent_representable_times() {
        // Independent reviewer's counterexample: this pair's midpoint rounds onto
        // the right boundary, where `value_at` reads the following interval.
        let e = endpoints(0.0, 0.0);
        let bits = 1f64.to_bits();
        let (start, end) = (f64::from_bits(bits + 1), f64::from_bits(bits + 2));
        let pulse = Curve::with_jumps(vec![
            Point::try_new(-1.0, 0.0).unwrap(),
            Point::try_new(start, 0.0).unwrap(),
            Point::try_new(start, 1.0).unwrap(),
            Point::try_new(end, 1.0).unwrap(),
            Point::try_new(end, 0.0).unwrap(),
            Point::try_new(2.0, 0.0).unwrap(),
        ])
        .unwrap();
        let rows = [(&pulse, e); 4];
        let charge = |curve: &Curve| curve.integral(Window::try_new(-1.0, 2.0).unwrap()).unwrap();
        let (production, _) = blend(rows, [0.25; 4]).unwrap();
        let (by_sign, _) = super::blend_by_sign(rows, [0.25; 4]).unwrap();
        assert!(charge(&production) > 0.0);
        assert_eq!(charge(&by_sign), charge(&production));
    }

    #[test]
    fn activity_shares_integrate_partial_pieces() {
        // Two triangles of 0.5 C each from a 1 A to -1 A ramp over two seconds.
        let ramp = Curve::new(vec![
            Point::try_new(-1.0, 1.0).unwrap(),
            Point::try_new(1.0, -1.0).unwrap(),
        ])
        .unwrap();
        let shares = super::activity_shares(&ramp, endpoints(0.0, 0.0), &[-1.0, -0.5, 0.0, 1.0])
            .unwrap()
            .unwrap();
        for (share, expected) in shares.into_iter().zip([0.0, 0.375, 0.5, 1.0]) {
            assert!((share - expected).abs() < 1e-12, "{share} {expected}");
        }
        let idle = Curve::new(vec![
            Point::try_new(-1.0, 0.0).unwrap(),
            Point::try_new(1.0, 0.0).unwrap(),
        ])
        .unwrap();
        assert!(super::activity_shares(&idle, endpoints(0.0, 0.0), &[0.0])
            .unwrap()
            .is_none());
    }

    #[test]
    fn piece_inverse_matches_its_activity_integral() {
        for (p, q) in [(1.0, 3.0), (3.0, 1.0), (0.0, 2.0), (2.0, 0.0), (1.5, 1.5)] {
            let piece = Piece {
                t0: 0.0,
                t1: 2.0,
                abs0: p,
                abs1: q,
                sign: 1.0,
                activity0: 0.0,
                area: (p + q),
                signed0: 0.0,
            };
            for r in [0.0, 0.1, 0.5 * (p + q), p + q - 1e-9] {
                let x = solve(&piece, r);
                let integral = p * x + (q - p) * x * x / 4.0;
                assert!((integral - r).abs() < 1e-12, "{p} {q} {r}");
            }
        }
    }

    #[test]
    fn rows_must_share_one_window() {
        let e = endpoints(0.0, 0.0);
        let a = pulses(e, &[(0.0, 100e-12, 1e-3)]);
        let short = Curve::new(vec![
            Point::try_new(START, 0.0).unwrap(),
            Point::try_new(1e-9, 0.0).unwrap(),
        ])
        .unwrap();
        assert!(blend([(&a, e), (&short, e), (&a, e), (&a, e)], [0.25; 4]).is_err());
    }
}
