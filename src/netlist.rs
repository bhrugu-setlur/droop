pub type NodeId = usize;
pub const GROUND: NodeId = 0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    pub i_initial: f64,
    pub i_peak: f64,
    pub delay: f64,
    pub rise: f64,
    pub fall: f64,
    pub width: f64,
    pub period: f64,
}

impl Pulse {
    /// Current at time `t`, following ngspice PULSE semantics: hold at
    /// `i_initial` until `delay`, ramp over `rise`, hold `i_peak` for `width`,
    /// ramp down over `fall`, then rest until the period repeats.
    pub fn at(&self, t: f64) -> f64 {
        let t = if self.period > 0.0 && t >= self.delay {
            self.delay + (t - self.delay) % self.period
        } else {
            t
        };
        let rise_end = self.delay + self.rise;
        let flat_end = rise_end + self.width;
        let fall_end = flat_end + self.fall;
        if t < self.delay {
            self.i_initial
        } else if t < rise_end {
            let f = (t - self.delay) / self.rise;
            self.i_initial + f * (self.i_peak - self.i_initial)
        } else if t < flat_end {
            self.i_peak
        } else if t < fall_end {
            let f = (t - flat_end) / self.fall;
            self.i_peak + f * (self.i_initial - self.i_peak)
        } else {
            self.i_initial
        }
    }
}

/// Piecewise-linear current waveform with ngspice PWL semantics: linear between
/// points, the first value before the first point and the last value after the
/// last point. Times must be finite and strictly increasing. Repeated times
/// (instant jumps) are rejected: ngspice only warns about them and does not
/// document what it then does, so a deck must spell each jump out as a ramp.
#[derive(Debug, Clone, PartialEq)]
pub struct Pwl {
    points: Vec<(f64, f64)>,
}

impl Pwl {
    pub fn new(points: Vec<(f64, f64)>) -> Result<Self, String> {
        if points.is_empty() {
            return Err("PWL needs at least one time/current pair".into());
        }
        for (index, &(time, current)) in points.iter().enumerate() {
            if !time.is_finite() || !current.is_finite() {
                return Err(format!("PWL point {index} is not finite"));
            }
            if index > 0 && time <= points[index - 1].0 {
                return Err(format!(
                    "PWL time {time:e} at point {index} is not after the previous time"
                ));
            }
        }
        Ok(Self { points })
    }

    pub fn points(&self) -> &[(f64, f64)] {
        &self.points
    }

    /// Current at time `t`.
    pub fn at(&self, t: f64) -> f64 {
        let points = &self.points;
        let (first, last) = (points[0], points[points.len() - 1]);
        if t <= first.0 {
            return first.1;
        }
        if t >= last.0 {
            return last.1;
        }
        // First point strictly after `t`; it exists and is not the first point.
        let next = points.partition_point(|&(time, _)| time <= t);
        let (t0, i0) = points[next - 1];
        let (t1, i1) = points[next];
        i0 + (t - t0) / (t1 - t0) * (i1 - i0)
    }

    /// Exact charge (integral of current) over `[start, end]`, in coulombs.
    /// The waveform is linear between breakpoints, so the trapezoid rule on
    /// each breakpoint-to-breakpoint piece is exact.
    pub fn charge(&self, start: f64, end: f64) -> f64 {
        if end <= start {
            return 0.0;
        }
        let points = &self.points;
        let mut next = points.partition_point(|&(time, _)| time <= start);
        let (mut from, mut from_current) = (start, self.at(start));
        let mut total = 0.0;
        while from < end {
            let to = points.get(next).map_or(end, |&(time, _)| time.min(end));
            let to_current = self.at(to);
            total += 0.5 * (from_current + to_current) * (to - from);
            (from, from_current) = (to, to_current);
            next += 1;
        }
        total
    }

    /// Mean current over `[start, end]`; the point value when the interval is empty.
    pub fn mean(&self, start: f64, end: f64) -> f64 {
        if end > start {
            self.charge(start, end) / (end - start)
        } else {
            self.at(start)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Resistor {
        name: String,
        a: NodeId,
        b: NodeId,
        ohms: f64,
    },
    Capacitor {
        name: String,
        a: NodeId,
        b: NodeId,
        farads: f64,
    },
    CurrentSource {
        name: String,
        pos: NodeId,
        neg: NodeId,
        pulse: Pulse,
    },
    /// Current source following a piecewise-linear waveform. Transient steps
    /// apply its exact mean current over each step, so every step removes the
    /// waveform's charge exactly; PULSE sources keep their end-of-step sample.
    PwlCurrentSource {
        name: String,
        pos: NodeId,
        neg: NodeId,
        waveform: Pwl,
    },
    VoltageSource {
        name: String,
        pos: NodeId,
        neg: NodeId,
        volts: f64,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Netlist {
    pub elements: Vec<Element>,
    pub node_names: Vec<String>,
}

impl Netlist {
    pub fn node_count(&self) -> usize {
        self.node_names.len()
    }
    pub fn node_id(&self, name: &str) -> Option<NodeId> {
        self.node_names.iter().position(|n| n == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_a_pulse() -> Pulse {
        // PULSE(0 0.1 200p 100p 100p 300p 2n)
        Pulse {
            i_initial: 0.0,
            i_peak: 0.1,
            delay: 200e-12,
            rise: 100e-12,
            fall: 100e-12,
            width: 300e-12,
            period: 2e-9,
        }
    }

    #[test]
    fn pulse_is_flat_before_the_delay() {
        assert_eq!(fixture_a_pulse().at(0.0), 0.0);
        assert_eq!(fixture_a_pulse().at(199e-12), 0.0);
    }

    #[test]
    fn pulse_ramps_linearly_then_holds_then_falls() {
        let p = fixture_a_pulse();
        assert!((p.at(250e-12) - 0.05).abs() < 1e-15, "mid-rise");
        assert!((p.at(400e-12) - 0.10).abs() < 1e-15, "plateau");
        assert!((p.at(650e-12) - 0.05).abs() < 1e-15, "mid-fall");
        assert!((p.at(800e-12) - 0.00).abs() < 1e-15, "returned to rest");
    }

    #[test]
    fn pulse_repeats_each_period() {
        let p = fixture_a_pulse();
        assert!((p.at(400e-12 + 2e-9) - 0.10).abs() < 1e-15);
    }

    fn close(actual: f64, expected: f64) {
        let scale = expected.abs().max(1e-30);
        assert!(
            ((actual - expected) / scale).abs() < 1e-12,
            "got {actual:e}, expected {expected:e}"
        );
    }

    fn three_point_pwl() -> Pwl {
        // 0 until 1 ps, up to 2 mA at 3 ps, down to -1 mA at 4 ps, then held.
        Pwl::new(vec![(1e-12, 0.0), (3e-12, 2e-3), (4e-12, -1e-3)]).unwrap()
    }

    #[test]
    fn pwl_holds_its_end_values_and_interpolates_between_points() {
        let pwl = three_point_pwl();
        assert_eq!(pwl.at(0.0), 0.0);
        assert_eq!(pwl.at(1e-12), 0.0);
        close(pwl.at(2e-12), 1e-3);
        close(pwl.at(3.5e-12), 0.5e-3);
        assert_eq!(pwl.at(4e-12), -1e-3);
        assert_eq!(pwl.at(9e-12), -1e-3);
    }

    #[test]
    fn pwl_charge_is_exact_over_whole_and_partial_segments() {
        let pwl = three_point_pwl();
        // 1-3 ps triangle 2 fC, 3-4 ps mean 0.5 mA gives 0.5 fC, 4-5 ps -1 fC.
        close(pwl.charge(0.0, 5e-12), 1.5e-15);
        // 2-3 ps mean 1.5 mA gives 1.5 fC; 3-3.5 ps mean 1.25 mA gives 0.625 fC.
        close(pwl.charge(2e-12, 3.5e-12), 2.125e-15);
        close(
            pwl.charge(0.0, 2.7e-12) + pwl.charge(2.7e-12, 5e-12),
            pwl.charge(0.0, 5e-12),
        );
        // A spike shorter than the interval still contributes all its charge.
        let spike = Pwl::new(vec![(0.2e-12, 0.0), (0.4e-12, 1e-3), (0.6e-12, 0.0)]).unwrap();
        close(spike.charge(0.0, 1e-12), 0.2e-15);
        close(spike.mean(0.0, 1e-12), 0.2e-3);
        assert_eq!(pwl.charge(3e-12, 3e-12), 0.0);
        assert_eq!(pwl.mean(2e-12, 2e-12), pwl.at(2e-12));
    }

    #[test]
    fn pwl_rejects_empty_repeated_decreasing_or_non_finite_points() {
        assert!(Pwl::new(vec![]).is_err());
        assert!(Pwl::new(vec![(0.0, 1.0), (0.0, 2.0)]).is_err());
        assert!(Pwl::new(vec![(1.0, 1.0), (0.5, 2.0)]).is_err());
        assert!(Pwl::new(vec![(0.0, f64::NAN)]).is_err());
        assert!(Pwl::new(vec![(f64::INFINITY, 0.0)]).is_err());
    }
}
