# Fresh held-out set and corrected control limit (October 30, 2026)

Status: user chose the fresh held-out set on October 30 (option 2 of
[uneven-grid-held-out-results.md](uneven-grid-held-out-results.md)). This
authorizes no held-out run; that run needs its own frozen contract, an
independent contract check and the user's approval of the exact run.
`acceptance-20261028-r2-uneven-1` stays INVALID and its set stays consumed.

## The control limit

The October 28 policy reused the 7 x 7 charge floor, 2e-17 C, as the quiescence
limit for static controls. That limit is a charge, so it depends on the window
it is integrated over. The 7 x 7 window is 16 ns (-8 to +8 ns); the uneven
grid's is 24 ns (-8 to +16 ns). The window was extended for the calibration
and the limit was not revisited.

Amended rule: **a static control is quiescent when its mean absolute excess
current over the window is strictly below 1.25 nA**, the same mean current as
2e-17 C over 16 ns. Over 24 ns this is 3e-17 C. It applies to held-out static
controls of the new set only.

Evidence, calibration only (`uneven-calibration-20261025-r2-2`, every control:
68,508 rows, 1,194 distinct decks, scored by a Python replay of the retained
raws; private outputs in `target/uneven-rule-analysis-20261030`):

| Window | Limit | Rows at or above | Largest |
| --- | --- | --- | --- |
| Same traces on the older 16 ns window | 2e-17 C | 0 | 0.73 x limit |
| 24 ns, limit as frozen October 28 | 2e-17 C | 4,752 | 1.10 x limit |
| 24 ns, amended | 3e-17 C | 0 | 0.73 x limit |

The largest control has the same mean excess current on both windows, about
0.92 nA, so the rule keeps the standard the October 21 approval relied on when
it recorded that every control passed the quiescence check. The cutoff comes
from the window ratio, not from these 4,752 rows.

This is an explicit change of convention. 2e-17 C was a valid limit as written;
the amendment chooses to hold the mean current, not the charge, constant when
the window changes. It is not a finding that the old limit was wrong.

What the raws show: in two held flip-flop states (clock high, enable low, output
high) the supply current decays slowly through the whole window, from about
4.2 nA to 1.0 nA, and 1/|I| is close to a straight line in time. That fits a
small internal node leaking down through a transistor that is nearly off, but
this is a hypothesis: the raws do not record internal nodes. Agreement across the
three levels does not exclude a shared numerical bias, as the October 21 plan
also said.

Scale, not a bound: on the 84 pre-check nodes, the largest control is 2-3% of the
integrated-current allowance on eight of the ten events that showed the failure,
12% on event 65 and 19% on event 57. Those two have the smallest activity. The
drift is present in the calibration traces and the references alike, but that
does not bound what is left after interpolation, and these shares are not a
ten-times margin. Static-control activity remains reported, not gated, as
approved October 21.

## Not changed

The model `3cc94429`, its inputs, recipes and window; the comparison allowances;
the event activity floor (still 2e-17 C, which still sets timing eligibility);
the October 21 precision rule; control and event numerical budgets; the 2 ps
gate; the retry ladder and its 16-condition cap.

The October 28 policy, set, contract kind and markers stay as they are. Its
replay still gives the same result.

## New coordinates

Two slews by two loads per event, 336 conditions, each at the centre of one grid
cell, exactly as the October 28 design. Each axis moves one cell down:

- Slew: 30 ps (centre of 20-40 ps) and 630.83 ps (centre of 506.67-755 ps, 5/12
  of the 10 ps to 1.5 ns range).
- Load: 3 fF (centre of 2-4 fF) and 5/12 of each cell's legal load range, the
  centre between its 2/6 and 3/6 nodes.

No consumed set used these coordinates. The consumed sets sit at 1/4 and 3/4,
1/12 and 11/12, and 60 ps, 6 fF and 7/12. 5/12 was the last unused cell centre
of the uniform part. Moving down the ladder adds evidence at faster slews and
lighter loads than the October 28 cell, where the event current is sharpest.

No corner of these cells is one of the three filled model nodes, so no condition
is fill-adjacent and the main result covers all 336.

## Pre-check

October 28's pre-check graded the precision rule only. This one runs every
reference check the held-out run will apply, on calibration points:

1. Replay `uneven-precision-check-20261028-r2-1` (saved raws, no simulator)
   through the full held-out reference path under the new policy.
2. Simulate one calibration node per event at a corner of the new cells, keep
   every raw, and replay it the same way. Even events use 40 ps and 4 fF (slew
   index 2, load index 3). Odd events use 506.67 ps and the lower load node of
   the 5/12 cell (slew index 6; load index 7 for the inverter, NAND2 and
   flip-flop, 8 for the MUX2, 10 for the clock buffer). Each must have validated
   in the calibration.

If all pass, the rule is frozen unchanged. If any fails, the failures go to the
user before any held-out point is used. Neither step reads a held-out reference.

Step 1 result (October 30): all 84 nodes passed every required reference check,
including the 10 with a control above the old limit. The largest share of a gated
event-pair precision ceiling was 0.91% (averaged current, event 28), and the
largest control was 0.73 x the new limit. Fifteen reported static-control
magnitude checks, on events 53, 57 and 65, exceed their ceilings, at most 1.87 x
(event 57). They are reported, not gated, by the October 21 decision. Negative control: under the October 28 policy the same replay refuses event 37
with that run's exact quiescence error and still passes event 0. Private
outputs: `target/uneven-rule-analysis-20261030` (`full-check-saved-84.jsonl`,
`full-check-negative-control.jsonl`).

Step 2 result (October 30): `uneven-lower-precheck-20261030-r2-1` (rung `-p`,
build of `076da2a1d`, reviewed) took 30 minutes: all 756 calls returned, 84 nodes
validated, no raw removed. Graded by the same replay
(`full-check-lower-84.jsonl`), all 84 passed every required reference check. The
largest share of a gated event-pair precision ceiling was 0.82% (averaged
current, event 28), the largest raw adjacent-level timing difference 0.055% of
2 ps, and the largest control 0.73 x the new limit. Ten nodes have a control above
the old limit. Fifteen reported control magnitude checks, on events 53, 57 and
65, exceed their ceilings, at most 1.86 x; they are reported, not gated. The rule
is therefore frozen unchanged for this set.

## Predictions and decks

Saved October 30 from a clean checkout of `076da2a1d` before any reference at
these coordinates: `target/uneven-held-out-predictions-20261030`, 336 predictions,
index `72fa4a02`, no fill-adjacent condition. A source-only rebuild reproduced all
337 files byte for byte, and the independent reviewer's own export has the same
index hash. `prepare-acceptance-uneven-lower` reproduced all 336 from the model
and gave deck index `5b95ff0a` (3,024 main plus 3,024 possible retry decks). The
measured predictions set the storage estimate, 107.42 GB, and the launch floor of
116,013,804,349 bytes free.

The replay uses the calibration traces, with the held-out policy's floors,
budgets, quiescence limit, timing gate and precision rule. Calibration nodes
use calibration recipes, so this is evidence about the rule, not a held-out
reference proof. It is not the native route: it does not check approval, build
identity, retries or prediction bindings.

## Order

1. Rule, set and policy (this note), with the full-check replay.
2. Both pre-check steps.
3. Predictions saved from a clean build, with a byte-for-byte reproduction,
   before any reference at these coordinates exists.
4. The native route for this set, with independent code review.
5. Clean build, bundle, contract and the independent contract check.
6. The user's approval of the exact run.
