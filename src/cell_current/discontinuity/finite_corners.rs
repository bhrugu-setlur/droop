//! Keep an independently detected corner overrun raw under the recovery profile.
use super::*;

/// A narrow cluster which overlaps exactly one prescribed corner band but
/// cannot fit inside it stays raw rather than being reconstructed as a jump. The
/// corner remains the fixed landmark; no pairwise error selects this policy.
pub(super) fn classify(
    raw: &Curve,
    start: f64,
    end: f64,
    corners: &[f64],
) -> Result<Option<RawExcursion>> {
    if end - start > ESTIMATION_WIDTH_S || cluster_time(start, end, corners).is_ok() {
        return Ok(None);
    }
    let half = ESTIMATION_WIDTH_S / 2.0;
    let mut associated = corners
        .iter()
        .copied()
        .filter(|c| start <= c + half && end >= c - half);
    let Some(corner) = associated.next() else {
        return Ok(None);
    };
    if associated.next().is_some() {
        return Ok(None); // Preserve the original ambiguity refusal.
    }
    Ok(Some(RawExcursion {
        retained_corner_overrun: true,
        start_s: start,
        end_s: end,
        estimation_time_s: corner,
        estimated_amplitude_a: raw.value_at(end)? - raw.value_at(start)?,
        crossing_time_s: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wave(shift: f64, amplitude: f64) -> Curve {
        Curve::new(
            [
                (-1e-12, 0.),
                (shift, 0.),
                (shift + 0.8e-15, amplitude),
                (1e-12, amplitude),
            ]
            .into_iter()
            .map(|(t, i)| Point::try_new(t, i).unwrap())
            .collect(),
        )
        .unwrap()
    }
    #[test]
    fn finite_corners_keep_raw_charge_fixed_anchor_and_report_activation() {
        let raw = wave(0., 2e-6);
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        assert!(reconstruct_with_feature_crossings(&raw, window, &[0.]).is_err());
        let (represented, report) = reconstruct_with_finite_corners(&raw, window, &[0.]).unwrap();
        assert_eq!(represented, raw);
        assert_eq!(
            represented.integral(window).unwrap(),
            raw.integral(window).unwrap()
        );
        assert!(report.jumps.is_empty());
        assert_eq!(report.absolute_residual_charge_c, 0.);
        let feature = &report.raw_excursions.as_ref().unwrap()[0];
        assert_eq!(feature.estimation_time_s, 0.);
        assert_eq!(feature.crossing_time_s, None);
        assert!(feature.retained_corner_overrun);
        assert_eq!(
            serde_json::to_value(report).unwrap()["raw_excursions"][0]["retained_corner_overrun"],
            true
        );
    }
    #[test]
    fn finite_corners_reject_ambiguous_support_shape_and_excess_timing_shift() {
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        assert!(reconstruct_with_finite_corners(&wave(0., 2e-6), window, &[0., 0.2e-15]).is_err());
        assert!(compare_with_finite_corners(
            &wave(0., 2e-6),
            &wave(0., 4e-6),
            window,
            2e-6,
            [&[0.], &[0.]]
        )
        .is_err());
        let shifted = 2e-13;
        assert!(compare_with_finite_corners(
            &wave(0., 2e-6),
            &wave(shifted, 2e-6),
            window,
            2e-6,
            [&[0.], &[shifted]]
        )
        .is_err());
        // Same raw shape with an allowed prescribed translation remains comparable.
        let shifted = 5e-14;
        let pair = compare_with_finite_corners(
            &wave(0., 2e-6),
            &wave(shifted, 2e-6),
            window,
            2e-6,
            [&[0.], &[shifted]],
        )
        .unwrap();
        assert!(pair.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
    }
    #[test]
    fn finite_corners_leave_existing_valid_jump_bytes_unchanged() {
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        let raw = wave(0., 2e-6);
        let old = reconstruct_with_feature_crossings(&raw, window, &[0.4e-15]).unwrap();
        let new = reconstruct_with_finite_corners(&raw, window, &[0.4e-15]).unwrap();
        assert_eq!(old, new);
        assert!(!serde_json::to_string(&new.1)
            .unwrap()
            .contains("retained_corner_overrun"));
    }
}
