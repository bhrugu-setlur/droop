//! Opt-in offline prototype. Corner-overrun clusters retain every raw
//! sample; this module is not compiled into the native runner.
use super::*;
use std::cell::Cell;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
}

pub(crate) struct Reset(bool);

impl Drop for Reset {
    fn drop(&mut self) {
        ENABLED.with(|flag| flag.set(self.0));
    }
}

pub(crate) fn enable() -> Reset {
    Reset(ENABLED.with(|flag| flag.replace(true)))
}

pub(super) fn enabled() -> bool {
    ENABLED.with(Cell::get)
}

pub(super) use super::finite_corners::classify;

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(amplitude: f64) -> Curve {
        Curve::new(
            [
                (-1e-12, 0.),
                (0., 0.),
                (0.8e-15, amplitude),
                (1e-12, amplitude),
            ]
            .into_iter()
            .map(|(t, i)| Point::try_new(t, i).unwrap())
            .collect(),
        )
        .unwrap()
    }

    #[test]
    fn finite_corner_prototype_keeps_samples_and_fixed_corner() {
        let raw = wave(2e-6);
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        assert!(reconstruct_with_feature_crossings(&raw, window, &[0.]).is_err());
        {
            let _guard = enable();
            let (represented, report) =
                reconstruct_with_feature_crossings(&raw, window, &[0.]).unwrap();
            assert_eq!(represented, raw);
            assert!(report.jumps.is_empty());
            assert_eq!(report.absolute_residual_charge_c, 0.);
            let features = report.raw_excursions.unwrap();
            assert_eq!(features.len(), 1);
            assert_eq!(features[0].estimation_time_s, 0.);
            assert_eq!(features[0].crossing_time_s, None);
        }
        assert!(reconstruct_with_feature_crossings(&raw, window, &[0.]).is_err());
    }

    #[test]
    fn finite_corner_prototype_preserves_shape_and_ambiguity_rejections() {
        let _guard = enable();
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        assert!(compare_with_feature_crossings(
            &wave(2e-6),
            &wave(4e-6),
            window,
            2e-6,
            [&[0.], &[0.]]
        )
        .is_err());
        assert!(reconstruct_with_feature_crossings(&wave(2e-6), window, &[0., 0.2e-15]).is_err());
    }

    #[test]
    fn finite_corner_prototype_does_not_reclassify_valid_jump_support() {
        let raw = wave(2e-6);
        assert!(classify(&raw, 0., 0.8e-15, &[0.4e-15]).unwrap().is_none());
        assert!(classify(&raw, 0., 0.8e-15, &[]).unwrap().is_none());
        assert!(classify(&raw, 0., 1.1e-15, &[0.]).unwrap().is_none());
    }
    #[test]
    fn finite_corner_prototype_retains_subthreshold_step_and_ramp() {
        let raw = Curve::new(
            [
                (-1e-12, 0.),
                (0., 0.),
                (0.001e-15, 0.99e-6),
                (0.1e-15, 1.022e-6),
                (0.4e-15, 1.118e-6),
                (0.8e-15, 1.246e-6),
                (1e-12, 1.246e-6),
            ]
            .into_iter()
            .map(|(t, i)| Point::try_new(t, i).unwrap())
            .collect(),
        )
        .unwrap();
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        assert!(reconstruct_with_feature_crossings(&raw, window, &[0.]).is_err());
        let _guard = enable();
        let (represented, report) =
            reconstruct_with_feature_crossings(&raw, window, &[0.]).unwrap();
        assert_eq!(represented, raw);
        assert!(report.jumps.is_empty());
        assert_eq!(report.absolute_residual_charge_c, 0.);
        assert_eq!(report.raw_excursions.unwrap()[0].estimation_time_s, 0.);
    }

    #[test]
    fn finite_corner_prototype_leaves_existing_representations_identical() {
        let window = Window::try_new(-1e-12, 1e-12).unwrap();
        for (end, corner) in [(0.8e-15, 0.4e-15), (1.2e-15, 0.)] {
            let raw = Curve::new(
                [(-1e-12, 0.), (0., 0.), (end, 2e-6), (1e-12, 2e-6)]
                    .into_iter()
                    .map(|(t, i)| Point::try_new(t, i).unwrap())
                    .collect(),
            )
            .unwrap();
            let before = reconstruct_with_feature_crossings(&raw, window, &[corner]).unwrap();
            let _guard = enable();
            let after = reconstruct_with_feature_crossings(&raw, window, &[corner]).unwrap();
            assert_eq!(before, after);
        }
    }
}
