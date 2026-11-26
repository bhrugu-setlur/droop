# Day 3 Transient Gate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (- [ ]) syntax for tracking.

**Goal:** Add the approved backward-Euler transient solver, compare frozen fixtures A and B with ngspice, and produce the reproducible day-3 evidence report without changing the frozen gate.

**Architecture:** Keep solve_dc_at as the public DC entry point, but move its matrix and right-hand-side work into crate-private helpers shared with a new TransientSolver. The transient solver owns one faer sparse LU factorization of G+C/h and reuses it for all 1500 steps. A separate, file-free gate module computes metrics and renders stable text; the integration test owns reference parsing, hashes, version lookup, and evidence writing.

**Tech Stack:** Rust 2021, faer 0.24.4 sparse LU, sha2 0.10 as a test-only dependency, ngspice 47 as the frozen reference.

---

## File map

- Modify: src/parse.rs — add the PULSE field-order regression.
- Modify: src/mna.rs — extract shared MNA layout, stamping, factor, RHS, and finite-result helpers while preserving solve_dc_at.
- Create: src/transient.rs — TransientConfig, GATE_CONFIG, TransientSolver, and TransientTrace.
- Create: src/gate.rs — pure metric extraction, comparison, verdict, and deterministic report rendering.
- Modify: src/lib.rs — export transient and gate.
- Modify: Cargo.toml and Cargo.lock — add sha2 as a dev dependency for evidence hashes.
- Create: tests/transient_vs_ngspice.rs — parse the frozen reference, enforce coverage and rail assumptions, run A/B, write evidence, and fail on gated mismatches.
- Create: docs/benchmarks/results/2026-08-24-transient-cross-check.txt — committed output from the clean-tree A/B run.
- Modify after review: README.md and AGENTS.md — mark day 3 complete without implying fixture C or the full gate passed.
- Refresh after final review: graphify-out/graph.json, manifest.json, GRAPH_REPORT.md, graph.html, and label sidecars.

## Global rules

- Do not edit fixtures/a_single_node.cir, fixtures/b_mesh10x10.cir, fixtures/gate-reference.txt, or the frozen gate contract.
- Use integer picoseconds for the sample grid. Convert n * step_ps to seconds once when calling Pulse::at.
- Store and reuse one transient LU factorization. Do not factor inside TransientSolver::run.
- Compare with unrounded values. Formatting never decides pass or fail.
- Fixture A must have one reference row and one gated row. Fixture B must have 100 reference rows and 49 gated rows.
- Do not start day-4 extraction, UI, thermal, adaptive stepping, or solver benchmarking.
- Make each task green before moving on. Use the commit message shown at the end of each task.

### Task 1: Lock the PULSE timing order

**Files:**
- Modify: src/parse.rs

- [ ] **Step 1: Add a failing parser regression**

Add this test inside src/parse.rs tests:

    #[test]
    fn pulse_fall_and_width_keep_spice_order() {
        let net = parse(
            "I1 n1 0 PULSE(0 1 10p 20p 30p 40p 200p)\n",
        )
        .unwrap();

        let pulse = match &net.elements[0] {
            Element::CurrentSource { pulse, .. } => *pulse,
            other => panic!("expected current source, got {other:?}"),
        };

        assert_eq!(pulse.delay, 10e-12);
        assert_eq!(pulse.rise, 20e-12);
        assert_eq!(pulse.fall, 30e-12);
        assert_eq!(pulse.width, 40e-12);

        assert_eq!(pulse.at(10e-12), 0.0, "TD starts the rise");
        assert!((pulse.at(20e-12) - 0.5).abs() < 1e-15, "mid-rise");
        assert_eq!(pulse.at(30e-12), 1.0, "TD+TR starts the plateau");
        assert_eq!(pulse.at(70e-12), 1.0, "TD+TR+PW starts the fall");
        assert!((pulse.at(85e-12) - 0.5).abs() < 1e-15, "mid-fall");
        assert_eq!(pulse.at(100e-12), 0.0, "fall is complete");
    }

- [ ] **Step 2: Prove the regression catches the known mutation**

Temporarily swap fall and width in the parser, run:

    cargo test parse::tests::pulse_fall_and_width_keep_spice_order -- --exact

Expected: FAIL on either the field assertion or the 70 ps/85 ps waveform assertion.

Restore the correct mapping before continuing:

    rise: p[3], fall: p[4], width: p[5], period: p[6]

- [ ] **Step 3: Run the parser tests**

Run:

    cargo test parse::tests

Expected: all parser tests PASS.

- [ ] **Step 4: Commit**

    git add src/parse.rs
    git commit -m "Test SPICE pulse timing order"

### Task 2: Extract shared MNA helpers without changing DC behavior

**Files:**
- Modify: src/mna.rs

- [ ] **Step 1: Add characterization tests before the refactor**

Add these tests to src/mna.rs:

    #[test]
    fn dc_fixture_a_is_unchanged_at_zero_and_peak() {
        let net = parse(
            &std::fs::read_to_string("fixtures/a_single_node.cir").unwrap(),
        )
        .unwrap();
        let n1 = net.node_id("n1").unwrap();

        assert!((solve_dc_at(&net, 0.0).unwrap()[n1] - 1.8).abs() < 1e-12);
        assert!((solve_dc_at(&net, 400e-12).unwrap()[n1] - 1.75).abs() < 1e-12);
    }

    #[test]
    fn non_finite_resistance_is_rejected() {
        let net = Netlist {
            node_names: vec!["0".into(), "vdd".into()],
            elements: vec![
                Element::VoltageSource {
                    name: "V1".into(),
                    pos: 1,
                    neg: 0,
                    volts: 1.8,
                },
                Element::Resistor {
                    name: "R1".into(),
                    a: 1,
                    b: 0,
                    ohms: f64::NAN,
                },
            ],
        };
        assert!(matches!(
            solve_dc_at(&net, 0.0),
            Err(MnaError::ZeroResistance(_))
        ));
    }

Run:

    cargo test mna::tests

Expected: the fixture test passes; non_finite_resistance_is_rejected fails because NaN is not currently rejected.

- [ ] **Step 2: Add the shared crate-private types and helpers**

Keep MnaError public and add these items in src/mna.rs. Use the same current and voltage source signs already tested by day 2.

    use faer::sparse::solvers::Lu;

    pub(crate) type SparseLu = Lu<usize, f64>;

    #[derive(Debug, Clone, Copy)]
    pub(crate) struct MnaLayout {
        pub(crate) node_count: usize,
        pub(crate) node_unknowns: usize,
        pub(crate) dimension: usize,
    }

    pub(crate) fn layout(net: &Netlist) -> MnaLayout {
        let node_count = net.node_count();
        let node_unknowns = node_count.saturating_sub(1);
        let voltage_sources = net
            .elements
            .iter()
            .filter(|element| matches!(element, Element::VoltageSource { .. }))
            .count();
        MnaLayout {
            node_count,
            node_unknowns,
            dimension: node_unknowns + voltage_sources,
        }
    }

    pub(crate) fn node_row(node: usize) -> usize {
        debug_assert_ne!(node, 0);
        node - 1
    }

    pub(crate) fn stamp_static(
        net: &Netlist,
        layout: MnaLayout,
    ) -> Result<(Vec<Triplet<usize, usize, f64>>, Vec<f64>), MnaError> {
        let mut triplets = Vec::new();
        let mut rhs = vec![0.0; layout.dimension];
        let mut voltage_source_index = 0usize;

        for element in &net.elements {
            match element {
                Element::Resistor { name, a, b, ohms } => {
                    if !ohms.is_finite() || *ohms <= 0.0 {
                        return Err(MnaError::ZeroResistance(name.clone()));
                    }
                    let conductance = 1.0 / ohms;
                    if *a != 0 {
                        triplets.push(Triplet::new(node_row(*a), node_row(*a), conductance));
                    }
                    if *b != 0 {
                        triplets.push(Triplet::new(node_row(*b), node_row(*b), conductance));
                    }
                    if *a != 0 && *b != 0 {
                        triplets.push(Triplet::new(node_row(*a), node_row(*b), -conductance));
                        triplets.push(Triplet::new(node_row(*b), node_row(*a), -conductance));
                    }
                }
                Element::VoltageSource { pos, neg, volts, .. } => {
                    let branch = layout.node_unknowns + voltage_source_index;
                    voltage_source_index += 1;
                    if *pos != 0 {
                        triplets.push(Triplet::new(node_row(*pos), branch, 1.0));
                        triplets.push(Triplet::new(branch, node_row(*pos), 1.0));
                    }
                    if *neg != 0 {
                        triplets.push(Triplet::new(node_row(*neg), branch, -1.0));
                        triplets.push(Triplet::new(branch, node_row(*neg), -1.0));
                    }
                    rhs[branch] = *volts;
                }
                Element::Capacitor { .. } | Element::CurrentSource { .. } => {}
            }
        }

        Ok((triplets, rhs))
    }

    pub(crate) fn stamp_current_rhs(
        net: &Netlist,
        time_seconds: f64,
        layout: MnaLayout,
        rhs: &mut [f64],
    ) {
        debug_assert_eq!(rhs.len(), layout.dimension);
        for element in &net.elements {
            if let Element::CurrentSource { pos, neg, pulse, .. } = element {
                let current = pulse.at(time_seconds);
                if *pos != 0 {
                    rhs[node_row(*pos)] -= current;
                }
                if *neg != 0 {
                    rhs[node_row(*neg)] += current;
                }
            }
        }
    }

    pub(crate) fn factor(
        layout: MnaLayout,
        triplets: &[Triplet<usize, usize, f64>],
    ) -> Result<Option<SparseLu>, MnaError> {
        if layout.dimension == 0 {
            return Ok(None);
        }
        let matrix = SparseColMat::<usize, f64>::try_new_from_triplets(
            layout.dimension,
            layout.dimension,
            triplets,
        )
        .map_err(|error| MnaError::Build(format!("{error:?}")))?;
        matrix
            .sp_lu()
            .map(Some)
            .map_err(|error| MnaError::Singular(format!("{error:?}")))
    }

    pub(crate) fn solve_factored(
        layout: MnaLayout,
        factor: Option<&SparseLu>,
        rhs: &[f64],
    ) -> Result<Vec<f64>, MnaError> {
        if layout.dimension == 0 {
            return Ok(vec![0.0; layout.node_count]);
        }
        let dense_rhs = Mat::from_fn(layout.dimension, 1, |row, _| rhs[row]);
        let solution = factor
            .expect("non-empty MNA system must have a factorization")
            .solve(&dense_rhs);

        let mut voltages = vec![0.0; layout.node_count];
        for node in 1..layout.node_count {
            voltages[node] = solution[(node_row(node), 0)];
        }
        if let Some(node) = voltages.iter().position(|value| !value.is_finite()) {
            return Err(MnaError::Singular(format!(
                "numerically singular (node {node} came out non-finite)"
            )));
        }
        Ok(voltages)
    }

Rewrite solve_dc_at as:

    pub fn solve_dc_at(net: &Netlist, time_seconds: f64) -> Result<Vec<f64>, MnaError> {
        let layout = layout(net);
        let (triplets, mut rhs) = stamp_static(net, layout)?;
        stamp_current_rhs(net, time_seconds, layout, &mut rhs);
        let factor = factor(layout, &triplets)?;
        solve_factored(layout, factor.as_ref(), &rhs)
    }

- [ ] **Step 3: Run all existing tests**

Run:

    cargo test --all-targets

Expected: all existing tests and both new characterization tests PASS. The day-2 DC evidence file must remain byte-for-byte unchanged.

Run:

    git diff --exit-code docs/benchmarks/results/2026-08-20-dc-cross-check.txt

Expected: exit 0 and no output.

- [ ] **Step 4: Commit**

    git add src/mna.rs
    git commit -m "Share MNA stamping helpers"

### Task 3: Add the transient configuration and trace API

**Files:**
- Create: src/transient.rs
- Modify: src/lib.rs

- [ ] **Step 1: Write failing API and time-grid tests**

Create src/transient.rs with the tests first:

    #[cfg(test)]
    mod tests {
        use super::*;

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
    }

Export the module in src/lib.rs:

    pub mod mna;
    pub mod netlist;
    pub mod parse;
    pub mod transient;

Run:

    cargo test transient::tests

Expected: FAIL because TransientConfig and GATE_CONFIG do not exist.

- [ ] **Step 2: Add the config, error variants, and trace container**

Add these MnaError variants and display arms in src/mna.rs:

    InvalidConfig(String),
    InvalidCapacitance(String),

    MnaError::InvalidConfig(message) => {
        write!(f, "invalid transient configuration: {message}")
    }
    MnaError::InvalidCapacitance(name) => {
        write!(f, "capacitor {name} must be finite and nonnegative")
    }

Implement in src/transient.rs:

    use crate::mna::MnaError;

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
            if stop_ps % step_ps != 0 {
                return Err(MnaError::InvalidConfig(
                    "stop_ps must be divisible by step_ps".into(),
                ));
            }
            Ok(Self { step_ps, stop_ps })
        }

        pub fn sample_count(self) -> usize {
            if self.step_ps == 0 {
                return 0;
            }
            (self.stop_ps / self.step_ps) as usize + 1
        }

        pub fn time_ps(self, sample: usize) -> Option<u64> {
            (self.step_ps != 0 && sample < self.sample_count())
                .then(|| sample as u64 * self.step_ps)
        }

        pub fn step_seconds(self) -> f64 {
            self.step_ps as f64 * 1e-12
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
            Self { config, node_names, samples }
        }

        pub fn sample_count(&self) -> usize {
            self.samples.len()
        }

        pub fn time_ps(&self, sample: usize) -> Option<u64> {
            (sample < self.samples.len()).then(|| {
                sample as u64 * self.config.step_ps
            })
        }

        pub fn sample(&self, sample: usize) -> Option<&[f64]> {
            self.samples.get(sample).map(Vec::as_slice)
        }

        pub fn node_trace(&self, node: &str) -> Option<Vec<f64>> {
            let node_id = self.node_names.iter().position(|name| name == node)?;
            Some(self.samples.iter().map(|sample| sample[node_id]).collect())
        }
    }

- [ ] **Step 3: Run the focused tests**

Run:

    cargo test transient::tests

Expected: both tests PASS.

- [ ] **Step 4: Commit**

    git add src/lib.rs src/mna.rs src/transient.rs
    git commit -m "Add transient configuration and trace types"

### Task 4: Build and test the backward-Euler solver

**Files:**
- Modify: src/transient.rs
- Modify: src/mna.rs only if a shared helper needs a compile fix; do not change solve_dc_at behavior.

- [ ] **Step 1: Write the hand-computed first-step test**

Add to src/transient.rs tests:

    use crate::parse::parse;

    #[test]
    fn one_node_rc_matches_the_first_backward_euler_step() {
        let net = parse(
            "V1 vdd 0 1\n\
             R1 vdd n1 1\n\
             C1 n1 0 1p\n\
             I1 n1 0 PULSE(0 1 0 1p 1p 10p 20p)\n",
        )
        .unwrap();
        let solver = TransientSolver::new(
            &net,
            TransientConfig::new(1, 1).unwrap(),
        )
        .unwrap();
        let trace = solver.run().unwrap();
        let n1 = trace.node_trace("n1").unwrap();

        assert!((n1[0] - 1.0).abs() < 1e-12);
        assert!((n1[1] - 0.5).abs() < 1e-12);
        assert_eq!(trace.sample(0).unwrap()[0], 0.0);
        assert_eq!(trace.sample(1).unwrap()[0], 0.0);
    }

Run:

    cargo test transient::tests::one_node_rc_matches_the_first_backward_euler_step -- --exact

Expected: FAIL because TransientSolver does not exist.

- [ ] **Step 2: Implement construction, capacitance stamping, and one stored factor**

Add to src/transient.rs:

    use crate::mna::{
        factor, layout, node_row, solve_factored, stamp_current_rhs, stamp_static,
        MnaLayout, SparseLu,
    };
    use crate::netlist::{Element, Netlist};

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
        pub fn new(
            net: &'a Netlist,
            config: TransientConfig,
        ) -> Result<Self, MnaError> {
            let config = TransientConfig::new(config.step_ps, config.stop_ps)?;
            let layout = layout(net);
            let (mut triplets, base_rhs) = stamp_static(net, layout)?;
            let mut cap_over_h = vec![0.0; layout.node_count];
            let h = config.step_seconds();

            for element in &net.elements {
                if let Element::Capacitor { name, a, b, farads } = element {
                    if !farads.is_finite()
                        || *farads < 0.0
                        || (*a != 0 && *b != 0)
                    {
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
                    cap_over_h[node] += value;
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
            let mut samples = Vec::with_capacity(self.config.sample_count());
            let mut previous = self.initial.clone();
            samples.push(previous.clone());

            for sample in 1..self.config.sample_count() {
                let time_ps = self.config.time_ps(sample).unwrap();
                let time_seconds = time_ps as f64 * 1e-12;
                let mut rhs = self.base_rhs.clone();
                stamp_current_rhs(self.net, time_seconds, self.layout, &mut rhs);
                for node in 1..self.layout.node_count {
                    rhs[node_row(node)] += self.cap_over_h[node] * previous[node];
                }
                let current = solve_factored(
                    self.layout,
                    self.factor.as_ref(),
                    &rhs,
                )?;
                samples.push(current.clone());
                previous = current;
            }

            Ok(TransientTrace::new(
                self.config,
                self.net.node_names.clone(),
                samples,
            ))
        }
    }

Also import Triplet:

    use faer::sparse::Triplet;

Run the focused test. Expected: PASS.

- [ ] **Step 3: Add source-sampling and steady-state tests**

Add:

    #[test]
    fn sources_are_sampled_at_the_right_endpoint() {
        let net = parse(
            "V1 vdd 0 1\n\
             R1 vdd n1 1\n\
             I1 n1 0 PULSE(0 1 1p 1p 1p 10p 20p)\n",
        )
        .unwrap();
        let trace = TransientSolver::new(
            &net,
            TransientConfig::new(1, 2).unwrap(),
        )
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
        let trace = TransientSolver::new(
            &net,
            TransientConfig::new(1, 5).unwrap(),
        )
        .unwrap()
        .run()
        .unwrap();

        for voltage in trace.node_trace("n1").unwrap() {
            assert!((voltage - 1.75).abs() < 1e-12);
        }
    }

Run:

    cargo test transient::tests

Expected: all transient tests PASS.

- [ ] **Step 4: Add validation tests**

Add:

    #[test]
    fn negative_capacitance_is_rejected_but_zero_is_allowed() {
        let negative = parse(
            "V1 vdd 0 1.8\nR1 vdd n1 1\nC1 n1 0 -1p\n",
        )
        .unwrap();
        assert!(matches!(
            TransientSolver::new(&negative, TransientConfig::new(1, 1).unwrap()),
            Err(MnaError::InvalidCapacitance(_))
        ));

        let zero = parse(
            "V1 vdd 0 1.8\nR1 vdd n1 1\nC1 n1 0 0\n",
        )
        .unwrap();
        assert!(TransientSolver::new(
            &zero,
            TransientConfig::new(1, 1).unwrap(),
        )
        .is_ok());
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
        assert!(matches!(
            TransientSolver::new(&coupled, TransientConfig::new(1, 1).unwrap()),
            Err(MnaError::InvalidCapacitance(_))
        ));
    }

Run:

    cargo test transient::tests

Expected: all tests PASS.

- [ ] **Step 5: Run the full suite and commit**

Run:

    cargo test --all-targets

Expected: all existing DC, parser, and transient tests PASS.

Commit:

    git add src/mna.rs src/transient.rs
    git commit -m "Add backward Euler transient solve"

### Task 5: Add pure gate metrics and deterministic reporting

**Files:**
- Create: src/gate.rs
- Modify: src/lib.rs

- [ ] **Step 1: Write failing metric boundary tests**

Create src/gate.rs and add tests for these exact rules:

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::transient::{TransientConfig, TransientTrace};

        fn trace(values: &[f64]) -> TransientTrace {
            TransientTrace::new(
                TransientConfig::new(1, values.len() as u64 - 1).unwrap(),
                vec!["0".into(), "n1".into()],
                values.iter().map(|value| vec![0.0, *value]).collect(),
            )
        }

        #[test]
        fn earliest_equal_minimum_wins() {
            let metric = measure_node(&trace(&[1.8, 1.7, 1.7, 1.8]), "n1", 1.8)
                .unwrap();
            assert_eq!(metric.peak_ps, 1);
            assert!((metric.droop_volts - 0.1).abs() < 1e-12);
        }

        #[test]
        fn gating_uses_reference_values_and_includes_exactly_ten_percent() {
            let references = vec![
                ReferenceMetric::new("max", 1.7, 0.1, 10.0),
                ReferenceMetric::new("edge", 1.79, 0.01, 10.0),
                ReferenceMetric::new("below", 1.7901, 0.0099, 10.0),
            ];
            let gated = gated_nodes(&references).unwrap();
            assert_eq!(gated, vec![true, true, false]);
        }

        #[test]
        fn droop_tolerance_switches_at_two_point_five_millivolts() {
            assert_eq!(droop_tolerance(0.0025), 50e-6);
            assert!((droop_tolerance(0.010) - 0.0002).abs() < 1e-15);
        }

        #[test]
        fn timing_uses_full_precision_and_includes_one_ps() {
            assert!(timing_passes(10, 11.0));
            assert!(!timing_passes(10, 11.000_000_1));
        }
    }

Export the module in src/lib.rs:

    pub mod gate;

Run:

    cargo test gate::tests

Expected: FAIL because the gate types and functions do not exist.

- [ ] **Step 2: Implement typed metrics and comparisons**

Implement these public types in src/gate.rs:

    use crate::transient::TransientTrace;
    use std::fmt;

    #[derive(Debug, Clone, PartialEq)]
    pub struct ReferenceMetric {
        pub node: String,
        pub minimum_volts: f64,
        pub droop_volts: f64,
        pub peak_ps: f64,
    }

    impl ReferenceMetric {
        pub fn new(
            node: impl Into<String>,
            minimum_volts: f64,
            droop_volts: f64,
            peak_ps: f64,
        ) -> Self {
            Self {
                node: node.into(),
                minimum_volts,
                droop_volts,
                peak_ps,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct NodeMetric {
        pub node: String,
        pub minimum_volts: f64,
        pub droop_volts: f64,
        pub peak_ps: u64,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct NodeComparison {
        pub reference: ReferenceMetric,
        pub measured: NodeMetric,
        pub absolute_error_volts: f64,
        pub percentage_error: Option<f64>,
        pub tolerance_volts: f64,
        pub time_error_ps: f64,
        pub gated: bool,
        pub droop_pass: bool,
        pub timing_pass: bool,
    }

    impl NodeComparison {
        pub fn passes(&self) -> bool {
            !self.gated || (self.droop_pass && self.timing_pass)
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct FixtureComparison {
        pub fixture: String,
        pub rows: Vec<NodeComparison>,
    }

    impl FixtureComparison {
        pub fn gated_count(&self) -> usize {
            self.rows.iter().filter(|row| row.gated).count()
        }

        pub fn ungated_count(&self) -> usize {
            self.rows.len() - self.gated_count()
        }

        pub fn passes(&self) -> bool {
            self.rows.iter().all(NodeComparison::passes)
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum GateError {
        EmptyReference,
        MissingNode(String),
        NonFinite(String),
    }

    impl fmt::Display for GateError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                GateError::EmptyReference => write!(formatter, "reference is empty"),
                GateError::MissingNode(node) => {
                    write!(formatter, "reference node {node} is missing from the trace")
                }
                GateError::NonFinite(name) => {
                    write!(formatter, "{name} must be finite")
                }
            }
        }
    }

    impl std::error::Error for GateError {}

    pub fn measure_node(
        trace: &TransientTrace,
        node: &str,
        rail_volts: f64,
    ) -> Result<NodeMetric, GateError> {
        if !rail_volts.is_finite() {
            return Err(GateError::NonFinite("rail voltage".into()));
        }
        let values = trace
            .node_trace(node)
            .ok_or_else(|| GateError::MissingNode(node.into()))?;
        let mut minimum = *values
            .first()
            .ok_or_else(|| GateError::MissingNode(node.into()))?;
        if !minimum.is_finite() {
            return Err(GateError::NonFinite(node.into()));
        }
        let mut peak_sample = 0usize;
        for (sample, value) in values.iter().copied().enumerate().skip(1) {
            if !value.is_finite() {
                return Err(GateError::NonFinite(node.into()));
            }
            if value < minimum {
                minimum = value;
                peak_sample = sample;
            }
        }
        Ok(NodeMetric {
            node: node.into(),
            minimum_volts: minimum,
            droop_volts: rail_volts - minimum,
            peak_ps: trace.time_ps(peak_sample).unwrap(),
        })
    }

    pub fn droop_tolerance(reference_droop: f64) -> f64 {
        (0.02 * reference_droop).max(50e-6)
    }

    pub fn timing_passes(measured_peak_ps: u64, reference_peak_ps: f64) -> bool {
        (measured_peak_ps as f64 - reference_peak_ps).abs() <= 1.0
    }

    pub fn gated_nodes(
        references: &[ReferenceMetric],
    ) -> Result<Vec<bool>, GateError> {
        if references.is_empty() {
            return Err(GateError::EmptyReference);
        }
        if references.iter().any(|reference| {
            !reference.minimum_volts.is_finite()
                || !reference.droop_volts.is_finite()
                || !reference.peak_ps.is_finite()
        }) {
            return Err(GateError::NonFinite("reference metric".into()));
        }
        let maximum = references
            .iter()
            .map(|reference| reference.droop_volts)
            .fold(f64::NEG_INFINITY, f64::max);
        Ok(references
            .iter()
            .map(|reference| reference.droop_volts * 10.0 >= maximum)
            .collect())
    }

    pub fn compare_fixture(
        fixture: &str,
        trace: &TransientTrace,
        rail_volts: f64,
        references: &[ReferenceMetric],
    ) -> Result<FixtureComparison, GateError> {
        let gated = gated_nodes(references)?;
        let mut rows = references
            .iter()
            .zip(gated)
            .map(|(reference, gated)| {
                let measured = measure_node(trace, &reference.node, rail_volts)?;
                let absolute_error_volts =
                    (measured.droop_volts - reference.droop_volts).abs();
                let percentage_error = (reference.droop_volts != 0.0)
                    .then(|| 100.0 * absolute_error_volts / reference.droop_volts);
                let tolerance_volts = droop_tolerance(reference.droop_volts);
                let time_error_ps =
                    (measured.peak_ps as f64 - reference.peak_ps).abs();
                Ok(NodeComparison {
                    reference: reference.clone(),
                    measured,
                    absolute_error_volts,
                    percentage_error,
                    tolerance_volts,
                    time_error_ps,
                    gated,
                    droop_pass: absolute_error_volts <= tolerance_volts,
                    timing_pass: timing_passes(measured.peak_ps, reference.peak_ps),
                })
            })
            .collect::<Result<Vec<_>, GateError>>()?;
        rows.sort_by(|left, right| left.reference.node.cmp(&right.reference.node));
        Ok(FixtureComparison {
            fixture: fixture.into(),
            rows,
        })
    }

- [ ] **Step 3: Add deterministic report tests and renderer**

Add these tests:

    #[test]
    fn report_is_stable_and_formats_all_fields() {
        let measured = trace(&[1.8, 1.7]);
        let references = vec![ReferenceMetric::new("n1", 1.7, 0.1, 1.0)];
        let comparison =
            compare_fixture("X", &measured, 1.8, &references).unwrap();
        let first = comparison.render_report();
        let second = comparison.render_report();

        assert_eq!(first, second);
        assert!(first.contains("ref_drop=1.000000e-1"));
        assert!(first.contains("ref_peak_ps=1.000"));
        assert!(first.contains("got_peak_ps=1.000"));
        assert!(first.contains("gated PASS"));
    }

    #[test]
    fn zero_reference_droop_prints_na_percentage() {
        let measured = trace(&[1.8, 1.8]);
        let references = vec![ReferenceMetric::new("n1", 1.8, 0.0, 0.0)];
        let report =
            compare_fixture("X", &measured, 1.8, &references)
                .unwrap()
                .render_report();
        assert!(report.contains("pct=n/a"));
    }

    #[test]
    fn ungated_failure_is_informational() {
        let measured = TransientTrace::new(
            TransientConfig::new(1, 1).unwrap(),
            vec!["0".into(), "max".into(), "small".into()],
            vec![vec![0.0, 1.8, 1.8], vec![0.0, 1.7, 1.0]],
        );
        let references = vec![
            ReferenceMetric::new("max", 1.7, 0.1, 1.0),
            ReferenceMetric::new("small", 1.795, 0.005, 0.0),
        ];
        let comparison =
            compare_fixture("X", &measured, 1.8, &references).unwrap();

        let small = comparison
            .rows
            .iter()
            .find(|row| row.reference.node == "small")
            .unwrap();
        assert!(!small.gated);
        assert!(!small.droop_pass || !small.timing_pass);
        assert!(comparison.passes());
    }

    #[test]
    fn missing_reference_node_is_an_error() {
        let error = compare_fixture(
            "X",
            &trace(&[1.8, 1.7]),
            1.8,
            &[ReferenceMetric::new("missing", 1.7, 0.1, 1.0)],
        )
        .unwrap_err();
        assert_eq!(error, GateError::MissingNode("missing".into()));
    }

Implement:

    impl FixtureComparison {
        pub fn render_report(&self) -> String {
            let mut output = format!("# fixture {}\n", self.fixture);
            for row in &self.rows {
                let percentage = row
                    .percentage_error
                    .map(|value| format!("{value:.3}%"))
                    .unwrap_or_else(|| "n/a".into());
                let status = if row.passes() { "PASS" } else { "FAIL" };
                let gate = if row.gated { "gated" } else { "informational" };
                output.push_str(&format!(
                    "{} ref_drop={:.6e} got_drop={:.6e} abs_err={:.6e} \
                     pct={} tol={:.6e} ref_peak_ps={:.3} got_peak_ps={:.3} \
                     time_err_ps={:.3} {} {}\n",
                    row.reference.node,
                    row.reference.droop_volts,
                    row.measured.droop_volts,
                    row.absolute_error_volts,
                    percentage,
                    row.tolerance_volts,
                    row.reference.peak_ps,
                    row.measured.peak_ps as f64,
                    row.time_error_ps,
                    gate,
                    status,
                ));
            }

            let worst_droop = self
                .rows
                .iter()
                .filter(|row| row.gated)
                .max_by(|a, b| {
                    a.absolute_error_volts.total_cmp(&b.absolute_error_volts)
                });
            let worst_time = self
                .rows
                .iter()
                .filter(|row| row.gated)
                .max_by(|a, b| a.time_error_ps.total_cmp(&b.time_error_ps));

            output.push_str(&format!(
                "# gated={} informational={} overall={}\n",
                self.gated_count(),
                self.ungated_count(),
                if self.passes() { "PASS" } else { "FAIL" },
            ));
            if let Some(row) = worst_droop {
                output.push_str(&format!(
                    "# worst_gated_droop node={} abs_err={:.6e}\n",
                    row.reference.node,
                    row.absolute_error_volts,
                ));
            }
            if let Some(row) = worst_time {
                output.push_str(&format!(
                    "# worst_gated_time node={} time_err_ps={:.3}\n",
                    row.reference.node,
                    row.time_error_ps,
                ));
            }
            output
        }
    }

Run:

    cargo test gate::tests

Expected: all gate tests PASS.

- [ ] **Step 4: Run all tests and commit**

Run:

    cargo test --all-targets

Expected: all tests PASS.

Commit:

    git add src/gate.rs src/lib.rs
    git commit -m "Add transient gate metrics"

### Task 6: Compare frozen fixtures A and B and write evidence

**Files:**
- Modify: Cargo.toml
- Modify: Cargo.lock
- Create: tests/transient_vs_ngspice.rs
- Create: docs/benchmarks/results/2026-08-24-transient-cross-check.txt

- [ ] **Step 1: Add the test-only hash dependency**

Add:

    [dev-dependencies]
    sha2 = "0.10"

Run:

    cargo check --tests

Expected: PASS and Cargo.lock records sha2 and its dependencies.

- [ ] **Step 2: Derive the frozen hashes, then write the reference and rail checks**

Before copying any hash into code, derive it from the committed pristine files:

    git show HEAD:fixtures/a_single_node.cir | shasum -a 256
    git show HEAD:fixtures/b_mesh10x10.cir | shasum -a 256
    git show HEAD:fixtures/gate-reference.txt | shasum -a 256

Expected, in the same order:

    6d4ca1eb85fd2002e9b0062379a64eb00800b258d01877effd24974e7e6a2e6a
    a62ffb6e47adb00b5dc86440793440d0463322e4bc5601920a19aaef02aab3c7
    f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c

If any value differs, stop and investigate the branch/history. Never update a constant merely to match a changed working file.

Create tests/transient_vs_ngspice.rs with:

    use droop::{
        gate::{compare_fixture, FixtureComparison, ReferenceMetric},
        netlist::{Element, Netlist},
        parse::parse,
        transient::{TransientSolver, GATE_CONFIG},
    };
    use sha2::{Digest, Sha256};
    use std::collections::BTreeMap;

    const REFERENCE_PATH: &str = "fixtures/gate-reference.txt";
    const NGSPICE_VERSION: &str = "47";
    const A_PATH: &str = "fixtures/a_single_node.cir";
    const B_PATH: &str = "fixtures/b_mesh10x10.cir";
    const EVIDENCE_PATH: &str =
        "docs/benchmarks/results/2026-08-24-transient-cross-check.txt";

    const A_SHA256: &str =
        "6d4ca1eb85fd2002e9b0062379a64eb00800b258d01877effd24974e7e6a2e6a";
    const B_SHA256: &str =
        "a62ffb6e47adb00b5dc86440793440d0463322e4bc5601920a19aaef02aab3c7";
    const REFERENCE_SHA256: &str =
        "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c";

    fn sha256(path: &str) -> String {
        let bytes = std::fs::read(path).unwrap();
        format!("{:x}", Sha256::digest(bytes))
    }

    fn references() -> BTreeMap<String, Vec<ReferenceMetric>> {
        let text = std::fs::read_to_string(REFERENCE_PATH).unwrap();
        assert!(
            text.lines().any(|line| line.contains("Produced by ngspice 47")),
            "reference header must name the frozen ngspice 47 oracle",
        );
        let mut result = BTreeMap::<String, Vec<ReferenceMetric>>::new();
        for line in text.lines().filter(|line| {
            !line.is_empty() && !line.starts_with('#')
        }) {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if !matches!(fields.first().copied(), Some("A" | "B")) {
                continue;
            }
            assert_eq!(fields.len(), 5, "bad reference row: {line}");
            result.entry(fields[0].into()).or_default().push(
                ReferenceMetric::new(
                    fields[1],
                    fields[2].parse().unwrap(),
                    fields[3].parse().unwrap(),
                    fields[4].parse::<f64>().unwrap() * 1e12,
                ),
            );
        }
        result
    }

    fn rail_voltage(net: &Netlist) -> f64 {
        let sources = net
            .elements
            .iter()
            .filter_map(|element| match element {
                Element::VoltageSource { pos, neg, volts, .. } => {
                    Some((*pos, *neg, *volts))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(sources.len(), 1, "fixture must have one voltage source");
        let (pos, neg, volts) = sources[0];
        assert_ne!(pos, 0, "supply positive terminal must not be ground");
        assert_eq!(neg, 0, "supply negative terminal must be ground");
        assert_eq!(volts, 1.8, "fixture rail must be exactly 1.8 V");
        volts
    }

    #[test]
    fn frozen_inputs_have_the_declared_hashes_and_coverage() {
        assert_eq!(sha256(A_PATH), A_SHA256);
        assert_eq!(sha256(B_PATH), B_SHA256);
        assert_eq!(sha256(REFERENCE_PATH), REFERENCE_SHA256);

        let references = references();
        assert_eq!(references["A"].len(), 1);
        assert_eq!(references["B"].len(), 100);
    }

Run:

    cargo test --test transient_vs_ngspice frozen_inputs_have_the_declared_hashes_and_coverage

Expected: PASS. This is the guard that prevents silent fixture or tolerance edits.

- [ ] **Step 3: Add the A/B run helper and initial-baseline checks**

Add:

    fn run_fixture(
        tag: &str,
        path: &str,
        references: &[ReferenceMetric],
    ) -> FixtureComparison {
        let net = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let rail = rail_voltage(&net);
        let trace = TransientSolver::new(&net, GATE_CONFIG)
            .unwrap()
            .run()
            .unwrap();

        assert_eq!(trace.sample_count(), 1501);
        for reference in references {
            let node = net
                .node_id(&reference.node)
                .unwrap_or_else(|| panic!("{} missing from {path}", reference.node));
            assert!(
                (trace.sample(0).unwrap()[node] - rail).abs() <= 1e-12,
                "{} does not start at the rail",
                reference.node,
            );
        }

        compare_fixture(tag, &trace, rail, references).unwrap()
    }

Add the initially failing test:

    #[test]
    fn transient_solve_matches_ngspice_on_both_synthetic_fixtures() {
        let references = references();
        let a = run_fixture("A", A_PATH, &references["A"]);
        let b = run_fixture("B", B_PATH, &references["B"]);

        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.gated_count(), 1);
        assert_eq!(b.rows.len(), 100);
        assert_eq!(b.gated_count(), 49);
        assert!(a.passes(), "fixture A failed\n{}", a.render_report());
        assert!(b.passes(), "fixture B failed\n{}", b.render_report());
    }

Run:

    cargo test --test transient_vs_ngspice transient_solve_matches_ngspice_on_both_synthetic_fixtures -- --exact --nocapture

Expected before the solver is correct: FAIL with a specific row and unrounded mismatch. Expected after Tasks 1-5 are correct: PASS. Do not change a fixture or tolerance if it fails.

The first A row is:

    A n1 1.76183e+00 3.817000e-02 6.23670e-10

The parser therefore maps fields 2/3/4 to minimum volts, droop volts, and seconds, and converts the last value to 623.670 ps without rounding.

- [ ] **Step 4: Add deterministic evidence without launching ngspice**

The frozen reference header is the source of the oracle version. The comparison test must run on machines without ngspice installed; ngspice is used only when regenerating the frozen reference under the day-5 procedure.

Add:

    fn evidence(a: &FixtureComparison, b: &FixtureComparison) -> String {
        format!(
            "# Droop day-3 transient cross-check\n\
             # crate=powerscope {}\n\
             # reference={}\n\
             # method=backward-euler step_ps={} stop_ps={} window_ps=0..={}\n\
             # droop_tolerance=max(0.02*reference,5.000000e-05V)\n\
             # peak_time_tolerance_ps=1.000 gated_threshold=reference*10>=fixture_max\n\
             # fixture_A_sha256={} nodes={} gated={}\n\
             # fixture_B_sha256={} nodes={} gated={}\n\
             # reference_sha256={}\n\
             {}{}",
            env!("CARGO_PKG_VERSION"),
            format!("ngspice {NGSPICE_VERSION}"),
            GATE_CONFIG.step_ps,
            GATE_CONFIG.stop_ps,
            GATE_CONFIG.stop_ps,
            A_SHA256,
            a.rows.len(),
            a.gated_count(),
            B_SHA256,
            b.rows.len(),
            b.gated_count(),
            REFERENCE_SHA256,
            a.render_report(),
            b.render_report(),
        )
    }

Replace the two separate pass assertions in transient_solve_matches_ngspice_on_both_synthetic_fixtures with this block. It writes every A/B row before the one combined assertion, so a failing run still leaves a complete report for diagnosis.

    let report = evidence(&a, &b);
    assert!(!report.contains("/Users/"));
    assert!(!report.contains("session"));
    assert!(!report.contains("commit="));
    std::fs::create_dir_all("docs/benchmarks/results").unwrap();
    std::fs::write(EVIDENCE_PATH, &report).unwrap();
    assert_eq!(std::fs::read_to_string(EVIDENCE_PATH).unwrap(), report);
    assert!(
        a.passes() && b.passes(),
        "gated mismatch\n{report}",
    );

Run the test twice:

    cargo test --test transient_vs_ngspice -- --nocapture
    cp docs/benchmarks/results/2026-08-24-transient-cross-check.txt /tmp/droop-transient-report.txt
    cargo test --test transient_vs_ngspice -- --nocapture
    cmp /tmp/droop-transient-report.txt docs/benchmarks/results/2026-08-24-transient-cross-check.txt

Expected: both test runs PASS and cmp exits 0.

- [ ] **Step 5: Inspect and commit the evidence**

Run:

    rg -n "/Users/|session|commit=" docs/benchmarks/results/2026-08-24-transient-cross-check.txt

Expected: no matches.

Run:

    tail -8 docs/benchmarks/results/2026-08-24-transient-cross-check.txt

Expected: fixture B summary says gated=49, informational=51, overall=PASS and shows the worst gated droop and timing rows.

Commit:

    git add Cargo.toml Cargo.lock tests/transient_vs_ngspice.rs docs/benchmarks/results/2026-08-24-transient-cross-check.txt
    git commit -m "Cross-check transient solve against ngspice"

### Task 7: Independent review, project status, and final map refresh

**Files:**
- Modify only for review fixes: source and test files named above.
- Modify after review approval: README.md, AGENTS.md.
- Refresh after review approval: tracked files under graphify-out.

- [ ] **Step 1: Run the complete verification before review**

Run:

    cargo fmt --check
    cargo test --all-targets
    git diff --check
    git status --short

Expected: formatting passes, all tests pass, no whitespace errors, and the tree is clean. Running the evidence test from this committed tree must leave git status empty.

- [ ] **Step 2: Request independent implementation review**

Use a reviewer that did not implement the work: gpt-5.6-sol at high effort. Ask it to check:
- every approved design requirement;
- MNA sign preservation and one-factor-only construction;
- right-endpoint sampling and the 1501-sample grid;
- full-precision gate boundaries and reference-only gating;
- exact A/B coverage, 1/49 gated counts, and evidence reproducibility;
- unchanged frozen fixtures, contract, and day-2 evidence;
- missing tests, panics on valid input, and scope drift.

If the reviewer finds a problem, add a failing test first, make the smallest fix, rerun focused and full tests, and send the changed tree back to the same reviewer. Do not refresh Graphify between review rounds.

- [ ] **Step 3: Update README.md and AGENTS.md only after review approval**

README.md must say:
- day 3 is complete for synthetic fixtures A and B;
- backward-Euler stepping and the automated ngspice report now exist;
- fixture C and the full week-one go/kill decision remain day 4/day 5;
- no signoff, real-chip transient, speed, or scale claim was established.

AGENTS.md must update:
- the opening project status;
- the day-3 row in the week-one table;
- the known parser timing gap as resolved by the new regression;
- the exact evidence path and measured worst gated errors from the committed report;
- day 4 as the next step;
- no change to the provisional faer decision.

Run:

    cargo test --all-targets
    git diff --check

Expected: all tests PASS and docs have no formatting errors.

Commit:

    git add README.md AGENTS.md
    git commit -m "Record day 3 transient results"

- [ ] **Step 4: Refresh and verify Graphify**

Run the Graphify update workflow against the final reviewer-approved tree. Verify:
- graph.json contains TransientSolver, TransientTrace, ReferenceMetric, FixtureComparison, and tests/transient_vs_ngspice.rs;
- GRAPH_REPORT.md is built from the final content commit;
- a second update reports no pending code or semantic change;
- graph JSON parses successfully.

Commit only tracked graph outputs:

    git add -u graphify-out
    git commit -m "Refresh Graphify project graph"

- [ ] **Step 5: Final clean-tree proof**

Run:

    cargo fmt --check
    cargo test --all-targets
    git diff --check
    git status --short
    git log -5 --oneline

Expected: all checks pass and git status prints nothing.

## Self-review notes

- **Spec coverage:** Task 1 closes the parser timing gap. Tasks 2-4 preserve DC signs, create the exact integer grid, use the t=0 DC state, sample sources on the right, stamp grounded C/h history, reuse one LU, and cover invalid config/capacitance/singularity/non-finite output. Task 5 implements every metric and report rule. Task 6 enforces A/B coverage, rail assumptions, hashes, versions, reproducibility, 1/49 gated counts, and all-node failure behavior. Task 7 supplies independent review, current README/AGENTS, and the final graph.
- **Deliberate limits:** Fixture C is not run or claimed. No fixture, tolerance, contract, solver choice, UI, thermal, extraction, adaptive stepping, or benchmark changes are included.
- **Type consistency:** TransientConfig uses u64 picoseconds everywhere. TransientSolver::new and run both return MnaError. TransientTrace is the only input to gate measurement. Reference peak time remains f64 picoseconds and measured peak time remains u64 picoseconds until the unrounded comparison.
- **Independent Claude planning input applied:** the plan adds a behavior-preserving MNA seam before transient code, an exact right-endpoint test, fixture hash guards, repeat-run evidence comparison, and a clear warning that factor reuse is enforced by construction and review rather than a brittle timing test. Its f64 configuration suggestion was rejected because the approved design requires u64 picoseconds.

