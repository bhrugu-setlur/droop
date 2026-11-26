# Fine-grid calibration amendment, version 1

Status: **implemented for software verification** at the user's direction to
implement option 3 of the [finer-grid proposal](acceptance-contract/finer-grid-proposal.md):
a uniform 7 × 7 slew/load grid combined with activity-quantile interpolation.
This amendment does not authorize the official calibration run and does not
freeze an acceptance contract. No held-out reference has been generated.

Every earlier specification, manifest, profile, approval record and evidence
file keeps its bytes. The attempt-37 pair keeps its 3 × 3 grid and pointwise
bilinear model; everything below applies only to the new exact pair.

## Exact inputs

| File | SHA-256 | Derived from | Only differences |
| --- | --- | --- | --- |
| [input-manifest-r2-calibration-fine-grid.json](../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json) | `f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd` | `079305df…` (attempt 37) | `"calibration_grid": "uniform_sixths_7x7"`; calibration calls 6,804 → 37,044; wall ceiling 204,120 → 1,111,320 s; attempt storage 144 → 768 GiB |
| [reference-profile-r2-calibration-fine-grid-provisional.json](../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-provisional.json) | `9c029cf799ce753926bc3103c93decf19264163a607203e021fdf9b86d987c58` | `bf58a418…` (attempt 37) | `input_manifest_sha256` only |

The runtime accepts `calibration_grid` only in the exact manifest bytes above;
any other manifest containing it, or these bytes without it, is refused. The
profile embeds the manifest hash, so neither file pairs with the attempt-37
file. All simulator settings are inherited unchanged: CHGTOL 5e-22 C at every
level, ITL4 100, Gear integration, timesteps and voltage tolerances, 120 s per
child, two workers, every per-invocation byte/sample/stream cap and every
numerical pass limit. Sources, cells, events, readiness and acceptance limits
are unchanged. Calibration still requires the retained sixth READY summary and
a version-2 review record bound to this pair and the reviewed executable.

## Grid and inventory

For each existing cell range [a, b] the axis is

    a, a + (b-a)/6, a + 2(b-a)/6, (a+b)/2, a + 4(b-a)/6, a + 5(b-a)/6, b

with the endpoints and midpoint reused bit-for-bit from the 3 × 3 grid (fine
indices 0, 3 and 6). The 84 events, cell ranges and controls are unchanged.

- 4,116 calibration conditions (49 per event), of which 3,360 are new.
- Each condition has one event and two separate controls at three refinement
  levels: **37,044 invocations**. A complete fresh run is required; attempt-37
  rows are not imported and controls are not shared.
- Held-out coordinates remain the legacy quarter points, computed by the
  existing midpoint arithmetic: 336 conditions. On every axis of all five
  cells they lie strictly between 1/6 and 1/3 and between 2/3 and 5/6; no
  calibration or control coordinate equals any held-out coordinate.
- Frozen coordinates: SHA-256 `9a2b5b34320df1ff85dfadf1a9584956adc1ecc7395146fd723f9166612fbe84`
  of one line per calibration case, `event,slew_index,load_index,slew_bits,load_bits`
  (hexadecimal IEEE-754 bits), in canonical order. It was recomputed
  independently from the manifest ranges.

Case indices are grid-relative (legacy index 1 and fine index 3 are the same
midpoint). Every consumer resolves them through the manifest's canonical
cases; a calibration report binding the 7 × 7 inventory must also bind this
manifest.

| Cell | Slew axis (s) | Load axis (F) |
| --- | --- | --- |
| inv_1 | 1e-11 … 1.5e-9, step 2.48333e-10 | 5e-16 … 1.81284e-13 |
| nand2_1 | same | 5e-16 … 1.66636e-13 |
| mux2_2 | same | 5e-16 … 2.97556e-13 |
| clkbuf_16 | same | 5e-16 … 1.53169e-12 |
| edfxtp_1 | same | 5e-16 … 1.71214e-13 |

At the 756 shared coordinates all 6,804 rendered decks are byte-identical to
the attempt-37 decks. Every new-coordinate deck differs from the same-slew
deck at the lowest load only in its `C_LOAD` line, and from the same-load deck
at the fastest slew only in its `V_IN_*` source lines.

## Model

The user-approved [inverter phase amendment](inverter-phase-interpolation-proposal.md)
adds format4 only for fresh calibrations of the exact NAND-baseline pair.
The format3 rule below remains the interpretation of all existing format3 libraries.

Model format 3 stores the 7 × 7 table (49 rows per event) in the profile's
current representation. A calibration query returns its stored row exactly.
A query between rows uses **activity-quantile blending** of the four
surrounding rows with bilinear weights; formats 1 and 2 keep pointwise
bilinear blending. Coordinates outside the grid, controls, and non-canonical
coordinates are refused as before.

For each row, excess current is measured from its step baseline (initial
endpoint before t = 0, final from t = 0). At each activity fraction the blend
averages the time at which each row reaches that fraction and the signed
excess charge delivered by then; the result is differentiated into
piecewise-constant excess current on 4,096 uniform fraction steps plus exact
knots at each row's interior idle intervals, then added to the linearly
blended baseline. Consequences:

- Signed charge, and so total and excess energy, equals the pointwise blend.
- A pulse that only shifts in time and scales in amplitude is reproduced at
  the interpolated time, including sharp edges.
- Interior idle intervals stay idle at the interpolated gap. Activity levels
  within four rounding steps of an idle interval's level resolve to that
  interval's boundaries, whether the fraction round trip rounds up or down.
- A row with no activity contributes no timing; a row below 1% of the largest
  surrounding activity has its timing influence reduced in proportion. Its
  signed charge is always kept. Opposite-sign rows can cancel.

The Rust implementation reproduces the calibration-only prototype on the
attempt-37 library exactly: all checks 73/420 pointwise and 114/420 quantile,
with identical per-check and per-cell counts.

## Aggregate budgets

Per-invocation limits are unchanged; only aggregates scale with the inventory.

- Calls: 37,044 (= 84 × 49 × 9), enforced exactly by the manifest.
- Wall ceiling: 1,111,320 s (the unchanged 30 s per call). This is a ceiling,
  not an estimate. Planning estimate: about 82 awake hours with two workers
  (15 hours per 756 conditions in attempt 37); new coordinates may differ.
- Model: 704 MiB serialized cap (5.5 × the 3 × 3 cap, so at least the same
  bytes per row); the per-row point cap is unchanged.
- Summary: 48 MiB for the 7 × 7 calibration summary only. Attempt 37's summary
  was 5.4 MB (about 790 bytes per call), so 37,044 calls need about 29 MB,
  above the unchanged 8 MiB cap of every other summary. A synthetic run with
  every call failing and three retained native artifacts per call also stays
  below 48 MiB.
- Reserved storage upper bound:
  `37,044 × 21 MiB + 64 MiB + 4,116 MiB + 704 MiB + 48 MiB + 256 bytes`
  = **820,884,013,312 bytes (764.51 GiB)**, within the 768 GiB cap with
  3,749,707,520 bytes of headroom. These are logical reservations.
- Expected disk use: 37,044 × 7,646,083 bytes ≈ 283 GB. The unchanged launch
  rule (1.5 × estimate + 8 GiB) needs about **433 GB free** after build
  preparation. Recheck before launch.

## Verification

Default tests never launch ngspice, Docker or acceptance runs. They cover the
exact inventory and counts, retained legacy coordinates, held-out
disjointness for all five cells including controls, the frozen coordinate
hash, manifest/profile hash binding and cross-pair refusal, admission with
the correct review record only, the 37,044-call storage reservation, deck
identity at shared coordinates and stimulus-/load-only changes elsewhere, a
complete synthetic 37,044-call calibration with a format-3 candidate model and
publication, the fine summary cap, and quantile behaviour (shifted and scaled
sharp pulses, charge preservation, opposite-sign rows, idle rows, idle gaps,
baseline steps and zero crossings).

Offline checks against attempt 37 (no simulation) are retained in
[2026-09-25-cell-current-fine-grid-offline-checks](../benchmarks/results/2026-09-25-cell-current-fine-grid-offline-checks/result.md):
the interpolation diagnostics above, and a saved-trace replay of the 756
shared conditions through this pair (756/756 validated, convergence records
bit-identical to attempt 37). Existing traces cannot show that the 3,360 new
conditions converge or settle; only the official run can.

## After calibration (calibration data only)

Run the opt-in `calibration_interpolation_diagnostics` test with
`POWERSCOPE_DIAGNOSTIC_INPUTS` set to the fine-grid manifest. It grades, with
both methods, under the limits approved in principle:

- `closer_420`: the original five points per event from anchors one sixth away,
  never using the target row;
- `subgrid_2772`: the 33 points per event off the even-indexed 4 × 4 subgrid,
  from that subgrid (twice the held-out span).

Report failures as measured. Observation windows, settling rules and limits
must not change to make these checks pass; they do not predict an acceptance
PASS. The nine-fold error reduction for smooth quantities at a three-times
shorter span is a scaling estimate only.

## Later acceptance work (outside this amendment)

The synthetic acceptance prototype stores each prediction in 64 KiB, which
already cannot hold a discontinuous prediction from either grid. The frozen
acceptance contract must set prediction storage, comparison of discontinuous
predictions and the model identity before any held-out reference is generated.
