# Uneven-grid pilot results (October 24, 2026)

Status: calibration-only design evidence for the [uneven-grid design](uneven-grid-design.md).
It sets no limit, builds no model and says nothing about held-out accuracy.

## What ran

`uneven-grid-pilot-20261023-r2-3` (commit `728173d28`, contract `bc2c8111`)
ran 01:29-07:21 UTC October 24 and ended `PILOT_FINISHED_WITH_FAILURES`:
145 conditions on events 1 (inverter), 3 and 5 (NAND2), 12 (MUX2) and
42 (flip-flop); 795 distinct simulations launched once, 1,304 of 1,305
requests returned, 510 reused, no retry. 142 conditions validated. Not
validated:

- event 1 at 56.6 ps / 0.5 fF: the coarsest level's switching simulation ended
  with ngspice "Timestep too small" (recorded `solver_aborted`; the same point
  stopped r2-1 and r2-2);
- event 3 at 10 ps with loads 0.71 and 1.0 fF: all simulations returned, but
  adjacent precision levels differed by more than the refinement budget.

The two earlier labels stopped early (r2-1 on a 120 s limit, r2-2 on the same
solver abort) and are kept as evidence.

## Method

Read-only replay at commit `cf50498df` (`uneven_grid_pilot_analysis` in
`workflow/saved_replay.rs`; diagnostics in `model/diagnostics.rs`). For every
complete condition it checks deck and raw hashes, parses the nine traces with
the pilot profile and repeats the control and refinement checks; all 145
recorded validity verdicts reproduce. The solver-aborted condition is
excluded before any reference is built. Each validated reference is resampled
exactly like a calibration model row. Outputs:
`target/uneven-grid-pilot-analysis-20261024-cf50498d` (`hide-one.jsonl`
`e999bc6b`, `settling.jsonl` `8dc07790`, `conditions.jsonl` `a0ab19c3`,
`summary.json` `b5012a4e`). Earlier output folders from October 24
(`-97ddd715`, `-af8d178e`, `-16fb5756`, `-a8f55da0`) are superseded attempts;
the last one used a settling baseline that hid continuing decay.

- Hide-one: along each ladder (slew 10-320 ps at 0.5 fF; load 0.5-32 fF at
  10 ps; steps of 2^(1/2)), each interior point is predicted from the points
  one step either side (anchors a factor 2 apart) or two steps (a factor 4)
  with the production blend under linear physical weights (upper weight
  sqrt(2)-1 and 1/3), and graded by the acceptance comparison over -8 to
  +16 ns. Checks touching an unvalidated condition are skipped.
- Settling: each switching current is compared with its matched finest
  final-control current at the same time. The settling time is when that
  residual last enters and then stays within 0.1 nA; a residual still outside
  at +16 ns is unresolved. Absolute currents and their drift over the last
  nanosecond are reported separately. Nothing is fitted or extrapolated.

## Interpolation

| Ladder | Anchors 2x apart (100 checks) | Anchors 4x apart (80 checks) |
| --- | --- | --- |
| Load | 52 pass, 3 skipped | 39 pass, 3 fail, 3 skipped |
| Slew | 38 pass, 4 blend errors, 3 skipped | 18 pass, 10 fail, 4 blend errors, 3 skipped |

- Anchors 2x apart: all 90 completed comparisons pass, on both ladders and
  all five events. Four inverter slew checks could not be graded (production
  blend errors) and six were skipped, so complete coverage is not shown.
- Anchors 4x apart: insufficient at some measured coordinates. NAND2 slews
  20-160 ps fail (event 3: 6 of 7, event 5: 3 of 7; averaged current, shape
  or t90 timing up to about 1.8 times the allowance), as do the flip-flop at
  8-16 fF (3 of 9; averaged current 1.03-1.34 times) and one MUX2 slew point.
- The inverter's production blend (the phase blend of format 4) fails with
  "invalid one-sided current knot ordering" for 8 of the 10 graded slew pairs:
  10-20, 14-28, 20-40 and 80-160 ps (2x) and 10-40, 20-80, 40-160 and
  80-320 ps (4x), also when the zero weights are avoided. It works on the
  load ladder and for 113-226 and 160-320 ps. The model's own edge path
  builds exactly these four-row, zero-weight queries, so this is a failure of
  the production path on these curves, not an artifact of the analysis. The
  cause is not known, and earlier 7 x 7 calibration checks (+8 ns curves,
  wider slew pairs) did not report it. As a separate diagnostic only, the
  plain activity-quantile blend used for the other cells passes those inverter
  checks (4 of 4 at 2x, 3 of 4 at 4x).

## Settling

| Event | Cell | Against the matched final control |
| --- | --- | --- |
| 1 | inverter | settled at every condition; heaviest load by 12.0 ns |
| 3 | NAND2 | settled by 4.6 ns |
| 5 | NAND2 | settled; heaviest load by 11.1 ns |
| 12 | MUX2 | unresolved at all 29 conditions: residual 0.397-0.398 nA at +16 ns |
| 42 | flip-flop | unresolved at all 29 conditions: residual 0.914-0.930 nA at +16 ns |

At the lightest condition the MUX2 switching current falls from 0.620 nA
(+8 ns) to 0.408 nA (+16 ns), still dropping about 0.019 nA per nanosecond,
while its control stays at 0.011 nA. The flip-flop falls from 3.56 to
1.60 nA, still dropping about 0.12 nA per nanosecond, and its control also
drifts, from 0.922 to 0.685 nA. The heavy-load tails of the inverter and
NAND2 events end within +16 ns; the MUX2 and flip-flop residuals are similar
at every sampled load. The window those two cells need is not established by
this data.

## What this supports

- On these sampled lines, anchors 2x apart in slew or load interpolated within
  the acceptance allowances wherever the production blend could be graded;
  anchors 4x apart did not at several fast-slew and heavy-load points.
- A window of +16 ns covers settling for the inverter and NAND2 events here.
- MUX2 and flip-flop switching currents remain well above their matched
  controls at +16 ns, and the flip-flop control itself is still drifting. A
  longer window, or a different final-current definition for these cells,
  would be a separate design proposal; this pilot does not size it.
- The inverter production blend fails on closely spaced fast slews and needs a
  fix, or a reviewed replacement, before any grid that asks for them.

Not supported: complete factor-2 coverage, two-dimensional interior checks,
events outside these five, slews above 320 ps or loads above 32 fF (only six
heavy points per event), held-out accuracy, or any limit change. Fast, light
corners can fail reference precision (event 3) or solver convergence (event 1)
at the coarsest level; a full calibration on a finer grid carries a risk of
more such points.
