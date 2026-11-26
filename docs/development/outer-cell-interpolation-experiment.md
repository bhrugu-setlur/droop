# Outer-cell interpolation experiment (October 23, 2026)

Calibration-only. It uses the candidate54 calibration library (`38737f18`),
reads no held-out data and changes no model, recipe or limit. Each check hides
one stored calibration row and predicts it from rows on either side with the
production blend, then grades it with the acceptance comparison
(`compare_curves`). Run with the opt-in test
`workflow::saved_replay::calibration_weighting_experiment`, configured like
`calibration_interpolation_diagnostics`.

Motivation: the stopped outer-twelfths recovery run completed 33 conditions
(16 pass, 17 fail). Those results are not used to choose or tune anything
below; they only prompted the calibration-only questions.

## Log-coordinate weights do not help

| Check set, region | Index weights (production) | Log weights |
| --- | ---: | ---: |
| closer_420, inner | 403/420 | 405/420 |
| subgrid_2772, inner | 729/756 | 733/756 |
| subgrid_2772, outer cell spanned | 1,387/2,016 | 1,255/2,016 |

Log weights turn 149 passing checks into failures and 23 failures into passes,
mostly through timing. Timing appears closer to linear in slew and load, so
index weights remain the better rule.

## Where the outer misses are (index weights, subgrid_2772)

- Low slew is the main weakness. Predicting the 258 ps row from 10 ps and
  507 ps passes 74/336 even with load exact (shape and averaged current).
  The high-slew end passes 335/336.
- Low load is a smaller weakness: 274/336 with slew exact.
- Heavy load has final-current misses (40/336 with slew exact, 74 in all),
  concentrated in one transition direction per cell. The final current is flat
  at leakage for light loads and grows about 10 to 20 times per load step over
  the last two steps (inverter event 1, fastest slew: 2.4 pA, 134 pA, 3.8 nA,
  36 nA). The output has not settled by the end of the window at heavy loads,
  so the "final" current is not a steady value.

## Implications

Better blending weights alone will not fix the held-out misses. Two recipe
changes are indicated, both needing a new calibration and a design decision:

1. More grid points at low slew (and some at low load), for example
   geometric spacing between 10 ps and 258 ps.
2. Time windows long enough for heavy loads to settle, so the final current is
   a steady value.

A small calibration-only pilot at a few extra low-slew points and longer
windows would show the benefit before a full run. Any new model must then be
frozen and tested on a new, unseen held-out set.
