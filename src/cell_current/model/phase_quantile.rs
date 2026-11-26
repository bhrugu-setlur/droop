//! Approved inverter phase transport for model format 4.
//!
//! The frozen inverter stimulus measures slew from 20% to 80%. Split at the
//! full ramp's start, midpoint and end, transport excess charge in a common
//! dimensionless phase, then restore physical time and the blended baseline.
//! Existing model-format-3 predictions continue to use `quantile::blend`.

use super::super::types::{validate_finite, validate_positive_finite};
use super::super::{Curve, Endpoints, Error, Point, Result};
use super::quantile;

fn push(points: &mut Vec<Point>, time: f64, current: f64) -> Result<()> {
    let point = Point::try_new(time, current)?;
    if points.last() != Some(&point) {
        points.push(point);
    }
    Ok(())
}

fn normalized_segment(curve: &Curve, start: f64, end: f64, baseline: f64) -> Result<Curve> {
    let width = end - start;
    let mut points = Vec::new();
    push(
        &mut points,
        0.0,
        (curve.value_at(start)? - baseline) * width,
    )?;
    // A knot just before `end` can round to the phase end (for example an
    // input-corner jump a few zeptoseconds early on a long first phase). Its
    // first value is then the segment's end value; a later value there, the
    // right side of a jump, belongs to the next phase. Before this rule such
    // a knot either duplicated the end point exactly or was rejected, so
    // previously accepted segments are unchanged.
    let mut end_value = None;
    for point in curve.points() {
        if point.t_s() > start && point.t_s() < end {
            let x = (point.t_s() - start) / width;
            if x >= 1.0 {
                end_value.get_or_insert(point.value());
                continue;
            }
            push(&mut points, x, (point.value() - baseline) * width)?;
        }
    }
    let end_value = match end_value {
        Some(value) => value,
        None => curve.left_limit_at(end)?,
    };
    push(&mut points, 1.0, (end_value - baseline) * width)?;
    Curve::with_jumps(points)
}

/// Carry charge across intervals that collapse when mapped back to physical
/// time. This is the same rounding policy as the existing quantile staircase.
fn map_phase(curve: &Curve, start: f64, end: f64, baseline: f64) -> Result<Vec<Point>> {
    let at = |u: f64| {
        if u == 0.0 {
            start
        } else if u == 1.0 {
            end
        } else {
            start + (end - start) * u
        }
    };
    let mut segments: Vec<(f64, f64, f64)> = Vec::new();
    let mut pending = 0.0;
    for pair in curve.points().windows(2) {
        let (left, right) = (pair[0], pair[1]);
        if right.t_s() <= left.t_s() {
            continue;
        }
        if left.value() != right.value() {
            return Err(Error::numeric("phase transport requires a staircase"));
        }
        pending += left.value() * (right.t_s() - left.t_s());
        validate_finite(pending, "phase pending charge")?;
        let (a, b) = (at(left.t_s()), at(right.t_s()));
        if b > a {
            let current = pending / (b - a);
            validate_finite(current, "mapped phase current")?;
            segments.push((a, b, current));
            pending = 0.0;
        }
    }
    if pending != 0.0 {
        let last = segments
            .last_mut()
            .ok_or_else(|| Error::numeric("phase charge has no positive-width interval"))?;
        last.2 += pending / (last.1 - last.0);
        validate_finite(last.2, "mapped final phase current")?;
    }
    let mut points = Vec::new();
    for (a, b, current) in segments {
        push(&mut points, a, current + baseline)?;
        push(&mut points, b, current + baseline)?;
    }
    Ok(points)
}

#[cfg(test)]
pub(super) fn blend(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    slews: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_steps::<4096>(rows, weights, slews, quantile::Variant::Production)
}

/// Fixed1024 steps in each of four phases retains the original total4096
/// uniform steps. Exact idle knots remain additional, as in the original rule.
pub(super) fn blend_budgeted(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    slews: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_steps::<1024>(rows, weights, slews, quantile::Variant::Production)
}

/// The production phase blend with the test-only split staircase in each phase
/// (`quantile::blend_split`). No model uses it.
#[cfg(test)]
pub(super) fn blend_budgeted_split(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    slews: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_steps::<1024>(rows, weights, slews, quantile::Variant::Split)
}

/// The production phase blend with lobe-aligned fractions in each phase
/// (`quantile::blend_aligned`). No model uses it.
#[cfg(test)]
pub(super) fn blend_budgeted_aligned(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    slews: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_steps::<1024>(rows, weights, slews, quantile::Variant::Aligned)
}

/// The phase blend with run-consistent lobe alignment in each phase
/// (`quantile::blend_aligned_runs`): model format 7's inverter blend.
pub(super) fn blend_budgeted_aligned_runs(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    slews: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    blend_steps::<1024>(rows, weights, slews, quantile::Variant::AlignedRuns)
}

fn blend_steps<const FRACTIONS: usize>(
    rows: [(&Curve, Endpoints); 4],
    weights: [f64; 4],
    slews: [f64; 4],
    variant: quantile::Variant,
) -> Result<(Curve, Endpoints)> {
    if weights.iter().any(|w| !w.is_finite() || *w < 0.0)
        || (weights.iter().sum::<f64>() - 1.0).abs() > 8.0 * f64::EPSILON
    {
        return Err(Error::numeric("invalid phase interpolation weights"));
    }
    let mut boundaries = [[0.0; 5]; 4];
    for (index, ((curve, _), slew)) in rows.iter().zip(slews).enumerate() {
        validate_positive_finite(slew, "phase anchor slew")?;
        let half = slew / 0.6 / 2.0;
        boundaries[index] = [
            curve.points()[0].t_s(),
            -half,
            0.0,
            half,
            curve.points().last().unwrap().t_s(),
        ];
        if boundaries[index].windows(2).any(|p| p[0] >= p[1]) {
            return Err(Error::case("input ramp does not fit the phase window"));
        }
        if boundaries[index][0] != boundaries[0][0] || boundaries[index][4] != boundaries[0][4] {
            return Err(Error::case("phase rows must share an event window"));
        }
    }
    if let Some(index) = weights.iter().position(|w| *w == 1.0) {
        if weights.iter().filter(|w| **w > 0.0).count() == 1 {
            return Ok((rows[index].0.clone(), rows[index].1));
        }
    }
    let weighted = |values: [f64; 4]| {
        values
            .iter()
            .zip(weights)
            .map(|(value, weight)| value * weight)
            .sum::<f64>()
    };
    let endpoints = Endpoints::try_new(
        weighted(rows.map(|(_, endpoints)| endpoints.initial_a())),
        weighted(rows.map(|(_, endpoints)| endpoints.final_a())),
    )?;
    let zero = Endpoints::try_new(0.0, 0.0)?;
    let mut points = Vec::new();
    for phase in 0..4 {
        let normalized = rows
            .iter()
            .enumerate()
            .map(|(index, (curve, endpoints))| {
                normalized_segment(
                    curve,
                    boundaries[index][phase],
                    boundaries[index][phase + 1],
                    if phase < 2 {
                        endpoints.initial_a()
                    } else {
                        endpoints.final_a()
                    },
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let (blended, _) = quantile::blend_fractions_with::<FRACTIONS>(
            std::array::from_fn(|i| (&normalized[i], zero)),
            weights,
            variant,
        )?;
        // Shared window endpoints must retain their exact bits even when the
        // floating-point weights do not sum to one in this operation order.
        let start = if phase == 0 {
            boundaries[0][0]
        } else {
            weighted(boundaries.map(|b| b[phase]))
        };
        let end = if phase == 3 {
            boundaries[0][4]
        } else {
            weighted(boundaries.map(|b| b[phase + 1]))
        };
        validate_positive_finite(end - start, "target phase width")?;
        let baseline = if phase < 2 {
            endpoints.initial_a()
        } else {
            endpoints.final_a()
        };
        for point in map_phase(&blended, start, end, baseline)? {
            push(&mut points, point.t_s(), point.value())?;
        }
    }
    Ok((Curve::with_jumps(points)?, endpoints))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::Window;

    fn curve(points: &[(f64, f64)]) -> Curve {
        Curve::with_jumps(
            points
                .iter()
                .map(|(t, v)| Point::try_new(*t, *v).unwrap())
                .collect(),
        )
        .unwrap()
    }

    fn zero() -> Endpoints {
        Endpoints::try_new(0.0, 0.0).unwrap()
    }

    /// A pulse between input-ramp corners whose leading jump sits one ulp
    /// before `-half`, as in saved pilot rows; on the long first phase it
    /// rounds onto the phase end.
    fn early_corner_pulse(slew: f64) -> Curve {
        let half = slew / 0.6 / 2.0;
        let early = f64::from_bits((-half).to_bits() + 1);
        assert!(early < -half);
        curve(&[
            (-8e-9, 0.0),
            (early, 0.0),
            (early, -1e-4),
            (half, -1e-4),
            (half, 0.0),
            (16e-9, 0.0),
        ])
    }

    #[test]
    fn a_knot_rounding_onto_the_phase_end_ends_the_phase() {
        let slew = 20e-12;
        let half = slew / 0.6 / 2.0;
        let row = early_corner_pulse(slew);
        let first = normalized_segment(&row, -8e-9, -half, 0.0).unwrap();
        // The jump's left value ends the first phase; its right value starts
        // the next one.
        assert_eq!(first.points().last().unwrap().t_s(), 1.0);
        assert_eq!(first.points().last().unwrap().value(), 0.0);
        let next = normalized_segment(&row, -half, 0.0, 0.0).unwrap();
        assert_eq!(next.points()[0].value(), -1e-4 * half);
        // Close fast slews now blend and keep the weighted signed charge.
        let other = early_corner_pulse(40e-12);
        let (prediction, _) = blend_budgeted(
            [
                (&row, zero()),
                (&other, zero()),
                (&row, zero()),
                (&other, zero()),
            ],
            [0.6, 0.4, 0.0, 0.0],
            [20e-12, 40e-12, 20e-12, 40e-12],
        )
        .unwrap();
        let window = Window::try_new(-8e-9, 16e-9).unwrap();
        let expected = 0.6 * row.integral(window).unwrap() + 0.4 * other.integral(window).unwrap();
        assert!((prediction.integral(window).unwrap() - expected).abs() < 1e-24);
    }

    #[test]
    fn collapsed_physical_intervals_keep_charge() {
        let source = curve(&[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)]);
        let end = f64::from_bits(1.0f64.to_bits() + 1);
        let mapped = Curve::with_jumps(map_phase(&source, 1.0, end, 0.0).unwrap()).unwrap();
        assert_eq!(
            mapped.integral(Window::try_new(1.0, end).unwrap()).unwrap(),
            0.5
        );
    }

    #[test]
    fn quiet_anchor_and_different_phase_frames_keep_signed_charge() {
        let active = curve(&[
            (-8e-9, 0.0),
            (-0.84e-9, 0.0),
            (-0.84e-9, -1e-6),
            (-0.836111111111e-9, -1e-6),
            (-0.836111111111e-9, 0.0),
            (8e-9, 0.0),
        ]);
        let quiet = curve(&[(-8e-9, 0.0), (8e-9, 0.0)]);
        let (prediction, _) = blend(
            [
                (&active, zero()),
                (&quiet, zero()),
                (&active, zero()),
                (&quiet, zero()),
            ],
            [0.5, 0.5, 0.0, 0.0],
            [1.0033333333332e-9, 1.5e-9, 1.0033333333332e-9, 1.5e-9],
        )
        .unwrap();
        let window = Window::try_new(-8e-9, 8e-9).unwrap();
        let expected = 0.5 * active.integral(window).unwrap();
        assert!((prediction.integral(window).unwrap() - expected).abs() < 1e-27);
    }

    #[test]
    fn exact_row_and_quiet_baseline_are_preserved() {
        let endpoints = Endpoints::try_new(1e-9, 2e-9).unwrap();
        let row = curve(&[(-2e-9, 1e-9), (0.0, 1e-9), (0.0, 2e-9), (2e-9, 2e-9)]);
        let rows = [(&row, endpoints); 4];
        let (exact, got) = blend(rows, [1.0, 0.0, 0.0, 0.0], [0.6e-9; 4]).unwrap();
        assert_eq!(exact, row);
        assert_eq!(got, endpoints);
        let (quiet, got) = blend(rows, [0.25; 4], [0.6e-9, 1.2e-9, 0.6e-9, 1.2e-9]).unwrap();
        assert_eq!(got, endpoints);
        for time in [-2e-9, -1e-9, 0.0, 1e-9, 2e-9] {
            assert_eq!(quiet.value_at(time).unwrap(), row.value_at(time).unwrap());
        }
    }

    #[test]
    fn rejects_invalid_weights_slews_and_windows() {
        let row = curve(&[(-2e-9, 0.0), (2e-9, 0.0)]);
        let rows = [(&row, zero()); 4];
        assert!(blend(rows, [0.0; 4], [0.6e-9; 4]).is_err());
        assert!(blend(rows, [0.25; 4], [0.0; 4]).is_err());
        assert!(blend(rows, [0.25; 4], [3e-9; 4]).is_err());
        assert!(blend(rows, [f64::NAN, 0.0, 0.0, 1.0], [0.6e-9; 4]).is_err());
    }

    #[test]
    fn budgeted_phases_preserve_signed_charge_and_exact_window() {
        let endpoints = Endpoints::try_new(1e-9, 2e-9).unwrap();
        let active = curve(&[
            (-2e-9, 1e-9),
            (-0.2e-9, 1e-9),
            (-0.2e-9, 1e-6),
            (0.0, 1e-6),
            (0.0, -1e-6),
            (0.3e-9, -1e-6),
            (0.3e-9, 2e-9),
            (2e-9, 2e-9),
        ]);
        let quiet = curve(&[(-2e-9, 1e-9), (0.0, 1e-9), (0.0, 2e-9), (2e-9, 2e-9)]);
        let (prediction, _) = blend_budgeted(
            [
                (&active, endpoints),
                (&quiet, endpoints),
                (&active, endpoints),
                (&quiet, endpoints),
            ],
            [0.4, 0.6, 0.0, 0.0],
            [0.6e-9, 1.2e-9, 0.6e-9, 1.2e-9],
        )
        .unwrap();
        assert_eq!(prediction.points()[0].t_s(), -2e-9);
        assert_eq!(prediction.points().last().unwrap().t_s(), 2e-9);
        let window = Window::try_new(-2e-9, 2e-9).unwrap();
        let expected =
            0.4 * active.integral(window).unwrap() + 0.6 * quiet.integral(window).unwrap();
        assert!((prediction.integral(window).unwrap() - expected).abs() < 1e-26);
        assert!(prediction.points().len() < 10_000);
        let (exact, got) =
            blend_budgeted([(&active, endpoints); 4], [1.0, 0.0, 0.0, 0.0], [0.6e-9; 4]).unwrap();
        assert_eq!(exact, active);
        assert_eq!(got, endpoints);
    }

    #[test]
    fn quantile_fraction_budget_is_bounded() {
        let row = curve(&[(-2e-9, 0.0), (2e-9, 0.0)]);
        let rows = [(&row, zero()); 4];
        assert!(quantile::blend_fractions::<0>(rows, [0.25; 4]).is_err());
        assert!(quantile::blend_fractions::<4097>(rows, [0.25; 4]).is_err());
        assert!(quantile::blend_fractions::<1024>(rows, [0.25; 4]).is_ok());
    }
}
