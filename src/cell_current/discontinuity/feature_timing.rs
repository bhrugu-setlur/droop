//! Independently locate the half-amplitude crossing of a raw current feature.
use super::*;

pub(super) fn retime(raw: &Curve, corners: &[f64], report: &mut Reconstruction) -> Result<()> {
    for feature in report.raw_excursions.iter_mut().flatten() {
        if corners.iter().any(|c| {
            feature.start_s - ESTIMATION_WIDTH_S <= *c && *c <= feature.end_s + ESTIMATION_WIDTH_S
        }) {
            continue;
        }
        if let Some(time) = crossing(raw, feature.start_s, feature.end_s)? {
            feature.crossing_time_s = Some(time);
        }
    }
    Ok(())
}

// Use the same independently detected interval and external 1 fs side stencils.
// The zero of raw - (left continuation + right continuation)/2 estimates a
// transition's center without consulting the other level or its error.
fn crossing(raw: &Curve, start: f64, end: f64) -> Result<Option<f64>> {
    let half = ESTIMATION_WIDTH_S / 2.0;
    let l = raw.value_at(start - half)?;
    let r = raw.value_at(end + half)?;
    let ls = (l - raw.value_at(start - ESTIMATION_WIDTH_S)?) / half;
    let rs = (raw.value_at(end + ESTIMATION_WIDTH_S)? - r) / half;
    let residual = |t: f64| -> Result<f64> {
        Ok(raw.value_at(t)? - (l + ls * (t - (start - half)) + r + rs * (t - (end + half))) / 2.0)
    };
    let mid = start + (end - start) / 2.0;
    let amplitude = r + rs * (mid - (end + half)) - l - ls * (mid - (start - half));
    if !amplitude.is_finite()
        || amplitude == 0.0
        || residual(start)? * amplitude.signum() > 0.0
        || residual(end)? * amplitude.signum() < 0.0
    {
        return Ok(None);
    }
    let mut times = vec![start];
    let lo = raw.points().partition_point(|p| p.t_s() <= start);
    let hi = raw.points().partition_point(|p| p.t_s() < end);
    times.extend(raw.points()[lo..hi].iter().map(|p| p.t_s()));
    times.push(end);
    let mut hits = Vec::new();
    for pair in times.windows(2) {
        let a = residual(pair[0])?;
        let b = residual(pair[1])?;
        if !a.is_finite() || !b.is_finite() {
            return Ok(None);
        }
        if a == 0.0 && b == 0.0 {
            return Ok(None);
        }
        if a == 0.0 {
            hits.push(pair[0]);
        }
        if b == 0.0 {
            hits.push(pair[1]);
        }
        if a * b < 0.0 {
            hits.push(pair[0] + (pair[1] - pair[0]) * (-a) / (b - a));
        }
    }
    hits.dedup();
    Ok((hits.len() == 1).then(|| hits[0]))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wave(points: &[(f64, f64)]) -> Curve {
        Curve::new(
            points
                .iter()
                .map(|(t, i)| Point::try_new(*t * 1e-15, *i * 1e-6).unwrap())
                .collect(),
        )
        .unwrap()
    }
    #[test]
    fn crossing_uses_amplitude_not_sampling_midpoint_and_tracks_translation() {
        let a = wave(&[
            (-3., 0.),
            (-0.2, 0.),
            (0., 0.),
            (0.05, 0.1),
            (0.2, 0.4),
            (0.8, 0.4),
            (3., 0.4),
        ]);
        let t = crossing(&a, -0.2e-15, 0.8e-15).unwrap().unwrap();
        assert!((t - 0.1e-15).abs() < 1e-28);
        let b = Curve::new(
            a.points()
                .iter()
                .map(|p| Point::try_new(p.t_s() + 20e-15, p.value()).unwrap())
                .collect(),
        )
        .unwrap();
        assert!((crossing(&b, 19.8e-15, 20.8e-15).unwrap().unwrap() - t - 20e-15).abs() < 1e-28);
    }
    #[test]
    fn crossing_rejects_multiple_crossings_and_flat_ambiguity() {
        let a = wave(&[
            (-3., 0.),
            (-0.2, 0.),
            (0., 0.),
            (0.1, 0.4),
            (0.2, 0.),
            (0.3, 0.4),
            (0.8, 0.4),
            (3., 0.4),
        ]);
        assert!(crossing(&a, -0.2e-15, 0.8e-15).unwrap().is_none());
        let flat = wave(&[(-3., 1.), (3., 1.)]);
        assert!(crossing(&flat, -0.2e-15, 0.8e-15).unwrap().is_none());
    }
    #[test]
    fn crossing_removes_a_linear_background() {
        let a = wave(&[
            (-3., 0.),
            (-0.2, 0.),
            (0., 0.),
            (0.05, 0.1),
            (0.2, 0.4),
            (0.8, 0.4),
            (3., 0.4),
        ]);
        let b = Curve::new(
            a.points()
                .iter()
                .map(|p| Point::try_new(p.t_s(), p.value() + 2e8 * p.t_s()).unwrap())
                .collect(),
        )
        .unwrap();
        assert!((crossing(&b, -0.2e-15, 0.8e-15).unwrap().unwrap() - 0.1e-15).abs() < 1e-28);
    }
    #[test]
    fn paired_crossings_align_overlapping_features_and_preserve_shape_rejection() {
        let a = wave(&[
            (-1000., 0.),
            (0., 0.),
            (0.05, 0.2),
            (0.2, 0.8),
            (1000., 0.8),
        ]);
        let b = wave(&[
            (-1000., 0.),
            (0.05, 0.),
            (0.10, 0.2),
            (0.25, 0.8),
            (1000., 0.8),
        ]);
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        let result = compare_with_feature_crossings(&a, &b, window, 0.8e-6, [&[], &[]]).unwrap();
        let timing = result.raw_excursion_timing.unwrap();
        assert_eq!(timing.matched_anchor_times_s.len(), 1);
        assert!((timing.maximum_applied_time_difference_s - 0.05e-15).abs() < 1e-28);
        // Window endpoints stay fixed, so the map stretches each side slightly.
        let prior =
            compare_with_wide_feature_alignment(&a, &b, window, 0.8e-6, [&[], &[]]).unwrap();
        assert!(result.maximum_smooth_difference_a < prior.maximum_smooth_difference_a / 100.0);
        let bad = wave(&[
            (-1000., 0.),
            (0.05, 0.),
            (0.10, 0.2),
            (0.25, 3.),
            (1000., 3.),
        ]);
        assert!(compare_with_feature_crossings(&a, &bad, window, 3e-6, [&[], &[]]).is_err());
    }

    #[test]
    fn source_corner_inside_a_side_stencil_does_not_gain_a_crossing() {
        let raw = wave(&[
            (-3., 0.),
            (-0.2, 0.),
            (0., 0.),
            (0.2, 0.4),
            (0.8, 0.4),
            (3., 0.4),
        ]);
        let mut report = Reconstruction {
            raw_excursions: Some(vec![RawExcursion {
                retained_corner_overrun: false,
                start_s: -0.2e-15,
                end_s: 0.8e-15,
                estimation_time_s: 0.3e-15,
                estimated_amplitude_a: 0.4e-6,
                crossing_time_s: None,
            }]),
            jumps: vec![],
            absolute_residual_charge_c: 0.,
            signed_residual_charge_c: 0.,
            maximum_residual_current_a: 0.,
        };
        retime(&raw, &[-0.8e-15], &mut report).unwrap();
        assert_eq!(report.raw_excursions.unwrap()[0].crossing_time_s, None);
    }
}
