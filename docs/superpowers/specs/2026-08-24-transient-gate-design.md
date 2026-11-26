# Day 3 Transient Gate Design

## Goal
Add fixed-step backward-Euler simulation for frozen fixtures A and B, preserve the day-2 DC path, and emit a deterministic per-node comparison against the frozen ngspice peak metrics. This does not decide the full week-one gate because fixture C remains day 4.

## Scope and invariants
The frozen gate contract remains unchanged: 1 ps steps, 0 through 1500 ps inclusive, grounded capacitors, positive resistors, grounded PULSE current loads, constant ideal voltage sources, ngspice trapezoidal reference, 2%-of-reference-droop tolerance with a 50 microvolt floor, 1 ps peak-time tolerance, and a 10%-of-fixture-maximum gated set. No adaptive stepping, UI, thermal work, OpenROAD extraction, new stimulus model, or solver benchmark.

## Options considered
1. Recommended: a TransientSolver object owns one factorization of G+C/h. Shared private MNA helpers keep resistor, voltage-source, and current-source signs identical between DC and transient paths. A separate gate module owns metric and report rules.
2. A single solve_transient function factors locally and loops. It is smaller, but factor reuse is only a local coding convention and is easier to regress.
3. Convert each capacitor to a companion resistor and history source and repeatedly call the DC solver. It is textbook-simple, but it either refactors every step or requires mutable synthetic netlists, so it is weaker against the fixed-factor requirement.

## File boundaries and APIs
- src/mna.rs keeps solve_dc_at and MnaError. It gains private/shared helpers for layout, static resistor and voltage-source stamping, time-dependent current-source RHS stamping, solution-to-node mapping, and finite-result validation. The DC public API remains unchanged.
- src/transient.rs adds:
  - TransientConfig { step_ps: u64, stop_ps: u64 }, with GATE_CONFIG = {1, 1500}. Construction rejects zero step and a stop time not divisible by the step.
  - TransientSolver::new(&Netlist, TransientConfig) -> Result<Self, MnaError>. It computes the t=0 DC operating point, stamps G+C/h, and performs the only transient LU factorization.
  - TransientSolver::run(&self) -> Result<TransientTrace, MnaError>. The immutable receiver makes matrix rebuilding or refactorization unavailable inside the loop.
  - TransientTrace stores the config, node names, and step-major full-node voltage samples. It exposes sample count, integer-picosecond time lookup, and node trace lookup.
- src/gate.rs adds pure data types ReferenceMetric, NodeMetric, NodeComparison, and FixtureComparison. It extracts the earliest minimum voltage from a trace, computes droop from a supplied rail voltage, decides the gated set from reference values only, applies the frozen tolerances, and renders a deterministic text report. It performs no file I/O.
- tests/transient_vs_ngspice.rs parses A/B rows from fixtures/gate-reference.txt, verifies exact reference coverage of 1 and 100 compared nodes, runs GATE_CONFIG, compares every row, asserts 1 and 49 gated nodes, writes the deterministic evidence report, and fails if any gated row fails.
- src/parse.rs gains the regression test for PULSE parameter order.
- src/lib.rs exports transient and gate.

## Numerical semantics
The sample grid is integer picoseconds n*step_ps, including n=0 and n=1500, so the gate trace has exactly 1501 samples and no accumulated floating-point time drift. Pulse::at receives the exact integer-derived time converted once to seconds.

The initial sample is the DC operating point with capacitors open and every current source evaluated at t=0. This matches the physical pre-transient equilibrium and ngspice operating-point behavior. It also rejects a network that has no valid DC operating point instead of inventing gmin or capacitor initial voltages.

For each n from 1 through 1500, backward Euler evaluates sources at the right endpoint t_n and solves:
(G + C/h) x_n = b_static + b_current(t_n) + (C/h) v_(n-1).
C/h is diagonal because only grounded capacitors are supported. Voltage-source branch rows receive no history term. Ground is restored as exactly zero in every stored sample. The fixed matrix is stamped and factored in TransientSolver::new, outside run.

Every solved node voltage must be finite. Existing LU/build/singularity errors are returned with context. Nonpositive resistors retain the day-2 error. Negative capacitance is rejected; zero capacitance contributes no stamp. No residual threshold is added to the public contract because the independent ngspice comparison is the correctness oracle and a new residual tolerance would be an unfrozen criterion.

## Metrics and report
For each reference node, choose the earliest sample with the minimum voltage. The integration harness extracts the unique constant voltage source from the fixture, requires it to be grounded and exactly 1.8 V for fixtures A and B, and passes that rail voltage to the metric code. Droop droop is rail voltage minus the minimum. The t=0 sample for every compared node must equal the rail within numerical tolerance because every frozen pulse has zero initial current; this checks that both tools use the same droop baseline.

The gated set uses reference values only. To express at least 10% without a rounded threshold constant, a node is gated when reference_droop * 10.0 >= maximum_reference_droop. Droop passes when absolute error is at most max(0.02*reference_droop, 50e-6 V).

Reference peak times are parsed at their full precision and converted to floating-point picoseconds without rounding. Droop peak time remains an integer sample index in picoseconds. Timing passes exactly when abs(droop_peak_ps as f64 - reference_peak_ps) <= 1.0, with the boundary inclusive. The reference is never truncated or rounded before the comparison.

Ungated nodes are labeled informational and never affect overall pass. The report lists fixture, node, reference and Droop droop, absolute error, percentage error, applied tolerance, both peak times, gating status, and pass/fail for every compared node, then counts gated and ungated rows and reports worst gated errors. A zero reference droop prints percentage error as n/a. Fixed display precision is picoseconds to three decimals, voltages/errors/tolerances in scientific notation with six digits after the decimal, and percentages to three decimals; pass/fail uses unrounded values. Reference-node mismatch is an error, never a skipped row.

The evidence artifact records the crate version, ngspice version, step and stop time, the 0 to 1500 ps measurement window, fixture/reference SHA-256 hashes, node counts, gate thresholds, and every comparison row. It deliberately omits a commit hash because committing the artifact would make that value self-referential and non-reproducible. It contains no absolute paths or session identifiers.

## TDD sequence
1. Parse a pulse with distinct fall and width values; assert both fields, mid-pulse values, and the TD, TD+TR, and TD+TR+PW breakpoints. Verify the test fails when the parser fields are intentionally swapped, then restore.
2. Add config/time-grid tests: 1501 gate samples, exact integer times, invalid config errors.
3. Add a one-node RC test against the hand-computed first backward-Euler step. This proves C/h and the history RHS sign.
4. Add a constant-load RC test whose entire trace equals the t=0 DC operating point. This proves initial-state and source sampling behavior.
5. Add a two-step pulse test that distinguishes right-endpoint from left-endpoint source evaluation.
6. Add finite/singularity/negative-capacitance tests.
7. Add metric tests for earliest-minimum tie-breaking, the reference_droop*10.0 >= max formula at exactly 10%, the 2.5 mV tolerance crossover, full-precision timing at exactly 1.0 ps and just above it, ungated non-failure, zero-droop percentage display, and missing reference nodes.
8. Add fixture A integration comparison.
9. Add fixture B all-node comparison and deterministic report generation.
10. Run the complete suite and inspect worst errors; no tolerance or fixture may be changed in response.

## Known risks and decisions
The ngspice reference intentionally uses trapezoidal integration rather than backward Euler so the tools cannot agree through shared discretization error. The frozen contract measured that 1 ps backward Euler leaves margin under the 2% threshold. The reference must not be regenerated with Gear/BE.

Reference peak times are off the 1 ps grid and remain unrounded through comparison. Nearest-grid sampling contributes at most 0.5 ps before method error; the frozen 1 ps condition is deliberate. Droop uses the earliest exact minimum, while ngspice may use its own tie rule; exact flat minima are therefore a documented risk, although gated fixture traces are expected to have unique minima. Timing on ungated low-droop nodes is reported but does not decide the gate.

The parser currently accepts both capacitor terminal orders. Transient stamping always identifies the non-ground terminal. A capacitor between two non-ground nodes remains a parse error.

## Completion
Day 3 is complete only after all tests pass, the A/B report is generated from a clean committed tree, an independent gpt-5.6-sol review approves the implementation, README.md and AGENTS.md say day 3 complete without implying fixture C passed, and Graphify is refreshed with no pending semantic update.
