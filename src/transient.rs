use crate::mna::{
    factor, layout, node_row, solve_factored, stamp_static, stamp_step_current_rhs, validate_rhs,
    MnaError, MnaLayout, SparseLu,
};
use crate::netlist::{Element, Netlist};
use faer::sparse::Triplet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransientConfig {
    pub step_ps: u64,
    pub stop_ps: u64,
}

pub const GATE_CONFIG: TransientConfig = TransientConfig {
    step_ps: 1,
    stop_ps: 1500,
};

impl TransientConfig {
    pub fn new(step_ps: u64, stop_ps: u64) -> Result<Self, MnaError> {
        if step_ps == 0 {
            return Err(MnaError::InvalidConfig(
                "step_ps must be greater than zero".into(),
            ));
        }
        if !stop_ps.is_multiple_of(step_ps) {
            return Err(MnaError::InvalidConfig(
                "stop_ps must be divisible by step_ps".into(),
            ));
        }
        let sample_count = (stop_ps / step_ps)
            .checked_add(1)
            .and_then(|count| usize::try_from(count).ok());
        if sample_count.is_none() {
            return Err(MnaError::InvalidConfig(
                "transient sample count cannot be represented".into(),
            ));
        }
        Ok(Self { step_ps, stop_ps })
    }

    pub fn sample_count(self) -> usize {
        if self.step_ps == 0 {
            return 0;
        }
        (self.stop_ps / self.step_ps)
            .checked_add(1)
            .and_then(|count| usize::try_from(count).ok())
            .unwrap_or(0)
    }

    pub fn time_ps(self, sample: usize) -> Option<u64> {
        (self.step_ps != 0 && sample < self.sample_count()).then(|| sample as u64 * self.step_ps)
    }

    pub fn step_seconds(self) -> f64 {
        self.step_ps as f64 * 1e-12
    }
}

pub struct TransientSolver<'a> {
    net: &'a Netlist,
    config: TransientConfig,
    layout: MnaLayout,
    factor: Option<SparseLu>,
    base_rhs: Vec<f64>,
    cap_over_h: Vec<f64>,
    initial: Vec<f64>,
}

impl<'a> TransientSolver<'a> {
    pub fn new(net: &'a Netlist, config: TransientConfig) -> Result<Self, MnaError> {
        let config = TransientConfig::new(config.step_ps, config.stop_ps)?;
        let layout = layout(net);
        let (mut triplets, base_rhs) = stamp_static(net, layout)?;
        let mut cap_over_h = vec![0.0; layout.node_count];
        let h = config.step_seconds();

        for element in &net.elements {
            if let Element::Capacitor { name, a, b, farads } = element {
                if !farads.is_finite() || *farads < 0.0 || (*a != 0 && *b != 0) {
                    return Err(MnaError::InvalidCapacitance(name.clone()));
                }
                if *farads == 0.0 {
                    continue;
                }
                let node = if *a == 0 { *b } else { *a };
                if node == 0 {
                    continue;
                }
                let value = farads / h;
                if !value.is_finite() {
                    return Err(MnaError::NonFiniteEquation(format!(
                        "capacitor {name} produces non-finite C/h"
                    )));
                }
                let total = cap_over_h[node] + value;
                if !total.is_finite() {
                    return Err(MnaError::NonFiniteEquation(format!(
                        "capacitor {name} makes node {node} C/h non-finite"
                    )));
                }
                cap_over_h[node] = total;
                triplets.push(Triplet::new(node_row(node), node_row(node), value));
            }
        }

        let initial = crate::mna::solve_dc_at(net, 0.0)?;
        let factor = factor(layout, &triplets)?;

        Ok(Self {
            net,
            config,
            layout,
            factor,
            base_rhs,
            cap_over_h,
            initial,
        })
    }

    pub fn run(&self) -> Result<TransientTrace, MnaError> {
        let sample_count = self.config.sample_count();
        let mut samples = Vec::new();
        samples.try_reserve_exact(sample_count).map_err(|error| {
            MnaError::Allocation(format!("requested {sample_count} samples: {error}"))
        })?;
        self.run_streaming(|_, values| {
            samples.push(values.to_vec());
            Ok(())
        })?;
        Ok(TransientTrace::new(
            self.config,
            self.net.node_names.clone(),
            samples,
        ))
    }

    /// Run the same steps as `run` but hand each sample (all MNA unknowns, node
    /// voltages first) to `visit` instead of keeping it, for grids too large to
    /// store every step.
    pub fn run_streaming(
        &self,
        visit: impl FnMut(usize, &[f64]) -> Result<(), MnaError>,
    ) -> Result<(), MnaError> {
        self.step_loop(None, visit)
    }

    /// Like `run_streaming`, with extra loads: before each step `loads(sample,
    /// currents)` fills `currents[node]` (zeroed for every step) with the mean
    /// current in amperes drawn from `node` to ground over the step ending at
    /// `sample`. The steady state at time 0 does not include these loads.
    pub fn run_streaming_with_loads(
        &self,
        mut loads: impl FnMut(usize, &mut [f64]),
        visit: impl FnMut(usize, &[f64]) -> Result<(), MnaError>,
    ) -> Result<(), MnaError> {
        self.step_loop(Some(&mut loads), visit)
    }

    fn step_loop(
        &self,
        mut loads: Option<&mut dyn FnMut(usize, &mut [f64])>,
        mut visit: impl FnMut(usize, &[f64]) -> Result<(), MnaError>,
    ) -> Result<(), MnaError> {
        let sample_count = self.config.sample_count();
        let mut previous = self.initial.clone();
        let mut extra = vec![
            0.0;
            if loads.is_some() {
                self.layout.node_count
            } else {
                0
            }
        ];
        visit(0, &previous)?;

        for sample in 1..sample_count {
            let time_ps = self.config.time_ps(sample).unwrap();
            let time_seconds = time_ps as f64 * 1e-12;
            let previous_seconds = self.config.time_ps(sample - 1).unwrap() as f64 * 1e-12;
            let mut rhs = self.base_rhs.clone();
            stamp_step_current_rhs(
                self.net,
                previous_seconds,
                time_seconds,
                self.layout,
                &mut rhs,
            )?;
            if let Some(loads) = loads.as_mut() {
                extra.fill(0.0);
                loads(sample, &mut extra);
                for (node, &current) in extra.iter().enumerate().skip(1) {
                    if current != 0.0 {
                        let row = node_row(node);
                        rhs[row] -= current;
                        if !rhs[row].is_finite() {
                            return Err(MnaError::NonFiniteEquation(format!(
                                "extra load at node {node} makes RHS row {row} non-finite"
                            )));
                        }
                    }
                }
            }
            for (node, previous_voltage) in previous
                .iter()
                .enumerate()
                .take(self.layout.node_count)
                .skip(1)
            {
                let history = self.cap_over_h[node] * previous_voltage;
                if !history.is_finite() {
                    return Err(MnaError::NonFiniteEquation(format!(
                        "capacitor history at node {node} is non-finite"
                    )));
                }
                let row = node_row(node);
                rhs[row] += history;
                if !rhs[row].is_finite() {
                    return Err(MnaError::NonFiniteEquation(format!(
                        "capacitor history makes RHS row {row} non-finite"
                    )));
                }
            }
            validate_rhs(&rhs, "before transient solve")?;
            let current = solve_factored(self.layout, self.factor.as_ref(), &rhs)?;
            visit(sample, &current)?;
            previous = current;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct TransientTrace {
    config: TransientConfig,
    node_names: Vec<String>,
    samples: Vec<Vec<f64>>,
}

impl TransientTrace {
    pub(crate) fn new(
        config: TransientConfig,
        node_names: Vec<String>,
        samples: Vec<Vec<f64>>,
    ) -> Self {
        Self {
            config,
            node_names,
            samples,
        }
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn time_ps(&self, sample: usize) -> Option<u64> {
        (sample < self.samples.len()).then(|| sample as u64 * self.config.step_ps)
    }

    pub fn sample(&self, sample: usize) -> Option<&[f64]> {
        self.samples.get(sample).map(Vec::as_slice)
    }

    pub fn node_trace(&self, node: &str) -> Option<Vec<f64>> {
        let node_id = self.node_names.iter().position(|name| name == node)?;
        Some(self.samples.iter().map(|sample| sample[node_id]).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mna::solve_dc_at;
    use crate::netlist::Pulse;
    use crate::parse::parse;

    fn constant_pulse(current: f64) -> Pulse {
        Pulse {
            i_initial: current,
            i_peak: current,
            delay: 0.0,
            rise: 1e-12,
            fall: 1e-12,
            width: 1e-12,
            period: 10e-12,
        }
    }

    #[test]
    fn gate_config_has_1501_exact_samples() {
        assert_eq!(GATE_CONFIG.sample_count(), 1501);
        assert_eq!(GATE_CONFIG.time_ps(0), Some(0));
        assert_eq!(GATE_CONFIG.time_ps(1), Some(1));
        assert_eq!(GATE_CONFIG.time_ps(1500), Some(1500));
        assert_eq!(GATE_CONFIG.time_ps(1501), None);
    }

    #[test]
    fn invalid_configs_are_rejected() {
        assert!(matches!(
            TransientConfig::new(0, 1500),
            Err(MnaError::InvalidConfig(_))
        ));
        assert!(matches!(
            TransientConfig::new(4, 1501),
            Err(MnaError::InvalidConfig(_))
        ));
    }

    #[test]
    fn rejects_unrepresentable_transient_grid() {
        assert!(matches!(
            TransientConfig::new(1, u64::MAX),
            Err(MnaError::InvalidConfig(_))
        ));
    }

    #[test]
    fn hand_built_unrepresentable_config_has_safe_sample_count() {
        let config = TransientConfig {
            step_ps: 1,
            stop_ps: u64::MAX,
        };

        assert_eq!(config.sample_count(), 0);
    }

    #[test]
    fn overflowing_current_rhs_is_rejected() {
        let net = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![
                Element::VoltageSource {
                    name: "V1".into(),
                    pos: 1,
                    neg: 0,
                    volts: 1.0,
                },
                Element::CurrentSource {
                    name: "I1".into(),
                    pos: 1,
                    neg: 0,
                    pulse: constant_pulse(f64::MAX),
                },
                Element::CurrentSource {
                    name: "I2".into(),
                    pos: 1,
                    neg: 0,
                    pulse: constant_pulse(f64::MAX),
                },
            ],
        };

        let error = TransientSolver::new(&net, TransientConfig::new(1, 1).unwrap())
            .and_then(|solver| solver.run())
            .expect_err("an overflowing current RHS must be rejected");
        assert!(error.to_string().contains("non-finite equation data"));
        assert!(error.to_string().contains("I2"));
    }

    #[test]
    fn each_step_applies_the_exact_mean_pwl_current() {
        // Spikes narrower than the 1 ps step must still remove all their charge.
        // Backward Euler at n1 balances, for each step ending at t:
        //   C (v(t) - v(t - h)) / h + (v(t) - vdd) / R = -mean current over the step.
        let net = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 2\nC1 n1 0 3p\n\
             I1 n1 0 PWL(0 0 2.2p 0 2.5p 4m 2.8p 0 6.1p -1m 6.4p 0 9p 2m)\n",
        )
        .unwrap();
        let waveform = match &net.elements[3] {
            Element::PwlCurrentSource { waveform, .. } => waveform.clone(),
            other => panic!("expected a PWL source, got {other:?}"),
        };
        let config = TransientConfig::new(1, 12).unwrap();
        let trace = TransientSolver::new(&net, config).unwrap().run().unwrap();
        let v = trace.node_trace("n1").unwrap();
        let (h, c, r) = (1e-12, 3e-12, 2.0);
        for step in 1..trace.sample_count() {
            let (start, end) = ((step - 1) as f64 * h, step as f64 * h);
            let balance = c * (v[step] - v[step - 1]) / h + (v[step] - 1.8) / r;
            let expected = -waveform.mean(start, end);
            assert!(
                (balance - expected).abs() <= 1e-9 * expected.abs().max(1e-6),
                "step {step}: balance {balance:e}, expected {expected:e}"
            );
        }
    }

    #[test]
    fn extra_loads_match_an_equal_pwl_source() {
        // A load supplying a PWL source's step means gives the same trace.
        let with_source = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 2\nC1 n1 0 3p\nI1 n1 0 PWL(0 0 2.2p 0 2.5p 4m 2.8p 0 9p 2m)\n",
        )
        .unwrap();
        let without = parse("V1 vdd 0 DC 1.8\nR1 vdd n1 2\nC1 n1 0 3p\n").unwrap();
        let waveform = match &with_source.elements[3] {
            Element::PwlCurrentSource { waveform, .. } => waveform.clone(),
            other => panic!("expected a PWL source, got {other:?}"),
        };
        let config = TransientConfig::new(1, 12).unwrap();
        let expected = TransientSolver::new(&with_source, config)
            .unwrap()
            .run()
            .unwrap();
        let node = without.node_id("n1").unwrap();
        let mut got = Vec::new();
        TransientSolver::new(&without, config)
            .unwrap()
            .run_streaming_with_loads(
                |sample, currents| {
                    let end = sample as f64 * 1e-12;
                    currents[node] = waveform.mean(end - 1e-12, end);
                },
                |_, values| {
                    got.push(values[node]);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(got, expected.node_trace("n1").unwrap());
    }

    #[test]
    fn constant_pwl_matches_an_equal_constant_pulse() {
        let pulse = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\nC1 n1 0 500p\nI1 n1 0 PULSE(0.1 0.1 0 1p 1p 1p 10p)\n",
        )
        .unwrap();
        let pwl =
            parse("V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\nC1 n1 0 500p\nI1 n1 0 PWL(0 0.1)\n").unwrap();
        let config = TransientConfig::new(1, 50).unwrap();
        let a = TransientSolver::new(&pulse, config).unwrap().run().unwrap();
        let b = TransientSolver::new(&pwl, config).unwrap().run().unwrap();
        assert_eq!(a.node_trace("n1"), b.node_trace("n1"));
        assert!((a.node_trace("n1").unwrap()[0] - 1.75).abs() < 1e-12);
    }

    #[test]
    fn non_finite_history_rhs_is_rejected() {
        let net = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![
                Element::VoltageSource {
                    name: "V1".into(),
                    pos: 1,
                    neg: 0,
                    volts: 11.0,
                },
                Element::Capacitor {
                    name: "Chistory".into(),
                    a: 1,
                    b: 0,
                    farads: f64::MAX * 1e-13,
                },
            ],
        };
        let solver = TransientSolver::new(&net, TransientConfig::new(1, 1).unwrap())
            .expect("finite C/h must construct the solver");

        let error = solver
            .run()
            .expect_err("a non-finite capacitor history RHS must be rejected");
        assert!(error.to_string().contains("non-finite equation data"));
        assert!(error.to_string().contains("history"));
    }

    #[test]
    fn huge_trace_reservation_returns_an_error_without_panicking() {
        let net = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![Element::VoltageSource {
                name: "V1".into(),
                pos: 1,
                neg: 0,
                volts: 1.0,
            }],
        };
        let config = TransientConfig::new(2, u64::MAX - 1).unwrap();

        match std::panic::catch_unwind(|| {
            let solver = TransientSolver::new(&net, config)
                .expect("the representable configuration must construct a solver");
            solver.run()
        }) {
            Ok(Err(error)) => {
                assert!(error
                    .to_string()
                    .contains("reserve transient trace samples"));
            }
            Ok(Ok(_)) => panic!("a huge trace reservation must not succeed"),
            Err(_) => panic!("a huge trace reservation must return an error, not panic"),
        }
    }

    #[test]
    fn out_of_range_node_ids_are_rejected_without_panicking() {
        let net = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![
                Element::VoltageSource {
                    name: "V1".into(),
                    pos: 1,
                    neg: 0,
                    volts: 1.0,
                },
                Element::Capacitor {
                    name: "Cbad".into(),
                    a: 2,
                    b: 0,
                    farads: 1e-12,
                },
            ],
        };
        let expected =
            "invalid node ID: element Cbad terminal a references node 2, but netlist has 2 nodes";

        let error =
            solve_dc_at(&net, 0.0).expect_err("DC solving must validate public netlist node IDs");
        assert_eq!(error.to_string(), expected);

        match std::panic::catch_unwind(|| {
            TransientSolver::new(&net, TransientConfig::new(1, 1).unwrap())
        }) {
            Ok(Err(error)) => assert_eq!(error.to_string(), expected),
            Ok(Ok(_)) => panic!("out-of-range node IDs must be rejected"),
            Err(_) => panic!("out-of-range node IDs must return an error, not panic"),
        }
    }

    #[test]
    fn one_node_rc_matches_the_first_backward_euler_step() {
        let net = parse(
            "V1 vdd 0 1\n\
             R1 vdd n1 1\n\
             C1 n1 0 1p\n\
             I1 n1 0 PULSE(0 1 0 1p 1p 10p 20p)\n",
        )
        .unwrap();
        let solver = TransientSolver::new(&net, TransientConfig::new(1, 1).unwrap()).unwrap();
        let trace = solver.run().unwrap();
        let n1 = trace.node_trace("n1").unwrap();

        assert!((n1[0] - 1.0).abs() < 1e-12);
        assert!((n1[1] - 0.5).abs() < 1e-12);
        assert_eq!(trace.sample(0).unwrap()[0], 0.0);
        assert_eq!(trace.sample(1).unwrap()[0], 0.0);
    }

    #[test]
    fn sources_are_sampled_at_the_right_endpoint() {
        let net = parse(
            "V1 vdd 0 1\n\
             R1 vdd n1 1\n\
             I1 n1 0 PULSE(0 1 1p 1p 1p 10p 20p)\n",
        )
        .unwrap();
        let trace = TransientSolver::new(&net, TransientConfig::new(1, 2).unwrap())
            .unwrap()
            .run()
            .unwrap();
        let n1 = trace.node_trace("n1").unwrap();

        assert!((n1[1] - 1.0).abs() < 1e-12);
        assert!(n1[2].abs() < 1e-12);
    }

    #[test]
    fn constant_load_stays_at_its_dc_operating_point() {
        let net = parse(
            "V1 vdd 0 1.8\n\
             R1 vdd n1 0.5\n\
             C1 n1 0 500p\n\
             I1 n1 0 PULSE(0.1 0.1 0 1p 1p 10p 20p)\n",
        )
        .unwrap();
        let trace = TransientSolver::new(&net, TransientConfig::new(1, 5).unwrap())
            .unwrap()
            .run()
            .unwrap();

        for voltage in trace.node_trace("n1").unwrap() {
            assert!((voltage - 1.75).abs() < 1e-12);
        }
    }

    #[test]
    fn negative_capacitance_is_rejected_but_zero_is_allowed() {
        let negative = parse("V1 vdd 0 1.8\nR1 vdd n1 1\nC1 n1 0 -1p\n").unwrap();
        assert!(matches!(
            TransientSolver::new(&negative, TransientConfig::new(1, 1).unwrap()),
            Err(MnaError::InvalidCapacitance(_))
        ));

        let zero = parse("V1 vdd 0 1.8\nR1 vdd n1 1\nC1 n1 0 0\n").unwrap();
        assert!(TransientSolver::new(&zero, TransientConfig::new(1, 1).unwrap(),).is_ok());
    }

    #[test]
    fn floating_or_coupled_networks_are_rejected() {
        let floating = parse(
            "R1 a b 1\nC1 a 0 1p\nC2 b 0 1p\n\
             I1 a 0 PULSE(1 1 0 1p 1p 10p 20p)\n",
        )
        .unwrap();
        assert!(matches!(
            TransientSolver::new(&floating, TransientConfig::new(1, 1).unwrap()),
            Err(MnaError::Singular(_))
        ));

        let coupled = Netlist {
            node_names: vec!["0".into(), "a".into(), "b".into()],
            elements: vec![Element::Capacitor {
                name: "Cbad".into(),
                a: 1,
                b: 2,
                farads: 1e-12,
            }],
        };
        let error = match TransientSolver::new(&coupled, TransientConfig::new(1, 1).unwrap()) {
            Err(error) => error,
            Ok(_) => panic!("expected coupled capacitor to be rejected"),
        };
        assert_eq!(
            error.to_string(),
            "capacitor Cbad must be finite, nonnegative, and grounded",
        );
        assert!(matches!(error, MnaError::InvalidCapacitance(_)));
    }

    #[test]
    fn non_finite_capacitance_is_rejected() {
        for farads in [f64::NAN, f64::INFINITY] {
            let net = Netlist {
                node_names: vec!["0".into(), "n1".into()],
                elements: vec![Element::Capacitor {
                    name: "Cbad".into(),
                    a: 1,
                    b: 0,
                    farads,
                }],
            };
            assert!(matches!(
                TransientSolver::new(&net, TransientConfig::new(1, 1).unwrap()),
                Err(MnaError::InvalidCapacitance(_))
            ));
        }
    }

    #[test]
    fn non_finite_capacitance_conductance_is_rejected() {
        let overflowed_value = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![Element::Capacitor {
                name: "Coverflow".into(),
                a: 1,
                b: 0,
                farads: f64::MAX,
            }],
        };
        let error =
            match TransientSolver::new(&overflowed_value, TransientConfig::new(1, 1).unwrap()) {
                Err(error) => error,
                Ok(_) => panic!("an overflowing C/h value must be rejected"),
            };
        assert!(error.to_string().contains("non-finite equation data"));
        assert!(error.to_string().contains("Coverflow"));

        let overflowed_sum = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![
                Element::Capacitor {
                    name: "C1".into(),
                    a: 1,
                    b: 0,
                    farads: f64::MAX * 6e-13,
                },
                Element::Capacitor {
                    name: "C2".into(),
                    a: 1,
                    b: 0,
                    farads: f64::MAX * 6e-13,
                },
            ],
        };
        let error = match TransientSolver::new(&overflowed_sum, TransientConfig::new(1, 1).unwrap())
        {
            Err(error) => error,
            Ok(_) => panic!("an overflowing C/h sum must be rejected"),
        };
        assert!(error.to_string().contains("non-finite equation data"));
        assert!(error.to_string().contains("C2"));
    }
}
