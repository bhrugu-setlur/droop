# Five-cell current validation design

Revision R2 — 2026-08-28. Proposed for user review after technical review.
The user approved the scope and five-cell shortlist. This document does not
approve implementation or claim that a current model already passes.

## 1. Purpose and limits

Build and test a small model that predicts the supply current of five SKY130 HD
cells during one controlled input change. Compare its predictions with new,
converged transistor-level ngspice simulations. Test energy, current shape and
activity timing separately. The output is a measured error report and a small
current library, not a full-chip droop result.

The narrow possible claim is interpolation accuracy for these five exact cell
variants, the stated states and input changes, and the listed held-out load/slew points
at typical process, 1.8 V and 25 C. A passing result establishes accuracy only
at those listed conditions. The rectangle defines where interpolation is
allowed, not a worst-case error bound throughout it; its centers are not
assumed to be worst-case electrical conditions. Slew means the time an input takes to change
between the library's stated voltage thresholds. Both training and reference
use the same device-model family; this is not independent validation of those
models or measurements on silicon. It says nothing about other cells, voltage
corners, arbitrary event sequences, or the whole CPU. Input-pin charging energy comes from the ideal input
sources, outside this cell supply measurement; later CPU work must assign
that energy through the upstream driver's load without counting it twice.

Leave all existing week-one numerical and runner code, fixtures, thresholds,
results and the final-4 label and
prefix unchanged. Never rerun final-4. CPU activity mapping, power-grid
capacitance, source delivery to the RC solver, whole-CPU runs, speed/scale
claims, UI and thermal work are later tasks. RLC, GPU and ML are out of scope.
The existing CPU remains the eventual whole-design vehicle; no cut-out grid
with invented supply boundaries is introduced here.

## 2. Selected cells and observed inputs

All names have prefix `sky130_fd_sc_hd__`:

- `inv_1`: 91 instances; simple inversion and debugging baseline.
- `nand2_1`: 847; current dependence on the other input's state.
- `mux2_2`: 1,282; data and selection changes, including unchanged output.
- `clkbuf_16`: 573; a clock-distribution cell at the actual selected drive size.
- `edfxtp_1`: 2,172; clock, stored data and enable behavior.

These count exact cell-type tokens in instance declarations, not substrings
(for example, `inv_16` is not `inv_1`). They are not shares of power or
coverage of all physical cells. The inspected file's SHA-256 is
`861852dd317f00ce6f9ea6ea05ebc3f585d98bf7ef272ef9e4a593b1f0de9193`.
Its locator is `openroad/work/results/sky130hd/cpu8/base/6_final.v` in the
separate CPU repository. No CPU file is modified. Counts do not determine
which electrical cases pass. A missing model blocks its cell; it does not
permit silent substitution or a five-cell pass based on fewer cells.

Planning has confirmed the netlist and DEF exist and that fixture C names a
TT/25 C/1.8 V Liberty file inside ORFS. Native access to a matching cell SPICE
and device-model include set has NOT been proven. Finding a public file or an
extracted CPU netlist is not proof that ngspice can simulate the cell.

## 3. Chosen model and alternatives

Use a table of current waveforms measured at calibration conditions. For a new
input slew and output load inside the table's range, linearly interpolate the
four neighboring waveforms, point by point on one shared time grid. Use linear
physical units, not logarithmic weights. Align every waveform to the changing
input's 50%-of-supply crossing; do not align or shift using the reference output
or current peak. A query at a calibration grid point returns that stored curve.
Outside-range queries and unknown cells, states or events return errors.

Each table belongs to one exact cell and one exact event/preparation class.
Keep signed supply current, including current returned to the supply; do not
clip negative values, force an analytic pulse, or normalize to Liberty energy.
There is no extrapolation across states or cells, arbitrary pulse superposition,
or prediction for closely spaced events. The first model predicts only the
single-event experiments below, including their preparation history.

This tests an interpolation model, not generalization to unseen cell types.
Compressing a reference waveform and testing against that same waveform is
only a conversion check. Final test conditions have no stored reference in
the model and cannot be used for model construction.

A Liberty-energy value plus an assumed triangle/trapezoid is simpler, but does
not supply a measured current shape. It remains a possible later comparator,
not this phase's binding model. Running transistor simulation for every query
would remove the reduced model entirely and is the reference, not a candidate.

## 4. Input changes and states

Change exactly one input per experiment; all other inputs stay at a known 0 or
1. Use ideal voltage sources with linear PWL ramps between 0 and 1.8 V,
where PWL means connected straight-line segments, and an explicit grounded output
capacitor. Body and supply pins follow the exact cell SPICE declaration.

The fixed event catalogue is:

- Inverter and clock buffer: rise and fall, two classes each.
- NAND: either input rising/falling, with the other input 0/1: eight classes.
- Selector: each of A0, A1 and S rising/falling, with every binary assignment of
  the other two inputs: 24 classes. Keep cases where the output stays unchanged.
- Enabled storage: each of CLK, D and DE rising/falling, for both stored Q
  values and all four assignments of the other two inputs: 48 classes.

Total: 84 classes. Confirm pin names and functions against the pinned cell
sources before any experiment. For storage, start with CLK=0, DE=1 and D equal to the required Q, then
apply a clean rising clock edge and settle. For a pre-event CLK=1, keep it
high while setting D/DE to the required stable values. For a pre-event CLK=0,
first lower CLK, then set D/DE. In neither branch is there another rising
edge; after settling, Q is still the prepared value. This constructs every
listed external pre-state. Pin moves during preparation are separated by
settling intervals, never simultaneous. Record and verify the full recipe.
All 48 classes are conditional on that preparation history. The expected Q changes only on a rising
clock with enable high; otherwise it holds. Verify output truth and known
initial/final states in every reference; mismatches make the run invalid.

Stable-data clocks, disabled clocks, falling clocks, and changes that leave Q
unchanged remain covered. Simultaneous input changes, glitches, unknown values,
metastability, setup/hold boundary events and arbitrary history are unsupported.
No test result may be extended to those cases.

## 5. Readiness and experiment freeze

Before model implementation, prepare a small reviewed input manifest with:

- exact source commits, licenses and file hashes for the five cell circuits,
  device-model include closure, Liberty file and any setup adapter;
- cell pins, truth functions, units, slew thresholds, load/slew ranges and the
  source locations used to read them; record any mismatch instead of guessing;
- native ngspice executable identity, version/build and invocation;
- the event catalogue and deterministic preparation recipes;
- grounded load, ideal fixed VDD, body connections, ideal input PWL voltage
  sources, current-probe sign, ramp shapes and complete deck construction;
- explicit ngspice `.temp 25`, the selected TT model `.lib` section/include
  recipe, and the Liberty file's stated temperature, voltage and process;
- finite per-run timeout, per-run output/trace size limits, total run budget,
  and the exact scratch/output naming rules.

Use matching upstream revisions where possible. Matching names alone do not
prove matching characterization. If cell/device/Liberty revisions cannot be
reconciled, stop and request a separately reviewed input change. An unexpected
unreachable state or failed preparation blocks readiness and triggers diagnosis,
not exclusion from the 84-class catalogue. Any catalogue change requires a
new joint design review and user approval before a new freeze. No model
installation or container/image change is implied by this document.

Select a positive conservative load/slew rectangle per cell from its reviewed
library ranges and constraints. It is a library-derived test range, not a
claim about the CPU's actual loads or timing. Record exact numbers and units.
If no defensible rectangle exists, readiness fails; do not invent one.

For each axis use its minimum, arithmetic midpoint and maximum as three
calibration values. Their Cartesian product gives nine calibration conditions
per event. Final tests use the four rectangle centers between these grid
points. Thus there are 756 calibration cases and 336 held-out cases, before
reference refinements and static controls. These test interpolation only.
The full list of test inputs is fixed and public; their reference outputs are
not generated until the model and acceptance contract have been frozen.

Readiness may run declared calibration and static-control cases to establish
model compatibility, quiescent preparation, time windows and numerical noise.
It must not run the 336 held-out conditions. A useful readiness result is
READY or BLOCKED, never a current-accuracy PASS.

## 6. Reference and signal definition

Use native ngspice with the transistor circuits and device models. Probe the
ideal 1.8 V source feeding the cell's power and well connections. Define positive
current as drawn from that source. Ground the ground/body pins as specified.
The ideal input PWL voltage sources are separate and excluded from cell supply
current, including the input-pin charging energy they provide. The output
capacitor's charge comes through the cell and is not added again. Require
`.temp 25`, explicit TT corner selection, and record the effective settings
reported by ngspice; never rely on its default temperature.

Current includes internal switching, short-circuit and leakage effects. Total
supply charge does not equal output-load charge. Store absolute signed current,
initial and final quiescent currents, and output voltage. Keep reference raw
samples, not just a screenshot or a peak number.

Readiness first sets provisional numerical budgets from calibration/control
data. After model-error limits are proposed, confirm the achieved reference
and resampling errors are at most one tenth of those limits. If not, refine
and regenerate the affected calibration/control data and recheck the model
before the final freeze; never increase allowed model error merely to fit
reference noise. No held-out outputs exist during these revisions.

Before held-out generation, freeze each event's preparation/observation window,
settling checks, signature grid, ngspice method and tolerances, and three
reference resolutions with successively halved maximum timesteps and tighter
tolerances. Choose these using calibration/control data only. All final
references run the same three levels; compare both successive differences on
energy, waveform and timing metrics. The two differences must meet a numerical
budget no larger than one tenth of the corresponding allowed model error.
Failure to converge, settle, produce finite complete traces, or finish within
the limits is INVALID, not a candidate-model failure. No accepting the coarser
level, lengthening the window or loosening tolerances on an individual test.

Calibration waveform resampling to the shared signature grid is checked against
its refined raw reference using the same numerical budget. No losing narrow
spikes during resampling. Retain native reference time samples and compare
piecewise-linear traces on the union of reference/prediction breakpoints,
including zero crossings when integrating absolute differences.

## 7. Measurements and pass rules

Let I(t) be full signed cell supply current. Set t=0 at the changed input's 50%
crossing. The common window [a,b] includes pre-event and post-settling samples.
For each trace, define B(t) as its initial quiescent current before zero and its
final quiescent current from zero onward. This is a bookkeeping baseline, not
a physical instantaneous leakage transition. Use the same rule everywhere.

Record at least:

- total signed energy: E = 1.8 * integral(I(t), a, b), in joules;
- initial/final quiescent currents and their prediction errors, in amperes;
- signed excess energy: 1.8 * integral(I(t)-B(t), a, b);
- integrated absolute full-waveform error: integral(abs(I_pred-I_ref)), in
  coulombs, and maximum absolute current error, in amperes;
- activity times t10, t50 and t90: where accumulated abs(I-B) reaches 10%, 50%
  and 90% of its window total, with absolute prediction errors in seconds;
- peak current and time as diagnostic values, not the old gate's peak rule.

Report absolute errors as well as normalized ones. Normalize energy and
integrated-current errors using the reference integral(abs(I-B)) and a frozen
charge floor (multiply by 1.8 for energy). Normalize maximum current error using
max(abs(I_ref-B_ref)) and a frozen current floor. Do not normalize by supply
voltage or a long window's leakage energy. The contract fixes formulas, all
floors and every inclusive comparison before test references are generated.

For timing eligibility also account for the bookkeeping baseline. Define
R_base = abs(Iq_final-Iq_initial)*(b-a), in coulombs. Timing is eligible only
if A = integral(abs(I_ref-B_ref)) exceeds both the frozen noise floor and
k_base*R_base. The contract fixes and justifies k_base, at least 10, so a
possible baseline-shift contribution is at most one tenth of the activity
normalizer. An active reference that fails this timing condition has
unresolved timing and makes the overall acceptance INVALID; it cannot earn
a timing-valid PASS from energy agreement alone.

Reference cases below a frozen activity/noise floor do not have meaningful
activity timing. Classify them as quiescent, state that timing is unavailable,
and require absolute current/energy and endpoint limits; never skip their rows
or treat missing timing as a pass. If the reference is active but the model is
quiescent, the timing comparison fails. Classify using the frozen reference
rule, not candidate quality. A quiescent reference with an over-active
prediction is still subject to the absolute energy/current bounds and fails
if those are exceeded. All 84 event classes remain mandatory. Group diagnostic
errors by cell, event, slew and load; do not assume any axis is worst in advance.

The numerical acceptance contract is a separate dated, hashed artifact.
Calibrations inform numerical resolution and useful bounds, but no test error
may inform them. Give a reason for each allowed model error in terms of the
limited intended use; do not choose it merely to pass calibration. Require
Claude/Codex agreement, independent review and user approval of that contract
before opening test outputs. This design deliberately authorizes no numerical
accuracy claim before that checkpoint; it is not a blank tolerance waiver.

Final outcome is PASS only if every required case has valid reference evidence
and passes every applicable bound. Any valid mismatch gives FAIL. Any missing
or invalid prerequisite/reference makes the overall outcome INVALID, with all
completed cases still reported. Do not average away bad cases, change the cell
list, retune on test data, or quietly rerun a failed acceptance attempt. A later
model revision needs separate approval, preserves all earlier evidence, and
needs genuinely new test conditions. No outcome changes the historical GO or
creates a new whole-project kill deadline.

## 8. Small software boundaries and outputs

Keep the new work separate from `Pulse`, `TransientSolver`, `StaticPdn` and the
week-one runner. Suggested new Rust boundaries under `src/cell_current/` are
input/case validation, waveform-library interpolation, trace/metric comparison,
and report/outcome construction. A thin dedicated command runs fixed ngspice
arguments through a bounded isolated child runner. It never calls the day-five
binary, Docker or the CPU fixture. The implementation plan must resolve its
specific file/API choices without changing these boundaries.

Use a small reviewed metadata manifest for five cells instead of building a
general Liberty parser. Every transcribed value has source coordinates and a
source-file hash and receives independent checking. Verify hashes before use.
Any schema or model-library format is versioned, strict about unknown fields,
units and dimensions, and rejects duplicate/missing cases and nonfinite data.

Raw references and local model paths stay below `scratch/cell-current/` in
unique attempt directories. Compact reports and approved manifests belong in
`docs/benchmarks/results/` and a new cell-current fixture directory, with
portable relative locators/hashes and no credentials, absolute machine paths
or session IDs. Frozen fixture files stay untouched. Use create-new output
files and publish the summary last so partial work is not a completed result.
Reports include all cases, input/model/contract/tool hashes, measured source
commit, supported scope, failures and explicit limits. Readiness, calibration
and final test outputs are clearly distinct.

A test run consumes an immutable copy of the model and contract from a clean
reviewed tree. Its only test-data operation is prediction/comparison; there
is no fitting interface. Generate predictions before launching held-out
references and retain their hashes. Recheck source/model/contract identities
before publishing. Operational failures keep available diagnostics and never
overwrite an earlier attempt.

## 9. Work order and completion

After user approval of this design, write and jointly review the implementation
plan. Implement readiness and reference handling first, then the model and
metrics using test-first development. Work inverter, NAND, selector, clock
buffer, storage in that order, without dropping later cells from completion.
Freeze and approve the numerical acceptance contract after calibration. Only
then run the held-out suite once from the reviewed tree. Have a separate
reviewer inspect the complete evidence and classifications.

Design publication is complete when Claude and Codex approve the exact text,
an independent review has no unresolved findings, the project guide records
planning status, and Graphify has no pending semantic refresh. That is not
implementation completion. The phase is complete only when the implementation
and evidence have separate approval, all five cells/all cases are accounted
for, status and graph are current, and every accuracy claim matches the report.
A FAIL is a useful negative result and does not authorize CPU integration.

## Sources

- Existing project scope: `AGENTS.md`, sections Current stimulus and Scope.
- Frozen authority: `docs/superpowers/specs/2026-08-20-gate-contract.md`.
- [SKY130 cell definitions](https://skywater-pdk.readthedocs.io/en/main/contents/libraries/sky130_fd_sc_hd/README.html).
- [SKY130 simulation models](https://skywater-pdk.readthedocs.io/en/main/sim.html).
- [OpenSTA energy accounting](https://github.com/The-OpenROAD-Project/OpenSTA/blob/master/power/Power.cc).
- [Enabled storage-cell function](https://github.com/google/skywater-pdk-libs-sky130_fd_sc_hd/blob/main/cells/edfxtp/sky130_fd_sc_hd__edfxtp.functional.v).

These web references explain the approach; execution must use the exact
hashed local inputs in the readiness manifest, not a moving web branch.
