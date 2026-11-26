//! Continuous moving-average metrics for the proposed discontinuous acceptance
//! route. This arithmetic does not admit a native run or change its CLI guard.

use super::{ensure_coverage, validate_finite, CompensatedSum};
use crate::cell_current::{Curve, Endpoints, Error, Result, Window};

pub(crate) const AVERAGE_WIDTH_S: f64 = 10e-12;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub(crate) struct AveragedPeaks {
    pub maximum_difference_a: f64,
    pub difference_center_s: f64,
    pub reference_peak_excess_a: f64,
    pub reference_peak_center_s: f64,
}

/// Prefix integrals retain one-sided jumps without assigning them finite area.
struct Integral<'a> {
    curve: &'a Curve,
    charge: Vec<f64>,
}

impl<'a> Integral<'a> {
    fn new(curve: &'a Curve) -> Result<Self> {
        let mut total = CompensatedSum::default();
        let mut charge = vec![0.0];
        for pair in curve.points().windows(2) {
            let width = pair[1].t_s() - pair[0].t_s();
            // Halving before addition also handles finite, same-sign peaks
            // whose sum would overflow before multiplication by duration.
            let area = (0.5 * pair[0].value() + 0.5 * pair[1].value()) * width;
            total.add(area, "moving-average prefix charge")?;
            charge.push(total.value());
        }
        Ok(Self { curve, charge })
    }

    fn at(&self, t: f64) -> Result<f64> {
        let points = self.curve.points();
        let right = points.partition_point(|p| p.t_s() <= t);
        if right == 0 || t > points.last().unwrap().t_s() {
            return Err(Error::numeric(
                "moving-average endpoint is outside the curve",
            ));
        }
        let i = right - 1;
        if points[i].t_s() == t {
            return Ok(self.charge[i]);
        }
        let x = t - points[i].t_s();
        let value = self.curve.value_at(t)?;
        let charge = self.charge[i] + (0.5 * points[i].value() + 0.5 * value) * x;
        validate_finite(charge, "moving-average charge")?;
        Ok(charge)
    }

    fn average(&self, center: f64, domain: Window) -> Result<f64> {
        // The endpoint centers are constructed from the observation bounds.
        // Restore those exact bounds rather than letting a round-trip +/-half
        // place an endpoint one representable time outside its legal window.
        let half = AVERAGE_WIDTH_S / 2.0;
        let left = if center == domain.start_s() + half {
            domain.start_s()
        } else {
            (center - half).max(domain.start_s())
        };
        let right = if center == domain.end_s() - half {
            domain.end_s()
        } else {
            (center + half).min(domain.end_s())
        };
        let value = (self.at(right)? - self.at(left)?) / AVERAGE_WIDTH_S;
        validate_finite(value, "moving-average current")?;
        Ok(value)
    }

    fn derivative(&self, center: f64, domain: Window) -> Result<f64> {
        let half = AVERAGE_WIDTH_S / 2.0;
        let left = (center - half).max(domain.start_s());
        let right = (center + half).min(domain.end_s());
        let value = (self.curve.value_at(right)? - self.curve.value_at(left)?) / AVERAGE_WIDTH_S;
        validate_finite(value, "moving-average derivative")?;
        Ok(value)
    }

    fn second_derivative(&self, center: f64, domain: Window) -> Result<f64> {
        let half = AVERAGE_WIDTH_S / 2.0;
        let slope = |t: f64| -> Result<f64> {
            let points = self.curve.points();
            let right = points.partition_point(|p| p.t_s() <= t);
            if right == 0 || right == points.len() {
                return Err(Error::numeric(
                    "moving-average slope is outside an open segment",
                ));
            }
            let (a, b) = (points[right - 1], points[right]);
            let value = (b.value() - a.value()) / (b.t_s() - a.t_s());
            validate_finite(value, "moving-average segment slope")?;
            Ok(value)
        };
        let left = (center - half).max(domain.start_s());
        let right = (center + half).min(domain.end_s());
        let value = (slope(right)? - slope(left)?) / AVERAGE_WIDTH_S;
        validate_finite(value, "moving-average second derivative")?;
        Ok(value)
    }
}

/// Maximize over all centers whose entire 10 ps window is in `observation`.
/// On intervals between shifted current knots a moving average is quadratic.
/// Endpoints and derivative roots therefore suffice; a center-time step
/// baseline contributes two limits at zero to the reference denominator.
///
/// This is floating-point evaluation of represented curves, not a bound on
/// simulator/reconstruction error. Those require separate reference checks.
pub(crate) fn continuous_peaks(
    prediction: &Curve,
    reference: &Curve,
    endpoints: Endpoints,
    observation: Window,
) -> Result<AveragedPeaks> {
    ensure_coverage(prediction, observation, "moving-average prediction")?;
    ensure_coverage(reference, observation, "moving-average reference")?;
    let half = AVERAGE_WIDTH_S / 2.0;
    let start = observation.start_s() + half;
    let end = observation.end_s() - half;
    if start > end
        || start <= observation.start_s()
        || end >= observation.end_s()
        || !start.is_finite()
        || !end.is_finite()
    {
        return Err(Error::numeric(
            "observation cannot represent a complete 10 ps average",
        ));
    }
    let predicted = Integral::new(prediction)?;
    let reference = Integral::new(reference)?;
    let mut knots = vec![start, end];
    for curve in [prediction, reference.curve] {
        for point in curve.points() {
            for time in [point.t_s() - half, point.t_s() + half] {
                if time >= start && time <= end {
                    knots.push(time);
                }
            }
        }
    }
    if start <= 0.0 && 0.0 <= end {
        knots.push(0.0);
    }
    knots.sort_by(f64::total_cmp);
    knots.dedup_by(|a, b| *a == *b);
    let mut candidates = knots.clone();
    for pair in knots.windows(2) {
        let middle = pair[0] + (pair[1] - pair[0]) / 2.0;
        if middle <= pair[0] || middle >= pair[1] {
            continue;
        }
        let ref_d = reference.derivative(middle, observation)?;
        let ref_dd = reference.second_derivative(middle, observation)?;
        let pred_d = predicted.derivative(middle, observation)?;
        let pred_dd = predicted.second_derivative(middle, observation)?;
        for (d, dd) in [(ref_d, ref_dd), (pred_d - ref_d, pred_dd - ref_dd)] {
            validate_finite(d, "moving-average stationary derivative")?;
            validate_finite(dd, "moving-average stationary curvature")?;
            if dd != 0.0 {
                let root = middle - d / dd;
                if root.is_finite() && root > pair[0] && root < pair[1] {
                    candidates.push(root);
                }
            }
        }
    }
    candidates.sort_by(f64::total_cmp);
    candidates.dedup_by(|a, b| *a == *b);
    let mut peaks = AveragedPeaks {
        maximum_difference_a: 0.0,
        difference_center_s: start,
        reference_peak_excess_a: 0.0,
        reference_peak_center_s: start,
    };
    for center in candidates {
        let observed = reference.average(center, observation)?;
        let difference = (predicted.average(center, observation)? - observed).abs();
        validate_finite(difference, "maximum averaged-current difference")?;
        if difference > peaks.maximum_difference_a {
            peaks.maximum_difference_a = difference;
            peaks.difference_center_s = center;
        }
        let baseline = if center < 0.0 {
            endpoints.initial_a()
        } else {
            endpoints.final_a()
        };
        for base in [
            baseline,
            if center == 0.0 && start < 0.0 {
                endpoints.initial_a()
            } else {
                baseline
            },
        ] {
            let excursion = (observed - base).abs();
            validate_finite(excursion, "maximum averaged reference excursion")?;
            if excursion > peaks.reference_peak_excess_a {
                peaks.reference_peak_excess_a = excursion;
                peaks.reference_peak_center_s = center;
            }
        }
    }
    Ok(peaks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::Point;

    const W: f64 = AVERAGE_WIDTH_S;

    fn curve(points: &[(f64, f64)]) -> Curve {
        Curve::with_jumps(
            points
                .iter()
                .map(|&(t, y)| Point::try_new(t * W, y).unwrap())
                .collect(),
        )
        .unwrap()
    }
    fn window() -> Window {
        Window::try_new(-3.0 * W, 3.0 * W).unwrap()
    }
    fn zero() -> Curve {
        curve(&[(-3.0, 0.0), (3.0, 0.0)])
    }
    fn endpoints(a: f64, b: f64) -> Endpoints {
        Endpoints::try_new(a, b).unwrap()
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 2e-12 * b.abs().max(1.0), "{a} != {b}");
    }

    #[test]
    fn finds_interior_quadratic_maximum_between_shifted_knots() {
        let center = 0.0137;
        let reference = curve(&[
            (-3.0, 0.0),
            (center - 1.0, 0.0),
            (center, 2.0),
            (center + 1.0, 0.0),
            (3.0, 0.0),
        ]);
        let p = continuous_peaks(&zero(), &reference, endpoints(0.0, 0.0), window()).unwrap();
        close(p.maximum_difference_a, 1.5);
        close(p.reference_peak_excess_a, 1.5);
        assert!((p.difference_center_s - center * W).abs() < 1e-23);
    }

    #[test]
    fn handles_jumps_and_narrow_features_without_center_sampling() {
        let reference = curve(&[
            (-3.0, 0.0),
            (-0.1, 0.0),
            (-0.1, 2.0),
            (0.2, 2.0),
            (0.2, 0.0),
            (3.0, 0.0),
        ]);
        let p = continuous_peaks(&zero(), &reference, endpoints(0.0, 0.0), window()).unwrap();
        close(p.maximum_difference_a, 0.6);
        close(p.reference_peak_excess_a, 0.6);
    }

    #[test]
    fn maximizes_signed_difference_independently_of_reference_peak() {
        let reference = curve(&[(-3.0, -1.0), (3.0, -1.0)]);
        let prediction = curve(&[(-3.0, 2.0), (3.0, 2.0)]);
        let p = continuous_peaks(&prediction, &reference, endpoints(-1.0, -1.0), window()).unwrap();
        close(p.maximum_difference_a, 3.0);
        close(p.reference_peak_excess_a, 0.0);
    }

    #[test]
    fn uses_both_baseline_limits_at_zero() {
        let reference = curve(&[(-3.0, 1.0), (0.0, 1.0), (0.0, 3.0), (3.0, 3.0)]);
        let p = continuous_peaks(&reference, &reference, endpoints(1.0, 3.0), window()).unwrap();
        close(p.maximum_difference_a, 0.0);
        assert_eq!(p.difference_center_s, window().start_s() + W / 2.0);
        close(p.reference_peak_excess_a, 1.0);
        assert_eq!(p.reference_peak_center_s, 0.0);
    }

    #[test]
    fn accepts_exactly_one_complete_averaging_window() {
        let c = curve(&[(-0.5, 1.0), (0.5, 1.0)]);
        let w = Window::try_new(-W / 2.0, W / 2.0).unwrap();
        let p = continuous_peaks(&c, &c, endpoints(0.0, 0.0), w).unwrap();
        close(p.reference_peak_excess_a, 1.0);
        assert_eq!(p.reference_peak_center_s, 0.0);
    }

    #[test]
    fn excludes_baseline_limit_outside_the_legal_center_domain() {
        let c = curve(&[(-0.5, 3.0), (3.0, 3.0)]);
        let w = Window::try_new(-W / 2.0, 3.0 * W).unwrap();
        let p = continuous_peaks(&c, &c, endpoints(1.0, 3.0), w).unwrap();
        close(p.reference_peak_excess_a, 0.0);
    }

    #[test]
    fn refuses_incomplete_coverage_short_or_unrepresentable_windows() {
        assert!(continuous_peaks(
            &zero(),
            &zero(),
            endpoints(0.0, 0.0),
            Window::try_new(-4.0 * W, 3.0 * W).unwrap()
        )
        .is_err());
        assert!(continuous_peaks(
            &zero(),
            &zero(),
            endpoints(0.0, 0.0),
            Window::try_new(0.0, 0.9 * W).unwrap()
        )
        .is_err());
        let c = Curve::new(vec![
            Point::try_new(1e20, 0.0).unwrap(),
            Point::try_new(1e20 + 1e6, 0.0).unwrap(),
        ])
        .unwrap();
        assert!(continuous_peaks(
            &c,
            &c,
            endpoints(0.0, 0.0),
            Window::try_new(1e20, 1e20 + 1e6).unwrap()
        )
        .is_err());
    }

    #[test]
    fn rejects_nonfinite_metric_arithmetic() {
        let a = curve(&[(-3.0, 1e308), (3.0, 1e308)]);
        let b = curve(&[(-3.0, -1e308), (3.0, -1e308)]);
        assert!(continuous_peaks(&a, &b, endpoints(0.0, 0.0), window()).is_err());
    }

    #[test]
    fn continuous_maximum_agrees_with_dense_independent_integrals() {
        let mut seed = 17_u64;
        let mut random = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 32) as f64 / u32::MAX as f64 - 0.5) * 2e-4
        };
        for _ in 0..8 {
            let mut make = || {
                let mut points = vec![(-3.0, random())];
                for i in 1..12 {
                    let time = -3.0 + i as f64 / 2.0;
                    points.push((time, random()));
                    if i % 3 == 0 {
                        points.push((time, random()));
                    }
                }
                points.push((3.0, random()));
                curve(&points)
            };
            let prediction = make();
            let reference = make();
            let endpoints = endpoints(2e-6, -3e-6);
            let peaks = continuous_peaks(&prediction, &reference, endpoints, window()).unwrap();
            let (mut sampled_difference, mut sampled_reference) = (0.0_f64, 0.0_f64);
            let steps = 4000;
            for i in 0..=steps {
                let center = -2.5 * W + i as f64 * 5.0 * W / steps as f64;
                let w = Window::try_new(
                    (center - W / 2.0).max(window().start_s()),
                    (center + W / 2.0).min(window().end_s()),
                )
                .unwrap();
                // Curve::integral scans clipped segments directly and does
                // not share the prefix/root implementation under test.
                let p = prediction.integral(w).unwrap() / W;
                let r = reference.integral(w).unwrap() / W;
                let base = if center < 0.0 {
                    endpoints.initial_a()
                } else {
                    endpoints.final_a()
                };
                sampled_difference = sampled_difference.max((p - r).abs());
                sampled_reference = sampled_reference.max((r - base).abs());
            }
            assert!(peaks.maximum_difference_a + 1e-15 >= sampled_difference);
            assert!(peaks.reference_peak_excess_a + 1e-15 >= sampled_reference);
            // |d average / dt| <= 2 * max|I| / W. With |I|<=1e-4
            // each difference peak is within this dense-grid Lipschitz bound.
            let bound = 4e-4 / W * (5.0 * W / steps as f64);
            assert!(peaks.maximum_difference_a - sampled_difference <= bound);
            assert!(peaks.reference_peak_excess_a - sampled_reference <= bound);
        }
    }
}
