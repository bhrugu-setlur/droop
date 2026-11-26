//! Timing landmarks for distinct raw excursions inside one detection cluster.
use super::*;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct SubfeatureTiming {
    pub(crate) turning_point_pairs_s: Vec<[f64; 2]>,
    pub(crate) retained_baseline_pairs_s: Vec<[f64; 2]>,
    pub(crate) replaced_baseline_pairs_s: Vec<[f64; 2]>,
    pub(crate) original_raw_excursion_timing: Option<RawExcursionTiming>,
}

pub(super) fn compare(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
    original_timing: Option<RawExcursionTiming>,
    unmatched: &[[f64; 2]],
) -> Result<Comparison> {
    compare_preserving_crossings(
        left,
        right,
        window,
        raw_maximum_a,
        corners,
        original_timing,
        unmatched,
        &[],
    )
}

pub(super) fn compare_preserving_crossings(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
    original_timing: Option<RawExcursionTiming>,
    unmatched: &[[f64; 2]],
    crossings: &[[f64; 2]],
) -> Result<Comparison> {
    let eligible = |t: f64, side: usize| {
        !corners[side]
            .iter()
            .any(|c| (t - c).abs() <= ESTIMATION_WIDTH_S)
    };
    let a: Vec<_> = turning_points(left, window)?
        .into_iter()
        .filter(|p| eligible(p.0, 0))
        .collect();
    let b: Vec<_> = turning_points(right, window)?
        .into_iter()
        .filter(|p| eligible(p.0, 1))
        .collect();
    let mut turns = Vec::new();
    for (i, p) in a.iter().enumerate() {
        let Some(j) = nearest(*p, &b) else {
            continue;
        };
        if nearest(b[j], &a) != Some(i)
            || corners[0]
                .iter()
                .zip(corners[1])
                .any(|(x, y)| (p.0 - x).signum() != (b[j].0 - y).signum())
        {
            continue;
        }
        turns.push([p.0, b[j].0]);
    }
    let baseline: Vec<_> = original_timing
        .iter()
        .flat_map(|r| r.matched_anchor_times_s.iter())
        .chain(unmatched)
        .copied()
        .collect();
    let near = |a: &[f64; 2], b: &[f64; 2]| {
        (a[0] - b[0]).abs() <= TIME_LIMIT_S || (a[1] - b[1]).abs() <= TIME_LIMIT_S
    };
    // Preserve an independently unique crossing only for a single isolated turn
    // on each side. Multiple or unmatched nearby features keep the legacy rule.
    // This decision uses landmarks, never the resulting current error.
    let protected: Vec<_> = crossings
        .iter()
        .filter(|pair| {
            baseline.iter().filter(|p| near(p, pair)).count() == 1
                && a.iter()
                    .filter(|p| (p.0 - pair[0]).abs() <= TIME_LIMIT_S)
                    .count()
                    == 1
                && b.iter()
                    .filter(|p| (p.0 - pair[1]).abs() <= TIME_LIMIT_S)
                    .count()
                    == 1
                && turns.iter().filter(|p| near(p, pair)).count() == 1
                && turns.iter().any(|p| {
                    (p[0] - pair[0]).abs() <= TIME_LIMIT_S && (p[1] - pair[1]).abs() <= TIME_LIMIT_S
                })
        })
        .collect();
    turns.retain(|p| !protected.iter().any(|pair| near(p, pair)));
    let mut retained = Vec::new();
    let mut replaced = Vec::new();
    for pair in &baseline {
        if turns.iter().any(|p| {
            (p[0] - pair[0]).abs() <= TIME_LIMIT_S || (p[1] - pair[1]).abs() <= TIME_LIMIT_S
        }) {
            replaced.push(*pair);
        } else {
            retained.push(*pair);
        }
    }
    let anchors: Vec<_> = turns.iter().chain(&retained).copied().collect();
    let mut result = compare_with_anchors(
        left,
        right,
        window,
        raw_maximum_a,
        Some(corners),
        None,
        &anchors,
    )?;
    result.subfeature_timing = Some(SubfeatureTiming {
        turning_point_pairs_s: turns,
        retained_baseline_pairs_s: retained,
        replaced_baseline_pairs_s: replaced,
        original_raw_excursion_timing: original_timing,
    });
    Ok(result)
}

// A reversal must recover half the current budget before its extremum becomes
// a landmark. This avoids treating tiny sample-to-sample ripples as new events.
// Only extrema entered by a fast current change qualify; slow peaks stay raw.
fn turning_points(raw: &Curve, window: Window) -> Result<Vec<(f64, f64)>> {
    let points = raw.points();
    let jumps = raw.jump_times();
    let mut low = 0;
    let mut high = 0;
    let mut direction = 0;
    let mut previous_extremum = None;
    let mut out = Vec::new();
    for k in 1..points.len() {
        if points[k].value() < points[low].value() {
            low = k;
        }
        if points[k].value() > points[high].value() {
            high = k;
        }
        let candidate =
            if direction <= 0 && points[k].value() - points[low].value() >= CURRENT_LIMIT_A / 2.0 {
                direction = 1;
                high = k;
                Some((low, -1.0))
            } else if direction >= 0
                && points[high].value() - points[k].value() >= CURRENT_LIMIT_A / 2.0
            {
                direction = -1;
                low = k;
                Some((high, 1.0))
            } else {
                None
            };
        let Some((index, sign)) = candidate else {
            continue;
        };
        let t = points[index].t_s();
        let previous = previous_extremum.replace(t);
        // The incoming excursion must itself fit the temporal-resolution window.
        // A sharp endpoint on a long drift does not define an isolated feature.
        if previous.is_none_or(|start| t - start > TIME_LIMIT_S) {
            continue;
        }
        // A plateau has no unique extremum time.
        if (index > 0 && points[index - 1].value() == points[index].value())
            || points
                .get(index + 1)
                .is_some_and(|p| p.value() == points[index].value())
        {
            continue;
        }
        if t - ESTIMATION_WIDTH_S <= window.start_s()
            || t >= window.end_s()
            || jumps.iter().any(|j| (t - j).abs() <= ESTIMATION_WIDTH_S)
        {
            continue;
        }
        if (points[index].value() - raw.value_at(t - ESTIMATION_WIDTH_S)?).abs()
            > CURRENT_LIMIT_A / 2.0
        {
            out.push((t, sign));
            if out.len() > MAX_JUMPS {
                return Err(Error::case(
                    "raw turning-point count exceeds the fixed bound",
                ));
            }
        }
    }
    Ok(out)
}

// Match times and direction, never the pair's current error. Exact nearest
// ties have no identifiable partner and are left without an extra anchor.
fn nearest(point: (f64, f64), candidates: &[(f64, f64)]) -> Option<usize> {
    let mut best = None;
    let mut distance = f64::INFINITY;
    let mut tied = false;
    for (index, candidate) in candidates.iter().enumerate() {
        let d = (point.0 - candidate.0).abs();
        if candidate.1 != point.1 || d > TIME_LIMIT_S {
            continue;
        }
        if d < distance {
            best = Some(index);
            distance = d;
            tied = false;
        } else if d == distance {
            tied = true;
        }
    }
    if tied {
        None
    } else {
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wave(points: &[(f64, f64)]) -> Curve {
        Curve::new(
            points
                .iter()
                .map(|(t, i)| Point::try_new(t * 1e-15, i * 1e-6).unwrap())
                .collect(),
        )
        .unwrap()
    }
    fn dips(offset: f64, depth: f64) -> Curve {
        wave(&[
            (-1000., -0.1),
            (-1. + offset, 0.),
            (offset, -depth),
            (0.1 + offset, -depth / 2.),
            (2. + offset, 0.),
            (6. + offset, 0.),
            (6.1 + offset, -depth),
            (6.2 + offset, -depth / 2.),
            (8. + offset, 0.),
            (1000., 0.),
        ])
    }
    fn window() -> Window {
        Window::try_new(-1e-12, 1e-12).unwrap()
    }
    #[test]
    fn isolated_crossing_is_not_replaced_by_a_sampling_sensitive_minimum() {
        let a = wave(&[
            (-1000., -0.1),
            (-0.01, 0.),
            (0., -1.4),
            (0.01, -1.5),
            (0.02, -0.9),
            (1000., -0.9),
        ]);
        let b = wave(&[
            (-1000., -0.1),
            (0.39, 0.),
            (0.4, -1.4),
            (0.8, -1.5),
            (0.81, -0.9),
            (1000., -0.9),
        ]);
        let pair = [-0.005e-15, 0.395e-15];
        let timing = RawExcursionTiming {
            matched_estimation_times_s: vec![pair],
            matched_anchor_times_s: vec![pair],
            unmatched_estimation_times_s: [vec![], vec![]],
            maximum_estimation_time_difference_s: 0.4e-15,
            maximum_applied_time_difference_s: 0.4e-15,
        };
        assert!(compare(
            &a,
            &b,
            window(),
            1.5e-6,
            [&[], &[]],
            Some(timing.clone()),
            &[]
        )
        .is_err());
        let result = compare_preserving_crossings(
            &a,
            &b,
            window(),
            1.5e-6,
            [&[], &[]],
            Some(timing),
            &[],
            &[pair],
        )
        .unwrap();
        assert!(result.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
        let report = result.subfeature_timing.unwrap();
        assert_eq!(report.retained_baseline_pairs_s, vec![pair]);
        assert!(report.turning_point_pairs_s.is_empty());
    }

    #[test]
    fn crossing_preference_keeps_multiple_features_and_rejects_real_errors() {
        let a = dips(0., 1.2);
        let b = dips(0.4, 1.2);
        let pair = [-0.5e-15, -0.1e-15];
        let timing = RawExcursionTiming {
            matched_estimation_times_s: vec![pair],
            matched_anchor_times_s: vec![pair],
            unmatched_estimation_times_s: [vec![], vec![]],
            maximum_estimation_time_difference_s: 0.4e-15,
            maximum_applied_time_difference_s: 0.4e-15,
        };
        let legacy = compare(
            &a,
            &b,
            window(),
            1.2e-6,
            [&[], &[]],
            Some(timing.clone()),
            &[],
        )
        .unwrap();
        let revised = compare_preserving_crossings(
            &a,
            &b,
            window(),
            1.2e-6,
            [&[], &[]],
            Some(timing.clone()),
            &[],
            &[pair],
        )
        .unwrap();
        assert_eq!(legacy, revised);
        for bad in [
            dips(0.4, 2.4),
            dips(110., 1.2),
            wave(&[(-1000., 0.), (1000., 0.)]),
        ] {
            assert!(compare_preserving_crossings(
                &a,
                &bad,
                window(),
                2.4e-6,
                [&[], &[]],
                Some(timing.clone()),
                &[],
                &[pair]
            )
            .is_err());
        }
        assert!(compare_preserving_crossings(
            &a,
            &b,
            window(),
            1.2e-6,
            [&[0.], &[0.]],
            Some(timing),
            &[],
            &[pair]
        )
        .is_err());
    }

    #[test]
    fn separate_dips_gain_separate_timestamps_without_altering_values() {
        let a = dips(0., 1.2);
        let b = dips(0.4, 1.2);
        let result = compare(&a, &b, window(), 1.2e-6, [&[], &[]], None, &[]).unwrap();
        let report = result.subfeature_timing.unwrap();
        assert_eq!(report.turning_point_pairs_s.len(), 2);
        for p in report.turning_point_pairs_s {
            assert!((p[1] - p[0] - 0.4e-15).abs() < 1e-28);
        }
        assert!(result.maximum_smooth_difference_a < 0.05e-6);
        assert!(compare(&a, &dips(0.4, 2.4), window(), 2.4e-6, [&[], &[]], None, &[]).is_err());
        let zero = wave(&[(-1000., 0.), (1000., 0.)]);
        assert!(compare(&a, &zero, window(), 1.2e-6, [&[], &[]], None, &[]).is_err());
    }
    #[test]
    fn timing_cannot_cross_a_source_corner_or_exceed_the_limit() {
        let a = wave(&[
            (-1000., 0.),
            (-0.3, 0.),
            (-0.2, -1.2),
            (-0.1, 0.),
            (1000., 0.),
        ]);
        let b = wave(&[(-1000., 0.), (0.1, 0.), (0.2, -1.2), (0.3, 0.), (1000., 0.)]);
        assert!(compare(&a, &b, window(), 1.2e-6, [&[0.], &[0.]], None, &[]).is_err());
        assert!(compare(
            &dips(0., 1.2),
            &dips(110., 1.2),
            window(),
            1.2e-6,
            [&[], &[]],
            None,
            &[]
        )
        .is_err());
    }
    #[test]
    fn ties_opposite_directions_and_distant_candidates_have_no_partner() {
        assert_eq!(nearest((0., -1.), &[(-1e-15, -1.), (1e-15, -1.)]), None);
        assert_eq!(nearest((0., -1.), &[(0., 1.)]), None);
        assert_eq!(nearest((0., -1.), &[(101e-15, -1.)]), None);
        assert_eq!(nearest((0., -1.), &[(100e-15, -1.)]), Some(0));
    }
    #[test]
    fn slow_peaks_and_subthreshold_ripples_do_not_gain_landmarks() {
        let slow = wave(&[(-1000., 0.), (0., -10.), (1000., 0.)]);
        assert!(turning_points(&slow, window()).unwrap().is_empty());
        assert!(turning_points(&dips(0., 0.4), window()).unwrap().is_empty());
    }
    #[test]
    fn preserves_resolved_jump_checks() {
        let a = Curve::with_jumps(vec![
            Point::try_new(-1e-12, 0.).unwrap(),
            Point::try_new(0., 0.).unwrap(),
            Point::try_new(0., 2e-6).unwrap(),
            Point::try_new(1e-12, 2e-6).unwrap(),
        ])
        .unwrap();
        let b = Curve::with_jumps(vec![
            Point::try_new(-1e-12, 0.).unwrap(),
            Point::try_new(0., 0.).unwrap(),
            Point::try_new(0., 4e-6).unwrap(),
            Point::try_new(1e-12, 4e-6).unwrap(),
        ])
        .unwrap();
        assert!(compare(&a, &b, window(), 2e-6, [&[], &[]], None, &[]).is_err());
    }
    #[test]
    fn a_sharp_endpoint_on_a_long_drift_is_not_an_isolated_excursion() {
        let a = wave(&[
            (-1000., 2.),
            (-1., 0.8),
            (0., -0.4),
            (0.1, -0.2),
            (1., 0.2),
            (1000., 1.),
        ]);
        assert!(turning_points(&a, window()).unwrap().is_empty());
    }
    #[test]
    fn flat_extrema_are_ambiguous_and_feature_count_is_bounded() {
        let flat = wave(&[
            (-1000., 0.),
            (-0.1, 0.),
            (0., -1.2),
            (0.2, -1.2),
            (0.3, 0.),
            (1000., 0.),
        ]);
        assert!(turning_points(&flat, window()).unwrap().is_empty());
        let mut points = vec![(-1000., 0.)];
        for k in 0..70 {
            let t = k as f64 * 3.;
            points.extend([(t, 0.), (t + 0.1, -1.2), (t + 0.2, 0.)]);
        }
        points.push((1000., 0.));
        assert!(turning_points(&wave(&points), window()).is_err());
    }
}

// Only the ignored retained-trace harness can enable this comparison override.
// The old native profile remains responsible for checking archived deck/options.
#[cfg(test)]
pub(crate) mod replay_override {
    thread_local! {static ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };}
    pub(crate) fn enable() {
        ENABLED.with(|v| v.set(true));
    }
    pub(crate) fn enabled() -> bool {
        ENABLED.with(std::cell::Cell::get)
    }
}
