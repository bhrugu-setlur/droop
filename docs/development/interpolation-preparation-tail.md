# Preparation tail in calibration interpolation

The October 7 calibration-only diagnosis identifies preparation current inside
the attempt-48 measurement window as the main source of energy interpolation
errors. It does not change the current CANDIDATE, numerical limits, model,
profiles, predictions or earlier evidence. No native invocation or held-out
reference was generated. See the [held-out preparation assessment](acceptance-preparation.md)
for the remaining final acceptance boundary.

Analysis begins at native 2 ns, one nanosecond after the last preparation move.
The cell is only checked for settling later, at 7–8 ns, before the measured
input transition at 10 ns. All 111 closer-point energy failures have a post-ramp
error no larger than one tenth of the full-window error. Thus the pre-ramp
component explains at least 90% of each of those energy errors. This also holds
for 504 of 525 subgrid energy failures. These are explanatory components of the
unchanged full-window metrics, not cropped replacement pass gates.

Selected native event/control traces confirm the same early current without a
measured event. At clock-buffer event 35, minimum slew/load index 4, preparation
accounts for approximately 80% of activity. The output is still at 1.60775 V
when analysis begins and settles to approximately 1.8 V by 7 ns. The original
[guard amendment](calibration-preparation-guard.md) explicitly says its 1 ns
margin is provisional, not a demonstrated guarantee.

A private scalar cubic interpolation prototype improves energy checks from
309 to 411 passes out of 420, and 2,247 to 2,520 out of 2,772, with no energy
regressions. It uses more calibration anchors and tests no waveform shape,
peak or timing. It is not a production-model change or an overall PASS. The
preparation finding should be addressed before deciding whether a more complex
interpolator is needed. Shape and timing still require separate verification.

## Proposed bounded diagnostic

The retained exact proposal tests a 10 ns preparation guard and 19 ns event
origin, while retaining relative [-8,+8] ns analysis and all numerical limits.
Together these retain the preparation sequence's native completion at 1 ns,
start analysis at 11 ns and delay the measured input transition 9 ns. Changing
origin alone would preserve the inadequate preparation gap.

The proposed inventory is 24 calibration cases: events 17, 25, 33, 35, 45, 57;
minimum slew; load indices 2, 3, 4, 6; three roles at three levels. Its upper
bound is 216 native calls. Proposed separate resources are 32 MiB per raw
trace, one million samples, 120 s per child, four workers, 2 h total wall,
16 GiB total storage, and at least 24 GiB free at launch. Native duration rises
from 18 to 27 ns. A linear planning estimate for the current largest raw trace
is about 22 MB, above 16 MiB, so the proposal allows headroom. Adaptive point
counts can change; the actual new size is not measured.
Ten nanoseconds remains a candidate margin that must be tested.

This proposal is not admitted or launched. An explicit timing/resource
amendment, guarded implementation and software/deck checks, clean build,
independent exact-contract review, actual version-2 binding, fresh label and
resource preflight must precede measurement. No approval bytes were written.
A focused success would not replace a full new calibration or establish
held-out accuracy. A full rerun also needs storage planning; the approximately
97 GiB free at diagnosis is below the current full-run estimate of 180 GB.

The supervisor retains the complete portable diagnosis at
`docs/benchmarks/results/2026-10-07-cell-current-interpolation-diagnosis/`:
all 4,116 model components, 3,192 target checks, 18 selected native cases,
27 distinct verified raw/deck pairs, scripts, exact proposal and results.
Twelve analytic checks pass; component/raw replay is byte-identical.
Production source remains `17f295c5d`; previous full software checks apply.

## Simple Explanation

Some current from setting up the cell was included in the event measurement.
That setup current changes sharply with load, explaining the large energy
errors. Letting the cell settle longer is the next experiment, while preserving
the measurement window and accuracy limits. The final test data remains unopened.
