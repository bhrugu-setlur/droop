# Inverter phase interpolation amendment

Status: **approved by the user, October18,2026**, through the explicit selection
"Approve inverter-only change and full calibration (Recommended)" after the
checked proposal and its tradeoffs were presented. The approved proposal bytes
(`6df5ffb4`) remain in the sealed calibration-only research archive
`2026-10-18-cell-current-inverter-phase-research` (seal `aba94e45`).
This narrowly amends the [fine-grid model contract](fine-grid-calibration.md#model).
Formats1/2/3, candidate53, its saved predictions and all numerical limits retain
their meaning. Actual clean-build admission remains required before a fresh full
calibration. Held-out reference generation and acceptance remain separate.

## Purpose and evidence

The previous inverter/NAND phase trial improved calibration checks but introduced
six new NAND failures. This narrower rule changes only the inverter. That cell
selection is post-hoc, after examining calibration results, and is not independent
validation. Every other cell keeps the existing whole-window quantile rule.

Selecting the inverter's previously evaluated normalized-phase results gives:

| Calibration diagnostic | Original | Inverter phase trial | Previously passing checks lost |
| --- | ---: | ---: | ---: |
| Nearby | 402/420 | 403/420 | 0 |
| Wider, including nearby | 2,105/2,772 | 2,116/2,772 | 0 |
| Additional, excluding nearby | 1,703/2,352 | 1,713/2,352 | 0 |

These initial counts select cached predictions; they do not claim a new predictor
execution. The independent Rust prototype subsequently reproduced every gate
classification for all76 inverter query entries (10 nearby plus66 wider, with
the10 nearby conditions repeated in the wider set:66 unique conditions),
with both original and trial methods. No native simulator or held-out reference
was used. The diagnostic gaps exceed the planned held-out gaps, so remaining
diagnostic misses do not establish held-out failures.

Zero regressions here means no previously passing overall condition becomes a
failure. Among wider conditions that already failed overall, the trial introduces
three new individual gate failures:one peak and two timing failures. These remain
overall failures; the improvement does not make every individual gate better.

The first Rust trial used4,096 uniform fractions in each phase. Its point array
alone reached1,562,543 bytes, exceeding the unchanged1,048,576-byte artifact cap.
It is unsuitable for adoption. Its results and exact source are retained.
A separate fixed1,024-fractions-per-phase Rust trial retains4,096 uniform
fractions in total. It reproduced every per-gate classification above:76 original
and76 trial query entries, with zero invalid inverter predictions. Its maximum was
8,202 points/390,871 point-array bytes; adding a conservative4,096-byte metadata
allowance remains below the existing1MiB limit. This is not an exact future
acceptance-artifact or held-out size measurement; those must still pass their
actual codecs and bounds before any reference generation. No storage or accuracy
limit is increased.

On this host/build, median interpolation was0.816ms and maximum1.096ms for the
fixed-budget trial, versus0.653ms/0.946ms for the original method in the same
76 queries. These are observations for these calibration queries, not a speed
claim or full-run estimate. Other cells' aggregate classifications are cached
unchanged originals, not newly executed predictions.

## Exact approved rule

Apply the rule only to the two canonical `Inv1` events. There is no event-direction,
load, slew, diagnostic-outcome or coordinate-specific selection. For every anchor
with canonical20%-to-80% slew `s`, split its signed current at:

    window start, -s/0.6/2, 0, +s/0.6/2, window end

For each of the four phases:

1. Subtract that row's initial baseline before zero or final baseline after zero.
   Use the right limit at the phase start and the left limit at its end.
2. Map time to0..1 and multiply excess current by the original phase duration,
   so the normalized curve carries the original signed charge.
3. Apply the existing unsigned-activity/signed-charge quantile transport with
   the original bilinear weights, fixed1,024 uniform fractions, exact idle knots
   and the unchanged1% quiet-timing rule. Positive and negative current are not
   transported separately.
4. Map to the phase boundaries averaged with the original bilinear weights.
   Keep the shared event-window start/end bit-for-bit rather than averaging
   copies of the same endpoint, which could drift with floating-point weights.
   Divide by the mapped interval width and restore the blended endpoint baseline.
   Carry charge through intervals collapsed by floating-point rounding into the
   next positive-width interval, or the final positive-width interval at the end.

Keep exact stored-row returns at calibration nodes. Preserve signed charge,
endpoint baselines and one-sided jumps; refuse nonfinite values, invalid weights,
invalid phase windows or unrepresentable curves. No clipping, smoothing, fallback
to another rule, cropped samples or relaxed numerical limits are proposed.

## Versioning and run boundary

Use a new model format4 for fresh full calibrations of the exact
current NAND-baseline profile `e85edc86` and fine-grid input manifest `f318ee26`.
Formats1/2/3 keep their original interpretation and bytes; format4 must not be
accepted for a different pair. The model identity changes explicitly with the
format tag. Earlier profiles and candidate53 remain on their original formats.
Existing native references, physical inputs, decks, solver settings, comparison
limits, grid, controls, resource caps and held-out inventory do not change.

The full run still requires4,116 conditions,37,044 requests,13,020 fresh calls
and24,024 same-attempt aliases, with no subset, retry, resume, override or reuse
of old raw as fresh references. Its actual clean-build admission must bind the
new reviewed code/model protocol and genuine unchanged native prerequisites.
The current qualification cannot be relabeled or falsely claimed to come from
new code. Verify its eligibility at that boundary; if another qualification is
required, use a fresh label and its complete admitted protocol.

The free-space floor remains at least289,529,917,718 bytes, with the current
paired estimate and all existing margins checked after build preparation.
Long native work uses the reviewed one-shot launchd route and process-bound
sleep assertions. Keep accepted48, candidate53 and all protected evidence.

Before measurement, finish unchanged-format equivalence, software checks and
independent review of the production implementation. The fixed-budget results and source snapshots are retained
in the dated inverter-phase research records. The explicit model
amendment approval remains separate from any final held-out acceptance approval.

## Simple Explanation

The approved method aligns the inverter's current curves around the known input
ramp. It preserves the other cells' existing predictions and keeps the current
limits. The fixed-budget results improve11 broader conditions without losing an
overall passing calibration condition. Three individual gates become failures in
conditions that already failed. The fresh full run still needs checked software
and its actual launch admission.
