# Day 4 Fixture C Static Gate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development or superpowers:executing-plans to
> implement this plan task by task. Use superpowers:test-driven-development for
> every production-code change.

**Goal:** Export the frozen full-chip VDD network through OpenROAD, solve its
constant-current operating point in Rust, compare the binding worst grid-node
drop with the frozen PDNSim value, and settle the provisional sparse-backend
choice with recorded fixture-C measurements.

**Architecture:** OpenROAD's `write_pg_spice` output is the shared extraction
boundary. A strict parser preserves emitted decimal information and classifies
grid, instance-terminal, and boundary-pin nodes. A new reduced fixed-voltage
solver stamps only unknown voltages and supports faer LU, binding faer Cholesky,
and benchmark-only `sprs-ldl`. A pure fixture-C module owns CSV joining, frozen
reference parsing, diagnostics, and the one-scalar gate rule. An ignored
integration test owns Docker execution, identity checks, benchmark process
control, and atomic evidence writing.

**Tech stack:** Rust 2021; faer 0.24.4 sparse LU and Cholesky; temporary
`sprs` 0.11.4 and `sprs-ldl` 0.10.0 benchmark dependencies; OpenROAD
`26Q3-528-g20d2d5c16e` in the asserted ORFS image; OpenDB-backed
`write_pg_spice`; standard-library process control; sha2 0.10.

**Spec:**
`docs/superpowers/specs/2026-08-24-fixture-c-static-gate-design.md` is binding.
If this plan and that design differ, stop and follow the design.

---

## File map

- Create: `src/openroad_spice.rs` — strict OpenROAD SPICE parser, node classes,
  emitted-current decimal uncertainty, and topology statistics.
- Create: `src/reduced_dc.rs` — reduced system construction, connectivity,
  faer LU/Cholesky, `sprs-ldl`, fixed refinement, and numerical checks.
- Create: `src/fixture_c.rs` — frozen C reference, PDNSim CSV join, diagnostics,
  one-scalar gate comparison, and deterministic report.
- Create: `src/bin/fixture_c_bench.rs` — one-method process entry point with
  stable voltage and metrics output.
- Modify: `src/lib.rs` — export the three new library modules.
- Modify: `Cargo.toml` and `Cargo.lock` — add benchmark backends while measuring;
  remove `sprs`/`sprs-ldl` afterward if their backend loses.
- Create: `tools/export_fixture_c.tcl` — source the frozen analysis, apply the
  exact zero-power writer workaround, rerun, and emit complete SPICE.
- Create: `tests/fixture_c_openroad.rs` — ignored Docker integration, identity
  checks, process benchmark, comparison, manifest, and evidence generation.
- Create: `tests/fixtures/openroad_small.sp` — compact parser/join fixture using
  all three allowed node classes.
- Create: `tests/fixtures/pdnsim_small.csv` — compact six-decimal-voltage CSV.
- Generate, do not commit: `scratch/fixture-c/<run>/export-manifest.txt` — exact
  tool, operating-point, input/output, workaround, network, and matrix provenance
  for the raw export consumed by each full run.
- Create after the final clean run:
  `docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt`.
- Modify after independent review: `README.md` and `AGENTS.md` — report the
  final measured result and exact claim boundary.
- Refresh after review: Graphify graph, manifest, report, visualization, and
  label sidecars.

## Rules that apply to every task

- Do not edit the frozen contract, `fixtures/c_cpu/analyze.tcl`,
  `fixtures/gate-reference.txt`, or any named fixture input.
- Do not use the existing general SPICE parser for `write_pg_spice`; its accepted
  language is deliberately broader and its netlist model adds voltage-source
  branch unknowns that the reduced solve removes.
- The binding gate result is faer sparse Cholesky over `Node_*` names only.
- Per-instance differences are diagnostics. They never decide pass/fail.
- Unknown devices, directives, node prefixes, duplicate rows, and missing joins
  are errors. Do not add a warning-and-continue path.
- Run ordinary tests after every task. Run the ignored Docker test only when a
  committed tree is clean and no evidence file is being edited.
- Record every benchmark failure. Do not relax resource or numerical limits
  after observing fixture-C results.
- Use deterministic ordering whenever a hash or report depends on collection
  traversal.

### Task 0: Lock the approved implementation plan

**Files:**
- Modify: `AGENTS.md`
- Create: `docs/superpowers/plans/2026-08-24-fixture-c-static-gate.md`

- [ ] **Step 1: Record plan approval in the living guide**

Update only the day-4 status sentence to name this approved implementation plan
and say that no fixture-C result exists yet.

- [ ] **Step 2: Commit the exact approved plan before production work**

    git diff --check
    git add AGENTS.md docs/superpowers/plans/2026-08-24-fixture-c-static-gate.md
    GRAPHIFY_SKIP_HOOK=1 git commit -m "Plan fixture C static gate"
    git check-ignore -v scratch/fixture-c
    git status --short

Expected: the scratch path is ignored and status is empty. Skipping the hook is
intentional here because the project requires the substantive Graphify refresh
only after the implementation reviewer approves; Task 8 performs that refresh.

### Task 1: Parse the exact OpenROAD intermediate

**Files:**
- Create: `src/openroad_spice.rs`
- Create: `tests/fixtures/openroad_small.sp`
- Modify: `src/lib.rs`

- [ ] **Step 0: Confirm pinned tool entry points**

Run OpenROAD's own help under the asserted image and inspect faer 0.24.4's local
source plus the pinned `sprs-ldl` 0.10.0 source before depending on any API:

    printf '%s\n' 'help write_pg_spice' | ./tools/openroad -no_init -exit
    cargo info sprs-ldl@0.10.0
    rg -n '^C[[:space:]]+(total_power_W|worstcase_IR_V)[[:space:]]' fixtures/gate-reference.txt
    rg -n "pub struct SymbolicLlt|pub struct SymbolicLu|pub fn try_new_with_symbolic" \
      ~/.cargo/registry/src/*/faer-0.24.4/src/sparse/solvers.rs
    rg -n "pub struct LdlSymbolic|pub struct LdlNumeric|pub fn update" \
      ~/.cargo/registry/src/*/sprs-ldl-0.10.0/src/lib.rs
    graphify hook status
    graphify --help | rg '^  extract '
    git rev-parse --git-dir
    git rev-parse --git-common-dir
    sed -n '1,90p' "$(git rev-parse --git-path hooks/post-commit)"

Record the exact `write_pg_spice -net VDD -source_type STRAPS <output>` syntax
shown by the pinned OpenROAD help. The expected reusable-factor APIs are faer's
`SymbolicLlt::try_new` / `Llt::try_new_with_symbolic` and
`SymbolicLu::try_new` / `Lu::try_new_with_symbolic`, plus `sprs-ldl`'s
`Ldl::symbolic`, `LdlSymbolic::factor`, and `LdlNumeric::update`. The first
compiling Task 2 tests must prove these exact entry points before any fixture-C
measurement. The fixture-reference probe must show C's `total_power_W=0.536`
and `worstcase_IR_V=1.20e-3` before implementation relies on either field. Do
not add a fallback solver if a pinned API differs: use the pinned crate's real
reusable symbolic/numeric path, or mark that candidate ineligible. If the
binding Cholesky path cannot expose it, day 4 fails. Record that
this repository's installed
post-commit hook explicitly skips linked worktrees by comparing the worktree Git
directory with the common Git directory. Therefore intermediate commits do not
refresh or dirty this worktree's tracked Graphify output; the deferred final
refresh remains required. The first implementation commit below must verify this
claim empirically before later clean-tree checks rely on it.

- [ ] **Step 1: Add failing node-class and record tests**

Write unit tests for:

- a complete fragment containing `Node_*`, `ITermNode_*`, and `BPinNode_*`;
- resistor form `Rname a b R=<positive finite>`;
- grounded `I... DC` and `V... DC` records;
- the exact known footer directives;
- unique device names and deduplicated identical fixed voltages;
- rejection of a fourth prefix, malformed coordinates, unknown directives,
  non-grounded sources, duplicate devices, conflicting fixed voltages, and
  nonpositive or nonfinite resistance.

Run:

    cargo test openroad_spice::tests

Expected: FAIL because the module does not exist.

- [ ] **Step 2: Add the strict data model and parser**

Implement `StaticPdn`, `StaticResistor`, `StaticSink`, `FixedVoltage`,
`NodeClass`, and `SpiceError`. Intern node names in first-appearance order while
keeping a lookup map. Store the original current token beside its parsed value
and decimal half-unit-in-the-last-place. Accept only the approved record forms
and require a final `.END`.

Track unique counts for all three node classes plus resistance, conductance,
signed-current, absolute-current, and current-rounding ranges. Do not hardcode
the exploration counts. Add an optional DBU-per-micron provenance field to
`StaticPdn`: the pure SPICE parser leaves it unset, and the fixture-C harness
attaches the tagged OpenDB value exactly once. Reject a missing or second
attachment. This preserves the binding
`compare_fixture_c(pdn, reduced_result, pdnsim_csv, gate_reference_text)` API
while making coordinate conversion depend on recorded OpenDB metadata.

- [ ] **Step 3: Add decimal half-unit tests**

Cover positive, negative, zero, and exponent-shifted four-significant-digit
tokens. Assert that summing half-units produces the exact conservative interval
used by the power-overlap check.

- [ ] **Step 4: Run focused and full tests**

    cargo test openroad_spice::tests
    cargo test
    cargo clippy --all-targets --all-features -- -D warnings
    cargo fmt --all -- --check

Expected: all existing and new tests PASS.

- [ ] **Step 5: Commit**

    git add src/openroad_spice.rs src/lib.rs tests/fixtures/openroad_small.sp
    git commit -m "Parse OpenROAD power-grid output"
    git status --short graphify-out

Expected: the Graphify-only status is empty after the commit. If it is not,
stop and amend the workflow to include or suppress that output before any
evidence run; do not waive later clean-tree checks.

### Task 2: Build and solve the reduced fixed-voltage system

**Files:**
- Create: `src/reduced_dc.rs`
- Modify: `src/lib.rs`
- Modify: `Cargo.toml`
- Modify: `Cargo.lock`

- [ ] **Step 1: Add closed-form failing tests**

Test before implementation:

- 1.8 V fixed source, 0.5 ohm resistor, and 0.1 A sink gives 1.75 V;
- unknown-to-unknown, unknown-to-fixed, and fixed-to-fixed resistors stamp the
  approved signs;
- negative current raises voltage and is not clamped;
- multiple equal fixed sources are restored exactly;
- a disconnected unknown is rejected before factorization;
- a sink on a fixed node affects diagnostics but not the unknown equations.

Run:

    cargo test reduced_dc::tests

Expected: FAIL because the module does not exist.

- [ ] **Step 2: Add deterministic reduced assembly**

Build a `ReducedSystem` with sorted unknown-node indices, a canonical sparse
matrix, right-hand side, fixed-node map, row widths, and source/load diagnostics.
Check that every unknown reaches a fixed node by resistor graph traversal. Keep
the existing `mna.rs` API, the binding public `ReducedDcResult` fields, and
day-2/day-3 behavior unchanged. Carry maximum row nonzeros and the split stage
timings in a hidden public benchmark-support telemetry type because Cargo binary
and integration-test targets are separate crates and cannot access
`pub(crate)` library items. Expose only `#[doc(hidden)]` benchmark-support entry
points around the binding public solve and the removable `sprs-ldl` adapter;
`factor_seconds` in the core public result remains the binding combined
factorization value. Removing a losing backend removes only its hidden entry
point and does not change the designed core API.

- [ ] **Step 3: Implement binding faer Cholesky and mandatory faer LU**

Build symbolic analyses explicitly and separately from numeric factors. For
Cholesky use one `SymbolicLlt::try_new` value and create numeric
`Llt::try_new_with_symbolic` factors from it. For LU do the same with
`SymbolicLu::try_new` and `Lu::try_new_with_symbolic`. Expose one internal
factor interface that supports repeated solves so refinement and the final
error estimate reuse the same numeric factor. Record assembly, symbolic
analysis, numeric factorization, and solve time separately. Set faer's
parallelism from an explicit CLI/test argument rather than ambient defaults.

Add a reusable-symbolic test for each faer method. Assemble two matrices with
the same canonical sparsity pattern but different positive conductance values,
build the symbolic analysis once, create and solve both numeric factors from
that same symbolic value, and compare both solutions with closed-form answers.
Also assert one symbolic build and two numeric factor builds in the test
instrumentation. Failure makes that candidate ineligible; because Cholesky is
binding, its failure is a day-4 failure rather than permission to change the
method.

- [ ] **Step 4: Implement the fixed numerical sequence**

For every method:

1. solve `A*x=b`;
2. compute `r=b-A*x` from the canonical matrix values;
3. solve `A*delta=r` and apply exactly one refinement;
4. recompute the final residual;
5. solve once more for the un-applied remaining-voltage-error estimate;
6. compute `s_i`, maximum row width, `gamma_k`, componentwise backward error,
   absolute residual, and the 1 microvolt estimate verdict.

Add a wide-conductance test that would fail without scale-aware residuals and a
mutation test that flips the unknown-to-fixed RHS sign. Add explicit boundary
tests for the `max(s_i, 1e-30 A)` denominator, `k*epsilon >= 1` rejection, the
componentwise `64*gamma_k` bound, the absolute `64*gamma_k*max(s_i)` bound, and
the 1 microvolt remaining-error limit.

- [ ] **Step 5: Cross-check fixtures A and B in their static limits**

Create reduced static networks from the frozen DC fixtures and compare faer LU,
faer Cholesky, and existing `solve_dc_at` within 1e-9 V. This is a regression
check, not new gate evidence.

- [ ] **Step 6: Add `sprs-ldl` only after faer paths are green**

Add exact benchmark dependency versions, implement the same reusable solve
interface, and run the same unit tests and numerical sequence. Keep any adapter
isolated in `reduced_dc.rs` so it can be removed cleanly if it loses.
Keep the public `ReducedFactorization` enum at exactly `Lu` and `Cholesky`;
dispatch `sprs-ldl` through a separate `#[doc(hidden)]` public benchmark-support
function so the separate binary target can call it and losing-backend cleanup
cannot change the designed core API.
For the reuse test, build one `LdlSymbolic`, factor the first numeric matrix,
then call `LdlNumeric::update` with a second matrix having the same pattern and
different positive values. Solve and check both closed-form answers, and record
symbolic and numeric-factor time separately just as for faer.

- [ ] **Step 7: Verify**

    cargo test reduced_dc::tests
    cargo test
    cargo clippy --all-targets --all-features -- -D warnings
    cargo fmt --all -- --check

Expected: all commands PASS.

- [ ] **Step 8: Commit**

    git add src/reduced_dc.rs src/lib.rs Cargo.toml Cargo.lock
    git commit -m "Solve reduced static power grids"

### Task 3: Add the frozen fixture-C comparison and report

**Files:**
- Create: `src/fixture_c.rs`
- Create: `tests/fixtures/pdnsim_small.csv`
- Modify: `src/lib.rs`

- [ ] **Step 1: Add failing frozen-reference tests**

Parse fixture C only from the complete hash-checked reference text. Require
exactly one `worstcase_IR_V` row, 1.20e-3 V, and the fixed two-percent rule with
no absolute floor. Reject duplicate or missing C rows and caller-provided
replacement values.

Parse fixture C's `total_power_W` from that same hash-checked text. Add hard
power-overlap tests where an emitted-current rounding interval overlaps the
displayed `[0.5355, 0.5365)` W interval, touches its closed lower edge, touches
its open upper edge, misses below, and misses above. This is a pre-gate numerical
invariant owned by `fixture_c.rs`, not a second gated metric.

Require the parsed displayed power to be exactly `0.536 W` and derive its
half-open decimal rounding interval in code; assert the result is exactly
`[0.5355, 0.5365)` W rather than supplying those endpoints independently.
Represent every displayed-power endpoint and every summed current-token
endpoint as an exact decimal mantissa plus base-10 exponent (or an equivalent
integer rational). Perform the interval-intersection decision without converting
endpoints to `f64`; convert only the already-decided values for report display.
Derive the two-percent voltage tolerance with the same exact-decimal machinery,
assert the exact value is 24 microvolts, and convert that single derived decimal
to `f64` only for the final raw-voltage gate comparison. Do not compare two
independently rounded `f64` tolerance expressions for equality.

Validate the uniform parsed fixed-source rail before this check. If the signed
emitted-current sum is `S`, its summed decimal half-units are `E`, and the rail
is `V`, compare the closed exported interval `[V*(S-E), V*(S+E)]` with the
half-open displayed-power interval. PDNSim/OpenSTA reports total instance power
at the nominal net voltage and forms exported sink currents as instance power
divided by that same net voltage; it is not recomputing cell power at each
solved drooped node. Interval intersection is the hard acceptance rule. Touching
the closed lower edge passes; touching only the open upper edge fails. Any miss
rejects the run before the gate row is rendered.

Add a sign-convention test in which a positive grounded `I` record contributes
positive consumed power, while a negative record reduces the signed sum. The
full integration test must also assert that the real export's signed total is
positive before applying the power interval.

- [ ] **Step 2: Add failing CSV and exact-coordinate tests**

Cover:

- the exact six-column header;
- four-decimal-micron coordinates converted by decimal integer arithmetic using
  a `dbu_per_micron` value supplied by tagged OpenDB metadata;
- successful joins at both 1,000 and 2,000 DBU per micron;
- rejection when the decimal coordinate conversion has a nonzero DBU remainder;
- positive and zero coordinates, malformed precision, missing columns, duplicate
  instance rows, and nonfinite voltages;
- exact joins to `ITermNode_*` and hard failure for one missing join.

The integration path obtains DBU per micron only from the single-attachment
provenance field on `StaticPdn`; tests attach 1,000 and 2,000 explicitly. The
public comparison signature remains the binding four-argument signature and
does not gain an untracked DBU parameter.

- [ ] **Step 3: Implement diagnostics and deterministic ordering**

Calculate maximum, mean, RMS, p50, p90, p99, and p99.9 absolute differences.
For each percentile use nearest rank on the nonempty ascending values:
`sorted[ceil(p*n)-1]`. Add explicit small odd/even-size tests for every named
percentile.
Sort the largest 50 by descending absolute difference, then instance, terminal,
layer, X, and Y as stable tie-breakers. Add a test with more than 50 tied and
untied rows that proves both truncation and the complete tie-break order. Report
the row count and zero misses;
do not write all 158,036 rows into the compact evidence file.

- [ ] **Step 4: Implement the binding scalar gate**

Require every parsed fixed-voltage source to have one identical voltage, assert
that value is exactly the frozen 1.8 V rail, and use that derived value. Find the
minimum voltage over `Node_*` only, compute `rail-min`, and derive the tolerance
as `0.02 * parsed_reference_drop` rather than a second literal; assert it equals
24e-6 V in the exact-decimal representation described in Step 1. Apply the
inclusive `absolute_error <= tolerance` rule after the one exact-to-`f64`
conversion. Reject unequal or non-1.8 V fixed-source voltages. Report instance and
boundary-node minima separately as diagnostics. Verify with tests just inside,
on, and outside the tolerance boundary.

- [ ] **Step 5: Render stable text**

Include the measured commit SHA; hashes; tool and container identities; literal
1.8 V, 1 GHz, and 0.5 activity; matched physical-cell counts and master names;
both PDNSim summaries; export/workaround equality; node/device/matrix counts;
signed and absolute current sums; negative-current count; current rounding
interval and its hard overlap verdict; minimum and maximum resistance and
conductance; maximum matrix row width and assembly, symbolic-analysis,
numeric-factorization, and solve timing copied from the checked harness
telemetry;
power balance and source current; residual and remaining-error checks; count
and maximum amount of any solved voltage above the 1.8 V rail; shared-extraction
caveat; single-scalar claim; diagnostic percentiles; top 50; benchmark table;
binding gate row; and the statement that day 5 still decides go/kill. Each top-50
row contains rank, instance, terminal, layer, X DBU, Y DBU, PDNSim voltage,
Droop voltage, signed difference, and absolute difference. Keep pass/fail
decisions on raw values before formatting.

- [ ] **Step 6: Verify and commit**

    cargo test fixture_c::tests
    cargo test
    cargo clippy --all-targets --all-features -- -D warnings
    cargo fmt --all -- --check
    git add src/fixture_c.rs src/lib.rs tests/fixtures/pdnsim_small.csv
    git commit -m "Compare fixture C with PDNSim"

### Task 4: Export fixture C and prove the writer workaround is inert

**Files:**
- Create: `tools/export_fixture_c.tcl`
- Create: `tests/fixture_c_openroad.rs`

- [ ] **Step 1: Add a static failing exporter test**

In the integration test, inspect the Tcl text and require:

- sourcing the frozen `fixtures/c_cpu/analyze.tcl` rather than copying it;
- `CORE_SPACER` paired only with `FILLER_*`;
- `CORE_WELLTAP` paired only with `TAP_*`;
- exactly 0.0 W `set_pdnsim_inst_power` calls;
- the unchanged corner, 1.8 V VDD, STRAPS source type, clock, activity, and
  `setRC.tcl` state inherited from the frozen script;
- separate baseline/export CSV names and `write_pg_spice -net VDD`;
- tagged count/master metadata, OpenDB `dbu_per_micron`, and fail-closed
  missing-output checks.

Run:

    cargo test --test fixture_c_openroad exporter_contract -- --exact

Expected: FAIL because the exporter does not exist.

- [ ] **Step 2: Implement the Tcl exporter**

Accept an explicit output directory argument. Source the frozen script, copy its
fixed baseline CSV, walk all block instances through OpenDB, validate both name
and master type, set only the physical filler/tap instances to 0.0 W, rerun
PDNSim with the same state, write the export CSV, then call:

    write_pg_spice -net VDD -source_type STRAPS <output>/pdn.sp

Print tagged metadata to stdout. Exit nonzero on any mismatch or missing file.
This spelling is the exact syntax verified from the pinned OpenROAD help in
Task 1; if that probe disagrees, stop before implementing instead of guessing.
Obtain database units per micron from the loaded OpenDB technology object; do
not print a Tcl constant. The Rust harness must assert that the fresh value is
exactly 1,000 for this frozen fixture and record it.

- [ ] **Step 3: Add the ignored Docker integration shell**

Before launching OpenROAD, assert every literal file hash, Docker image digest,
and OpenROAD commit from the design. Capture stdout and stderr without session
IDs. After the run, require byte-identical CSVs, identical baseline/workaround
summary fields, and an exact fresh `1.20e-3 V` displayed worst drop after exact
decimal unit normalization from OpenROAD's printed unit to volts.

After parsing the raw outputs, atomically write `<output>/export-manifest.txt`.
It must contain the OpenROAD version and
container digest; literal 1.8 V, 1 GHz, and 0.5 activity; DBU per micron; every
input and output SHA-256; analysis corner; matched physical-cell count and master names; node
class and element counts; signed and absolute current sums; current-rounding
interval; both PDNSim report summaries; minimum and maximum resistance and
conductance; maximum assembled row width; and complete-footer status. Reject the
run unless all three node classes are nonempty, there is at least one resistor,
sink, and fixed source, the real signed current sum is positive, and every
manifest field is present. The compact evidence report later copies these
fields so provenance remains durable after ignored scratch is removed.

Mark the end-to-end test `#[ignore = "requires frozen OpenROAD fixture C"]`.
The ordinary test still checks the exporter contract and hash constants without
Docker. Add an ordinary test for the atomic evidence writer: it succeeds only
when the target is absent, cleans up its temporary file on failure, and refuses
to overwrite an existing evidence file.

- [ ] **Step 4: Run only the non-Docker checks and commit**

    cargo test --test fixture_c_openroad exporter_contract -- --exact
    cargo test
    cargo fmt --all -- --check
    git add tools/export_fixture_c.tcl tests/fixture_c_openroad.rs
    git commit -m "Export the full fixture C power grid"

### Task 5: Add the separate-process benchmark harness

**Files:**
- Create: `src/bin/fixture_c_bench.rs`
- Modify: `tests/fixture_c_openroad.rs`

- [ ] **Step 1: Add failing CLI argument and stable-output tests**

Cover exact methods `faer-cholesky`, `faer-lu`, `sprs-ldl`, and `full-mna`;
explicit thread counts; unknown method rejection; atomic metrics/voltage output;
sorted `node<TAB>hex-f64` voltage records; and hashes computed from only that
stable voltage file. Require metrics fields for assembly, symbolic analysis,
numeric factorization, solve, symbolic-build count, numeric-factor-build count,
and the reusable-symbolic preflight verdict. The result record must also carry
every non-vector field needed to reconstruct the binding `ReducedDcResult`:
unknown count, matrix nonzeros, maximum absolute residual, componentwise
backward error, maximum absolute remaining-error estimate, and the binding
combined factor time. Add a round-trip test that reconstructs a result and
rejects a missing, duplicate, or nonfinite field.

- [ ] **Step 2: Implement one-candidate process execution**

The binary parses one generated SPICE file, sets the requested thread count,
runs one method, and writes deterministic machine-readable metrics. `full-mna`
converts the static PDN to the existing MNA representation and is always marked
baseline-only. Before the timed primary solve, each reduced candidate performs
an untimed same-pattern reuse preflight: build symbolic analysis once, build and
solve a numeric factor for the original values, update or rebuild only the
numeric factor for deterministically scaled positive values using the same
symbolic object, and verify both results with the same residual, backward-error,
and remaining-voltage-error checks used by a primary solve. Also assert an
identical canonical sparsity fingerprint. Report `symbolic_builds=1`,
`numeric_factorizations=2`, and `symbolic_reuse=PASS`; otherwise the candidate
is ineligible. The recorded primary timings exclude this preflight and split
assembly, symbolic analysis, numeric factorization, and solve.

- [ ] **Step 3: Implement parent-side time and memory control**

From the ignored integration test, prebuild the release binary, then launch each
candidate as its own Unix process group under `/usr/bin/time -l`. Poll the whole
group's resident memory every 50 ms through `ps`, whose macOS RSS values are
KiB; sum them with checked integer arithmetic and multiply by 1024 before
comparing bytes. Kill the process group at 120 seconds or 24 GiB, wait until
every member is gone, and only then start another candidate. Record the 50 ms
interval, timeout, memory limit, signal, nonzero exit, sampled group peak bytes,
and `time -l` peak resident bytes when present. A killed or malformed timing
wrapper is a resource failure, never a zero-memory result. Do not count release
compilation in candidate time.

Unit-test process-group cleanup with a helper that spawns a grandchild. Also
test macOS `time -l` parsing, its byte units, `ps` KiB-to-byte conversion,
checked sampled group-RSS aggregation, missing output, and the 24 GiB boundary.
The conservative per-run peak is always the larger of the sampled group peak and
the `time -l` peak; polling may miss a short peak, so their difference is
recorded but never invalidates an otherwise complete measurement. Never kill
only the `time` wrapper. A completed run whose conservative peak exceeds 24 GiB
is a resource failure even if the sampler did not kill it in time. Add pass/fail
tests immediately below, exactly on, and immediately above the completed-run
24 GiB boundary.

- [ ] **Step 4: Implement the prewritten repetitions and selection**

Use one thread for the three fixed-thread determinism runs. Then run the required
eight-thread comparison. Identical voltage hashes are required only across the
three one-thread runs. One-thread versus eight-thread and cross-method voltage
vectors use different designed scopes: one-thread versus eight-thread compares
the full voltage vector at a maximum absolute difference of 1e-6 V, while the
cross-method binding check compares worst-drop scalars at 1e-6 V and reports the
full-vector maximum only as a diagnostic. Neither comparison uses a hash. For
selection, factor-plus-solve is exactly symbolic-analysis time plus
numeric-factorization time plus solve time; it excludes assembly and reuse
preflight. The candidate's selection time is the median of that sum from the
three one-thread runs, and its selection memory is the median conservative per-run
peak from those same three runs. The eight-thread run is reported and used only
for thread stability; it never contributes to the selection time or memory.
Verify:

- binding faer Cholesky and faer LU are numerical survivors;
- binding faer Cholesky has identical voltage hashes across all three one-thread
  runs; any mismatch fails day 4 and prevents rendering a binding gate row;
- the binding gate execution is the first one-thread `faer-cholesky` process
  result, and it may be passed to `compare_fixture_c` only after its hash equals
  the other two one-thread Cholesky hashes; reconstruct its `ReducedDcResult`
  from the checked result record and the checked stable voltage file, with fixed
  voltages restored exactly;
- every reduced numerical survivor enters the 1 microvolt cross-method check,
  whose worst-drop scalar and diagnostic full-vector maximum are both computed
  over `NodeClass::Grid` only; any scalar outlier rejects the whole run and may
  not be discarded;
- selection eligibility requires reusable factors, identical three-run voltage
  hashes, and one-versus-eight-thread agreement;
- memory, speed-exception, and fixed-priority tie rules exactly match the design.

The `full-mna` run is solely a time/memory feasibility baseline. Even if it
finishes, it is not a reduced numerical survivor, never enters cross-method
rejection or backend selection, and cannot invalidate the binding result. Its
worst grid-node drop and maximum grid-vector difference are reported only as
diagnostics when available. Print its worst-drop difference beside the reduced
1 microvolt cross-method limit so any large disagreement is visible, while
labeling it explicitly non-gating. Timeout, memory failure, or numerical failure is
recorded as the baseline outcome required by the design.

Unit-test selection with exact memory ties, exact time ties, two simultaneous
speed exceptions, no eligible candidate, a nondeterministic candidate, and a
numerical outlier. Add explicit one-versus-eight-thread pass tests at exactly
1e-6 V and fail tests just outside it.

- [ ] **Step 5: Verify and commit**

    cargo test --bin fixture_c_bench
    cargo test --test fixture_c_openroad benchmark_selection
    cargo test
    cargo clippy --all-targets --all-features -- -D warnings
    cargo fmt --all -- --check
    git add src/bin/fixture_c_bench.rs tests/fixture_c_openroad.rs
    git commit -m "Benchmark fixture C solver backends"

### Task 6: Run a preliminary full fixture-C measurement

**Files:**
- Generated only under: `scratch/fixture-c/`
- No tracked files change in this preliminary task.

- [ ] **Step 1: Confirm a clean committed tree**

    git status --short
    git log -1 --oneline
    mkdir -p scratch/fixture-c
    test ! -e scratch/fixture-c/preliminary-1

Expected: no output from status and no existing preliminary target. If the
target exists, stop and inspect it; never overwrite or silently delete it.

- [ ] **Step 2: Run the ignored full integration test**

    POWERSCOPE_FIXTURE_C_RAW_DIR=scratch/fixture-c/preliminary-1 \
      POWERSCOPE_FIXTURE_C_EVIDENCE=scratch/fixture-c/preliminary-1/report.txt \
      cargo test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture
    test -s scratch/fixture-c/preliminary-1/report.txt
    test -s scratch/fixture-c/preliminary-1/export-manifest.txt

Expected: exporter identities and workaround checks PASS; all rows join; binding
faer Cholesky produces a gate row; parsed OpenDB units and uniform fixed rail are
used; the rounded-current interval overlaps the frozen displayed-power interval;
and every benchmark result or resource failure is recorded. Treat a gate FAIL
as evidence, not permission to change the fixture.

The two nonempty-file assertions make a zero-test match fail the workflow even
though Cargo itself exits successfully when an exact filter runs no tests.

- [ ] **Step 3: Check the backend rule without changing the tree**

Read only the generated preliminary benchmark decision and confirm the total
selection rule produced either one winner or the explicit `winner=none` result.
Keep every candidate, dependency, and adapter unchanged through independent
review and the final evidence run so the committed evidence measures every
backend that decided the outcome. A preliminary `winner=none` is reported to the
reviewer and may be rerun only after an accepted review finding changes parser,
assembly, solver, or harness code; the rerun count and every prior verdict must
be carried into the final report. Each allowed rerun increments the suffix
exactly once (`preliminary-2`, then `preliminary-3`) and never overwrites an
earlier directory. Scratch is not evidence and no status document may cite its
numbers as final.

- [ ] **Step 4: Re-run ordinary verification**

    cargo test
    cargo clippy --all-targets --all-features -- -D warnings
    cargo fmt --all -- --check
    git diff --check
    git status --short

Expected: all commands PASS and `git status --short` remains empty because all
preliminary products live under ignored scratch paths.

### Task 7: Obtain independent implementation review and close findings

**Files:** all changed implementation, tests, and generated preliminary metrics.

- [ ] **Step 1: Assign a separate gpt-5.6-sol reviewer at high effort**

Ask it to review the branch against the approved design and frozen contract,
with emphasis on node population, source signs, fixed-node stamping, decimal
rounding, residual math, ignored-test behavior, benchmark selection, and claim
scope. The reviewer must not be an implementation agent.

- [ ] **Step 2: Address every accepted finding with TDD**

For each code fix, first add a failing focused test, then make it pass. If a
finding disputes the frozen design, report it rather than silently changing the
gate. Re-run the reviewer until it explicitly approves.

- [ ] **Step 3: Verify the approved tree**

    cargo test
    cargo clippy --all-targets --all-features -- -D warnings
    cargo fmt --all -- --check
    git diff --check

- [ ] **Step 4: Commit review fixes**

    git add src Cargo.toml Cargo.lock tools/export_fixture_c.tcl tests
    git commit -m "Address fixture C review findings"

### Task 8: Produce final evidence, update status, and refresh Graphify

**Files:**
- Create: `docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt`
- Modify: `README.md`
- Modify: `AGENTS.md`
- Refresh: `graphify-out/`

- [ ] **Step 1: Run final evidence from the clean reviewed commit**

    git status --short
    test ! -e docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt
    test ! -e scratch/fixture-c/final-1
    POWERSCOPE_FIXTURE_C_RAW_DIR=scratch/fixture-c/final-1 \
      POWERSCOPE_FIXTURE_C_EVIDENCE=docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt \
      cargo test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture
    test -s docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt
    test -s scratch/fixture-c/final-1/export-manifest.txt

Require clean status before the command. The test writes the compact evidence
atomically only after all identity, export, solve, join, benchmark, and report
checks complete. It refuses to overwrite an existing evidence file. Strip
absolute paths and process/session identifiers. This is the only
evidence-producing fixture-C run in Task 8.

The report records how many earlier full fixture-C runs occurred and each prior
gate/backend verdict, plus `git rev-parse HEAD` for the clean reviewed commit
that produced it. A failure report is complete only if it records `status=FAIL`,
the failing phase and exact reason, run suffix, commit SHA, every input identity
and hash check reached before failure, tool/container identity when execution
reached that point, all available candidate or gate results, and explicit
`NOT_RUN` markers for every later phase. A nonzero test exit is allowed to
proceed to Step 2 only when the newly written evidence meets that minimum and
records one of the predeclared failure states below. Any other nonzero exit or
incomplete evidence stops the task without interpreting partial output.

- [ ] **Step 2: Classify the evidence without changing code or status**

Inspect the report and raw manifest. Require that the report already contains
the actual gate state, solver diagnostics, diagnostic instance-voltage
differences, benchmark winner/failures, exact command, hashes, manifest fields,
shared-extraction caveat, prior-run history, and faer's continuing role in the
existing MNA/transient path. Do not yet edit `README.md`, `AGENTS.md`, backend
code, or dependencies. Classify exactly one branch:

1. **Gate PASS and one backend winner.** Record the gate row, absolute and
   percentage error. Determine the backend cleanup required by the evidence,
   but defer both status edits and cleanup until the evidence reviewer approves.
2. **Rendered gate row FAILS the frozen 24 microvolt tolerance.** Preserve the
   failing row, absolute and percentage error, and every mismatch. Determine
   that every backend and dependency must remain unchanged for audit.
3. **No binding gate row.** This includes `winner=none` and any failed pre-gate
   identity, export, join, connectivity, numerical, determinism, or power
   invariant. Require the exact failed checks and every candidate result, and
   determine that every backend and dependency must remain unchanged for audit.

For branches 2 and 3, the integration test writes complete failure evidence
before returning nonzero. Do not rerun fixture C in any branch merely because
the outcome is unfavorable.

- [ ] **Step 3: Verify the evidence-bearing tree without rerunning fixture C**

    cargo fmt --all -- --check
    cargo clippy --all-targets --all-features -- -D warnings
    cargo test
    git diff --check

Do not rerun the ignored evidence test here: the tree now contains the evidence
and a second benchmark would produce different timing data. At this point the
only intended tracked change is the new evidence file.

- [ ] **Step 4: Obtain independent evidence approval**

Send the complete evidence file, manifest, exact command/output, prior-run
history, and clean reviewed commit SHA to the independent gpt-5.6-sol reviewer
from Task 7. Require explicit approval that all required fields are present,
the report is internally consistent, and the selected branch above is correct.

An evidence-text-only finding may be fixed without rerunning fixture C,
followed by another review. A finding that requires changing parser, assembly,
solver, gate, exporter, benchmark, or integration-harness behavior invalidates
the current evidence. Move it to
`docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check-attempt-<n>.txt`,
then immediately commit that attempt file by itself:

    git add docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check-attempt-<n>.txt
    GRAPHIFY_SKIP_HOOK=1 git commit -m "Preserve invalidated fixture C evidence attempt"
    git status --short

Status must be empty after this commit. Return to Task 7 for a test-first fix
and implementation approval, commit that fix, and rerun Task 8 from a clean tree
using the next exact raw-directory suffix (`final-2`, then `final-3`). Restore
the main evidence target only by moving the prior file to its attempt name.
Every preserved attempt and verdict is included in the next report's run history
and the final commit.

- [ ] **Step 5: Apply the approved status and conditional backend cleanup**

Only after evidence approval, update `README.md` and `AGENTS.md` from the
approved branch:

1. **PASS:** mark only day 4 complete, state that day 5 and the go/kill decision
   remain, and include the gate row plus absolute and percentage error. Apply
   the backend rule only from the approved evidence. If `sprs-ldl` loses, remove
   its dependencies, adapter, CLI method, and backend-only tests; if it wins,
   keep them. Preserve all deciding measurements in the already-approved
   evidence. Do not rerun fixture C.
2. **Rendered gate FAIL:** mark day 4 `FAIL: fixture C outside frozen
   tolerance`, preserve the failing scalar and mismatches, keep every backend,
   and do not mark day 4 complete.
3. **No gate row:** mark day 4 `FAIL: <predeclared reason>`, list the failed
   checks, keep every backend, and do not mark day 4 complete.

Run ordinary verification again. Send the complete `README.md`/`AGENTS.md` diff
and any losing-backend cleanup diff to the same reviewer. Require explicit
approval that the public claim matches the approved evidence and cleanup did
not alter the binding faer Cholesky path. Text or cleanup-only findings may be
fixed and re-reviewed without rerunning fixture C. If this review uncovers a
behavioral defect in parser, assembly, solver, gate, exporter, benchmark, or
integration-harness code, the evidence is invalid: restore the uncommitted
status/cleanup edits to the last reviewed commit with a narrow `apply_patch`,
move and commit the evidence attempt exactly as in Step 4, verify clean status,
and return to Task 7.

- [ ] **Step 6: Refresh Graphify semantics only after final reviewer approval**

    graphify check-update .
    graphify extract .
    graphify check-update .
    graphify query "What implements and validates the fixture C static gate, and what does its result prove?" --budget 4000
    graphify global add graphify-out/graph.json --as powerscope

The first check is expected to report the pending code-and-document change. The
full extract refreshes semantic document content as well as code structure; a
code-only `graphify update .` is insufficient after README, AGENTS, and evidence
changes. Verify the second check reports no pending semantic refresh,
then inspect the graph manifest/report for the new parser, reduced solver,
fixture-C comparison, benchmark binary, exporter, integration test, and updated
claim boundary. Publishing the refreshed worktree graph under the stable
`powerscope` tag makes the approved day-4 graph visible to later cross-project
queries.

- [ ] **Step 7: Commit the final approved evidence and graph**

    git add README.md AGENTS.md Cargo.toml Cargo.lock src/reduced_dc.rs src/bin/fixture_c_bench.rs tests/fixture_c_openroad.rs docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check*.txt graphify-out
    git commit -m "Record fixture C static gate evidence"

- [ ] **Step 8: Final clean-checkout proof**

    git status --short
    cargo test
    graphify check-update .

Expected: clean tree, all tests PASS, and no pending Graphify update. Do not make
the day-5 go/kill decision in this task.
