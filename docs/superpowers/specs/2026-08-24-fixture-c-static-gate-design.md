# Fixture C Static Gate Design

**Status:** Approved in principle by the user on 2026-08-24. This exact revision
must receive Claude and Codex approval before its implementation plan is shown.

## Goal

Complete week-one day 4 for the frozen `cpu_top` fixture by exporting the VDD
network through OpenROAD/OpenDB, solving its constant-current operating point in
Rust, and comparing Droop's worst IR drop with the frozen PDNSim reference.
The gated result is the single worst-drop value from section 5.4 of the frozen
gate contract: 1.20e-3 V with a 2% relative tolerance and no absolute floor.

This work does not run a real-chip transient simulation and does not decide the
full week-one gate. Day 5 still has to regenerate all three fixtures from a
clean checkout and make the mechanical go/kill decision.

## Claim boundary

OpenROAD's `write_pg_spice` command is the extraction boundary. It builds the
topology from the frozen DEF and LEF inputs, the platform `setRC.tcl`, OpenDB,
and OpenSTA power calculation, then prints resistances to seven significant
digits and currents to four. Droop independently parses this rounded
intermediate, stamps the reduced conductance equations, factors and solves them,
computes voltages and residuals, and renders the gate report.

Because Droop and PDNSim use the same OpenROAD-extracted network, fixture C
does **not** independently validate physical extraction. It validates the Rust
end-to-end worst-grid-node-drop result against one frozen PDNSim scalar on a
real full-chip network. The parser, signs, fixed-voltage handling, assembly,
solve, joins, and reporting are exercised and checked for internal consistency,
but the gate does not separately validate each of them against PDNSim. In
particular, the per-instance voltage distribution is published as diagnostic
evidence with no pass/fail threshold, exactly as required by the frozen
contract, and cannot support a claim that full voltage mapping was validated.
Every status document and evidence report must state this narrower limit. A
separate OpenDB geometry extractor remains later work and cannot be credited to
this gate.

## Options considered

1. **OpenROAD-emitted SPICE intermediate — selected.** This follows the project
   guide's preferred OpenROAD/OpenDB intermediate path, consumes the same
   `setRC.tcl` values, and is bounded day-4 work. Its shared-extraction limit is
   explicit above.
2. **Independent OpenDB geometry reconstruction — rejected for day 4.** Matching
   PDNSim requires polygon union, rectangle decomposition, node cleanup and
   merging, via-cut handling, top-layer filler nodes, strap source generation,
   terminal attachment, and per-instance current distribution. A coarse form
   would be independent but would not be a valid 2% comparison; a faithful form
   is a separate multi-day front-end project.
3. **Native DEF/LEF parser — rejected.** It is already outside the frozen scope,
   duplicates OpenDB, and adds no power-integrity evidence.

## Frozen inputs and derived outputs

The following frozen files are read and never edited:

- `fixtures/c_cpu/analyze.tcl`
- `fixtures/gate-reference.txt`
- the two LEFs, Liberty file, `setRC.tcl`, and full CPU DEF named by the frozen
  Tcl fixture

The harness asserts these identities before OpenROAD runs:

- `fixtures/gate-reference.txt`: SHA-256
  `f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c`
- `fixtures/c_cpu/analyze.tcl`: SHA-256
  `558a02321abd4b97b5b4c81561ca41f4f33f0ccccf5880bd0a6aa96e0f3a12ae`
- `6_final.def`: SHA-256
  `8f0f09f18ce0190de066d46c0bbfd465db1f6a2efba17aaed2e5c055d7717da2`
- technology LEF: SHA-256
  `8e99b4e8b016db0713029ebcae6b2cc2aedd9c2c49682e2f23521dd0b1a2085e`
- merged cell LEF: SHA-256
  `44180aaa0068b1fcb0789f128b090304c01ad48f511d3f7afa66c90b3e176ec5`
- Liberty file: SHA-256
  `ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9`
- `setRC.tcl`: SHA-256
  `6aeade350bf498177ea61506db8849a064a71848b05c18ad6a6e1fc5d62c962a`
- `openroad/orfs:latest` must resolve locally to image digest
  `sha256:1671deadac534ca2caf402d2b50d2ac8451f2cd2ed210c691e3b004dcc91ce75`
  and OpenROAD commit `20d2d5c16e`

The image tag is only a convenient launcher; the digest assertion is binding.
These checks pin the day-4 run to the files and tool world that produced the
frozen reference rather than merely recording whatever happens to be installed.

The day-4 exporter is `tools/export_fixture_c.tcl`. It writes only derived files
under `scratch/fixture-c` in the checkout that runs it:

- `pdnsim-baseline.csv`: the instance-voltage file produced by the frozen Tcl
  fixture before the export workaround
- `pdnsim-export.csv`: the instance-voltage file after the workaround
- `pdn.sp`: OpenROAD's complete SPICE representation

The Tcl exporter prints tagged metadata lines for the matched physical-only
cells. The Rust integration harness captures those lines and OpenROAD's stdout,
then combines them with the raw-file checks to write `export-manifest.txt`.
The manifest records the OpenROAD version and container image digest; the
literal 1.8 V, 1 GHz, and 0.5 activity operating point; input and output hashes;
matched cell counts and master names; element counts; current sum; and both
PDNSim report summaries. It also records minimum and maximum resistance and
conductance plus maximum assembled row width.

The large SPICE and CSV files are generated and hash-recorded, not committed.
The compact final comparison belongs in
`docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt`.

## OpenROAD export and the writer workaround

The exporter first sources `fixtures/c_cpu/analyze.tcl` unchanged. This produces
the baseline PDNSim solve and CSV using the frozen operating point. It copies
that CSV into the selected output directory.

OpenROAD commit `20d2d5c16e` has a `write_pg_spice` failure on this design: the
writer calls `currents.at()` for every VDD terminal, but filler and tap cells
have no Liberty power entry and therefore no current-map entry. The writer stops
with `map::at` after emitting only a prefix of its sinks.

The exporter applies this narrow workaround before a second analysis:

- match OpenDB master type `CORE_SPACER` only when the instance name starts with
  `FILLER_`, and `CORE_WELLTAP` only when it starts with `TAP_`;
- call `set_pdnsim_inst_power` with exactly 0.0 W for each match;
- record the count and master name of every match;
- rerun `analyze_power_grid` with the same VDD voltage, source type, corner, clock,
  activity, LEF, DEF, Liberty, and `setRC.tcl` state;
- write `pdnsim-export.csv`, then call `write_pg_spice`.

The integration harness rejects the export unless the two CSV files are
byte-identical and the two PDNSim summaries captured from stdout have identical
total power, average drop, worst drop, and percentage drop. This proves that
inserting explicit zero entries only makes the writer total; it does not change
the solved operating point. The Tcl exporter itself rejects any matched
instance outside those exact name-and-master-type pairs and stops if any raw
output is missing. The Rust harness, not Tcl, owns the byte comparison and the
complete manifest.

After normalizing OpenROAD's displayed units as exact decimal text, the fresh
baseline summary must also reproduce fixture C's frozen worst drop of
`1.20e-3 V` exactly at PDNSim's three-significant-figure report precision. A
self-consistent pair of runs from a drifted tool is therefore not accepted.

Exploration before this design produced byte-identical 158,036-row CSV files
and a complete 20 MB netlist with 270,281 resistors, 14,276 nonzero current
sinks, 4,360 fixed 1.8 V sources, and 0.297504248069 A total sink current. These
are observations to reproduce in the clean evidence run, not substitutes for
that run. A separate exploration also joined all 158,036 CSV rows to emitted
`ITermNode_*` names with no miss or duplicate. This justifies a hard zero-miss
rule; the clean run still derives and records its own row count. The explored
resistance range was 0.001 ohm to 2.749887 ohm, or 1000 S down to about
0.363651 S in conductance. The clean manifest reproduces and records the range
rather than treating this observation as evidence.

## Rust file boundaries

### `src/openroad_spice.rs`

Owns strict parsing and validation of the OpenROAD intermediate.

```rust
pub struct StaticPdn {
    pub node_names: Vec<String>,
    pub resistors: Vec<StaticResistor>,
    pub sinks: Vec<StaticSink>,
    pub fixed_voltages: Vec<FixedVoltage>,
}

pub fn parse_openroad_spice(text: &str) -> Result<StaticPdn, SpiceError>;
```

Supported records are exactly:

- `Rname node_a node_b R=<finite-positive-number>`
- `Iname node 0 DC <finite-number>`
- `Vname node 0 DC <finite-number>`
- comments, blank lines, and the known `.OPTION`, `.OP`, `.SAVE`, and `.END`
  footer directives

Unknown devices and directives are errors. Names must be unique. Current and
voltage sources must be grounded. Conflicting fixed voltages on one node are an
error; identical duplicates are deduplicated. Values use the emitted scientific
notation and do not need general SPICE suffix support. Ground is node zero.

Every non-ground node name must match exactly one of these grammars, with a
nonempty alphanumeric layer and unsigned decimal DBU coordinates:

- `Node_<layer>_<x_dbu>_<y_dbu>` for PDNSim grid nodes;
- `ITermNode_<layer>_<x_dbu>_<y_dbu>` for instance terminals;
- `BPinNode_<layer>_<x_dbu>_<y_dbu>` for boundary pins.

Any fourth prefix or malformed name rejects the export. All three categories
must be nonempty on fixture C, and their unique counts are recorded. The exact
OpenROAD source used here constructs its separately stored terminal and boundary
nodes with the latter two prefixes, so only the first category corresponds to
the grid-node loop used by the PDNSim worst-drop calculation.

### `src/reduced_dc.rs`

Owns the fixed-voltage nodal formulation, factorization, solve, and numerical
diagnostics without changing the day-2 MNA API.

```rust
pub enum ReducedFactorization { Lu, Cholesky }

pub struct ReducedDcResult {
    pub voltages: Vec<f64>,
    pub unknowns: usize,
    pub matrix_nonzeros: usize,
    pub max_abs_residual: f64,
    pub componentwise_backward_error: f64,
    pub max_abs_error_estimate: f64,
    pub assemble_seconds: f64,
    pub factor_seconds: f64,
    pub solve_seconds: f64,
}

pub fn solve_reduced_dc(
    pdn: &StaticPdn,
    method: ReducedFactorization,
) -> Result<ReducedDcResult, ReducedDcError>;
```

Every fixed-voltage node, including ground, is removed from the unknown vector.
For a resistor of conductance `g`:

- unknown-to-unknown stamps `+g` on both diagonals and `-g` on both off-diagonals;
- unknown-to-fixed stamps `+g` on the unknown diagonal and `+g * V_fixed`
  on its right-hand side;
- fixed-to-fixed needs no equation.

A sink current drawn from an unknown node subtracts from its right-hand side.
Negative OpenSTA power values therefore act as current injection; they are not
silently clamped. A current attached to a fixed node affects source-current and
power-balance diagnostics but not the unknown equations.

The reduced matrix is symmetric positive definite only when every unknown is
resistively connected to a fixed-voltage node. The solver checks this graph
condition before factorization. Non-finite stamps, singular factorization,
non-finite solutions, and missing nodes are errors.

Every candidate performs exactly one iterative-refinement step before metrics
are judged: compute `r = b - A*x` from the original assembled values, solve
`A*delta = r` with the same factorization, and replace `x` by `x + delta`.
After recomputing the final residual, one further solve estimates the remaining
voltage error but is not applied. This sequence is fixed before measurements;
there is no optional retry after a near miss.

The binding fixture-C gate result is always faer's sparse Cholesky solve. It
cannot change after the measurements, even if another benchmark candidate wins
the future backend decision. Cholesky must pass every numerical, determinism,
and thread-stability check or day 4 fails. Faer sparse LU is a mandatory
independent diagnostic cross-check. The returned full voltage vector restores
fixed nodes exactly.

### `src/fixture_c.rs`

Owns the PDNSim CSV parser, voltage join, metrics, frozen gate rule, and report.

```rust
pub struct FixtureCReport { /* parsed provenance, gate row, diagnostics */ }

pub fn compare_fixture_c(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
    pdnsim_csv: &str,
    frozen_reference_text: &str,
) -> Result<FixtureCReport, FixtureCError>;
```

The CSV parser keeps instance identity and converts the printed layer and
decimal-micron coordinates to the emitted node name
`ITermNode_<layer>_<x_dbu>_<y_dbu>`. Decimal conversion is exact at sky130's
1,000 database units per micron: it parses the sign, integer part, and fractional
digits as decimal integers, pads to the four printed decimal places, and divides
ten-thousandths of a micron by ten to obtain DBU. It never multiplies a binary
floating-point coordinate. Every derived CSV row must join to a Droop
voltage; unmatched or duplicate instance rows are errors. The row count is
derived from the file and recorded rather than built into program behavior.

The harness hash-checks `fixtures/gate-reference.txt`, passes its text to this
API, and parses fixture C's value and tolerance from the frozen row. Callers
cannot supply a replacement floating-point reference.

The report contains:

- the gated Droop worst drop across solved node names beginning `Node_`;
- the worst drop across instance terminal rows separately;
- frozen PDNSim worst drop, absolute error, percentage error, exact 2%
  tolerance, and pass/fail using unrounded values;
- matched row count;
- maximum, mean, RMS, p50, p90, p99, and p99.9 absolute per-instance voltage
  difference;
- the 50 largest diagnostic differences with instance, terminal, layer,
  coordinates, both voltages, and signed difference;
- parser and matrix counts, current and power balance, residual and remaining
  voltage-error estimates, stage timings, resistance and conductance ranges,
  maximum matrix row width, tool versions, and hashes;
- the explicit shared-extraction caveat.

Per-instance values remain diagnostic and cannot affect gate pass/fail. The
frozen gate passes only when
`abs(drop_powerscope - 1.20e-3) <= 0.02 * 1.20e-3`.

The `Node_*` restriction matches the installed OpenROAD commit's PDNSim report:
`IRSolver::getSolution` finds the worst voltage by iterating the network's grid
nodes, while the separately stored instance-terminal and boundary-pin nodes are
not candidates. Droop still solves and reports all parsed nodes.

## Numerical invariants

The real-fixture run is rejected before the gate row is rendered unless:

- every non-fixed node is resistively connected to a fixed source;
- all solved voltages are finite;
- the rounded-current power interval described below overlaps
  `[0.5355, 0.5365)` W, the decimal interval represented by PDNSim's displayed
  `0.536 W` report;
- every numerical survivor satisfies the derived componentwise backward-error
  and absolute-residual bounds described below after its fixed refinement step;
- the final-residual voltage-error estimate is at most 1e-6 V at every node;
- every numerical survivor differs from every other numerical survivor in worst
  drop by at most 1e-6 V; any outlier rejects the whole run rather than being
  discarded;
- the baseline and workaround PDNSim CSV files are byte-identical;
- the export is complete: it has a footer, at least one resistor, at least one
  sink, and at least one fixed source.

Power balance and source current are reported. They are diagnostics because the
SPICE intermediate does not print PDNSim's internal source-current vector.
Negative emitted currents remain signed current injection and are never
clamped. Their count and signed and absolute sums are reported. A voltage above
the rail is also reported, but is not itself a rejection because real injection
can produce it.

For each four-significant-digit SPICE current, the parser derives its decimal
half-unit-in-the-last-place directly from the emitted token. If the signed sum
is `S` and the sum of those half-units is `E`, the unrounded current must be in
`[S-E, S+E]`; multiplying that interval by 1.8 V gives the rounded-current
power interval. Requiring overlap with PDNSim's displayed-power interval
accounts for rounding on both sides without silently adding a fitted margin.
The signed sum is used for power; the magnitude sum is used only to scale the
current diagnostics.

Residual limits are derived from the assembled system rather than chosen as a
bare current constant. For each row, define
`s_i = abs(b_i) + sum_j(abs(A_ij) * abs(x_j))`. Let `k` be the maximum row
nonzero count plus two, `epsilon` be `f64::EPSILON`, and
`gamma_k = k*epsilon / (1 - k*epsilon)`. After the fixed refinement step:

- componentwise backward error
  `max_i(abs(r_i) / max(s_i, 1e-30 A))` must be at most `64*gamma_k`;
- maximum absolute residual must be at most
  `64*gamma_k*max_i(s_i)`.

The factor 64 is a precommitted floating-point safety allowance around the
row-dot-product bound; `k*epsilon >= 1` is an immediate error. The separate solve
of `A*error = r` must estimate no more than 1e-6 V remaining voltage error,
tying numerical acceptance directly to a value less than one twentieth of the
frozen 24 microvolt gate tolerance. That same 1e-6 V bound equals the stated
resolution of PDNSim's diagnostic CSV in the frozen contract and governs
cross-method and thread-stability comparisons.

## Test-first sequence

1. Parse a hand-written OpenROAD SPICE fragment, then reject each malformed or
   unsupported record before implementing the parser.
2. Stamp a one-node fixed-voltage resistor and sink with a closed-form answer,
   then implement the reduced equations.
3. Add graph-connectivity, duplicate-source, non-finite, sign, linearity, and
   singularity tests, plus a system with a wide conductance range that exercises
   the derived residual bound and fixed refinement step.
4. Cross-check reduced LU and Cholesky on fixtures A and B represented as static
   networks while preserving all existing MNA and transient tests.
5. Parse a small committed CSV fragment and prove exact decimal-to-DBU mapping,
   strict row coverage, percentile calculations, and the frozen 2% boundary.
6. Test the exporter statically for the exact frozen source, zero-power patterns,
   `setRC.tcl`, output names, and fail-closed checks.
7. Run the Docker/OpenROAD integration test explicitly. It generates raw files,
   verifies workaround inertness, parses and solves the full network, writes the
   compact evidence atomically, and asserts the frozen gate row.

The Docker test is marked ignored in ordinary `cargo test` because it requires
Docker, the ORFS image, and the external CPU design. Day-4 and day-5 evidence
commands must run it explicitly; a skipped test can never count as evidence.

## Solver benchmark and decision rule

The fixture-C harness measures on the generated full network:

1. current full MNA with faer sparse LU, timeboxed and allowed to report a
   measured resource failure without blocking the reduced solve; this is a
   baseline only and can never win the backend selection;
2. reduced fixed-voltage system with faer sparse LU;
3. reduced fixed-voltage system with faer sparse Cholesky;
4. reduced fixed-voltage system with pure-Rust `sprs-ldl` 0.10.0 as a benchmark
   dependency, using `sprs` 0.11.4.

Each reduced candidate runs as a separate process under `/usr/bin/time -l`,
three times with a fixed thread count. The report records peak resident memory
plus assembly, symbolic-analysis, numeric-factorization, and solve time. A
candidate is a *numerical survivor* when it completes within the resource
bounds, satisfies connectivity, produces finite voltages, and passes the
componentwise, absolute-residual, and remaining-voltage-error checks. This
definition governs the cross-method rule everywhere in the design and does not
depend on API reuse or determinism. Faer LU and faer Cholesky must both be
numerical survivors; otherwise day 4 fails. `sprs-ldl` may record a resource or
solve failure, but if it is a numerical survivor its result participates in the
all-survivor cross-method check. No numerical survivor may be removed to make
that check pass.

A numerical survivor is *selection-eligible* only when it exposes a reusable
symbolic and numeric factorization, its full-voltage output hash is
byte-identical across all three fixed-thread runs, and its required one-thread
versus eight-thread voltage vectors agree within 1e-6 V. Thread stability is
therefore mandatory for selection rather than merely measured. The binding faer
Cholesky candidate must be selection-eligible. A failure of its fixed-thread
determinism or thread-stability check fails day 4. Other candidates that fail
either check remain reported but cannot win selection.

A candidate that cannot finish within 120 seconds or 24 GiB is recorded as a
resource failure. If no reduced candidate is selection-eligible, day 4 fails.
Selection is total and follows these steps:

1. Choose the lowest-memory candidate by median peak resident bytes, then by
   lower median factor-plus-solve time, then by the fixed priority faer
   Cholesky, `sprs-ldl`, faer LU, considering selection-eligible candidates
   only. The minimum memory below always means the minimum over that same set.
2. Form the speed-exception set from every other selection-eligible candidate
   whose median factor-plus-solve time is at most half the chosen
   lowest-memory candidate's and whose median peak memory is no more than 1.25
   times the minimum.
3. If that set is nonempty, choose its lowest median factor-plus-solve time,
   then its lowest median memory, then the same fixed priority. Otherwise keep
   the lowest-memory candidate.

This selects an algorithm/backend, not a nominal dependency: the two faer
algorithms share one crate. `AGENTS.md` records the winning backend and faer's
continuing role in the existing MNA/transient path. The benchmark-only
`sprs-ldl` and `sprs` dependencies are removed if their backend loses and kept
if it wins. The fixture-C gate row remains bound to faer Cholesky regardless of
the benchmark winner. The report records every result, including failures, and
no runtime or scale claim is made from one design.

## Evidence and completion

Day 4 is complete only when:

1. the frozen fixture and reference hashes match their declared values;
2. the complete export is reproducible and the workaround is proven inert;
3. the full Rust solve satisfies every numerical invariant;
4. the single frozen fixture-C gate row is reported without changing its value
   or tolerance;
5. the per-instance row count derived from the fresh CSV is recorded, every row
   joins exactly once with zero join failures or duplicate instance rows, and
   the full set is summarized by the specified statistics and 50 largest
   differences;
6. the solver benchmark is recorded and the provisional crate decision is
   settled in `AGENTS.md`;
7. all existing and new tests pass;
8. a separate gpt-5.6-sol reviewer approves the implementation and evidence;
9. `README.md`, `AGENTS.md`, and the project status accurately describe what
   passed, the shared-extraction limit, and the single-scalar validation claim;
10. Graphify is refreshed after final review and reports no pending semantic
    update.

This completion does not authorize a go decision. Day 5 must run the complete
frozen A/B/C gate from a clean checkout. It also establishes no real-chip
transient, thermal, signoff, speed, or scale claim. If fixture C fails, the
failure and every mismatch are recorded without retuning the frozen reference,
tolerance, fixture, operating point, solver check, or node set.
