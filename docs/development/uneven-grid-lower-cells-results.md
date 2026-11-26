# Fresh held-out set result (October 31, 2026)

Status: automatic result and offline diagnosis. Independent evidence review
(GPT-6.1-Sol): round 1 confirmed the outcome and asked for the corrections made
here; round 2 passed. Nothing was promoted. Design:
[uneven-grid-lower-cells-design.md](uneven-grid-lower-cells-design.md).

## Run

`acceptance-20261030-r2-uneven-lower-1`, contract `d7885566`, build at
`4d58878f5`, ran 22:17 UTC October 30 to 04:26 UTC October 31 (about 6 h 9 min).
All 3,024 main calls and all 9 retry calls returned; none failed or timed out.
Every call recorded the reviewed commit before and after. The longest call took
37.3 s (limit 600 s). The raw outputs use 44.3 GiB. All 9,801 summary-bound
files match their hashes. Summary `32e4f4f6`.

The user's approval is app position 5817, directly after the request at 5815.
An earlier "yes" at 5798 was not used: a `/compact` at 5795 separated it from its
request, so the frozen check would have refused the app's export. The request was
sent again unchanged and answered.

Automatic outcome: **INVALID** (runner exit 2).

- 335 of the 336 conditions were graded. 332 passed and 3 failed the model
  comparison.
- 1 condition had no valid reference, so the run is INVALID. The code ranks
  INVALID above FAIL.
- The three failures alone rule out a pass: had the last point been graded, the
  run would have been FAIL or INVALID, not PASS.
- The closest passing point came to 89% of an allowance (averaged current,
  NAND2 event 3); the median closest share was 24%.

The label and this held-out set are consumed.

## The three failures

All three are activity times, and every other check on them passed. Each
reference is well resolved: all 335 graded references passed every gated
precision check, and the largest raw adjacent-level timing difference was 0.29% of
2 ps.

| Case | Point | Metric | Error | Allowance | Share |
| --- | --- | --- | --- | --- | --- |
| 68 | MUX2 event 17, 30 ps, 3 fF | t90 | 23.57 ps | 20 ps | 1.18 |
| 69 | MUX2 event 17, 30 ps, 5/12 load | t90 | 23.02 ps | 20 ps | 1.15 |
| 110 | MUX2 event 27, 630.83 ps, 3 fF | t10 | 29.56 ps | 29.22 ps | 1.01 |

An independent Python measurement from the raw traces and saved predictions
reproduced all nine activity-time errors of these cases to three decimals.

The mechanism is the same in all three. Activity times use the accumulated
`|I-B|`. Where the current crosses its baseline, that total stalls for tens of
picoseconds. In these cases the 10% or 90% mark falls on such a plateau, so a small
shift in accumulated share moves the time a long way:

| Case | Prediction's share at the true time | Target | Activity shortfall |
| --- | --- | --- | --- |
| 68 | 90.77% | 90% | 4.87% |
| 69 | 90.67% | 90% | 1.65% |
| 110 | 8.94% | 10% | 2.97% |

The calibration nodes around each point sit on either side of the mark. For event
17 at 2 fF, t90 is 37.7 ps at 20 ps slew and 90.8 ps at 40 ps. For event 27 the
cell's four corners reach 10.9%, 8.5%, 10.3% and 8.1% of activity at their own
baseline crossings.

These are real model errors, not reference noise, though small in charge. In
case 68 the prediction misses the start of the slow tail: from 60 to 85 ps it stays
near -0.07 µA where the reference rises to +0.46 µA. In case 110 it crosses the
baseline at about -125 ps where the reference does near -75 ps. The integrated
shape stays within its allowance on all three (at most 45%).

The explanation stops short of a cause. Why the prediction differs there is not
established; a sign change is a likely place, and that is a hypothesis. The evidence
does not separate blending from representation and resampling. Case 110 shows why
that matters: resampling the finest reference onto its event grid moves its t10 by
0.47 ps (recorded as the acceptance timing residual), more than the 0.34 ps by
which the case misses its allowance. Grading compares against the raw reference, so
the failure stands. Cases 68 and 69 are not close: their t90 residuals are 0.05 and
0.02 ps against misses of 3.6 and 3.0 ps.

Exposure across the run: of 1,005 graded activity times, 15 sit where one
percentage point of share moves the time by at least the allowance. All three
failures are among them, and the other 12 passed. The largest ratio among the
other 990 is 0.79. This test was chosen after seeing the failures, so it describes
them; it did not predict them.

## The invalid condition

Case 28, NAND2 event 7 at 30 ps and 3 fF. The summary keeps only
`reference_or_metric_invalid`. The offline replay (ignored test
`replay_uneven_acceptance_conditions`; no simulator) names the error at the main
pass and all three retry rungs: "smooth current difference exceeds its inclusive
budget", 6.641 µA against 1 µA, within 1 fs of the input ramp's -25 ps corner.

It is a comparison problem at the corner step, not simulator accuracy: every level
steps to the same -25.28 µA, and the sub-attosecond raw intervals that carry the
step differ in width, so two near-vertical lines differ by much of the step at one
instant. A ripple of about 1 µA just after the corner decides how each level is
classified, and it differs between the attempts:

| Attempt | Corner classification | Revision 15 replay |
| --- | --- | --- |
| Main | Levels 0, 1 reconstruct a jump; level 2 stays raw | Validates |
| Rungs `a`, `b` | All three levels stay raw | Same error |
| Rung `c` | Only level 2 reconstructs a jump | Validates |

The main pass and rung `c` show the mixed jump and raw form already found in
calibration ([uneven-grid-failed-point-rerun.md](uneven-grid-failed-point-rerun.md)).
Rungs `a` and `b` show a raw against raw form, with no jump to anchor, which that
fix does not reach.

Comparison revision 15 fixed the mixed form in calibration, as rung `d`. The
held-out policy does not include it: the frozen retry ladder is rungs `a`, `b`, `c`,
and the code refuses rung `d`. Replaying the main traces under revision 15 passes
every gated reference check, with the largest gated precision share 0.30%. That
replay is diagnosis only. It changes no outcome, it does not establish a remedy for
every rung, and this point's model error was not computed.

This point also has a very sharp feature at 15.709 ps, about 7 µA in under 1 fs,
which its validated neighbour at the larger load does not have. Whether that
feature plays any part was not established.

### Missed before the run

[uneven-grid-failed-point-rerun.md](uneven-grid-failed-point-rerun.md) says whether
held-out references use revision 15 "is decided when that protocol is frozen". No
held-out design records that decision. The ladder was carried forward unchanged,
and the fresh set's design listed it as unchanged without raising the question.

The risk could have been seen. This point's cell has corners (7,1,2), (7,1,3),
(7,2,2) and (7,2,3). The last three are among the calibration's 28 failed
conditions, and (7,2,2) validated only under revision 15. The design checked the
new cells against the three filled model nodes, not against that list. The
pre-check ran one node per event, and event 7's node was at 506.67 ps, far from
these points. No review flagged it. This did not cause the three failures.

## The control rule

The amended rule did what it was for. The same 40 flip-flop conditions that blocked
October 28 held a control at or above the old 2e-17 C limit, all 40 stayed below the
new limit, and all 40 passed the model comparison. The largest control was 0.73 x
the new limit, as in the pre-check. Reported control magnitude checks exceeded
their ceilings 54 times, on events 53, 57 and 65, at most 1.87 x; they are reported,
not gated.

The offline replay of all 336 conditions under the frozen policy agrees with the
run on every condition's reference state (335 validated, case 28 invalid). Its
output and the analysis scripts are in `target/uneven-result-analysis-20261031`.

## What this supports

Under the fixed inputs, process, voltage and temperature, the model passed 332 of
the 335 graded held-out conditions and failed 3 on activity timing. That is not an
acceptance: the run is INVALID and one condition has no validated reference. The
frozen allowances stand, and the three failures are failures. It supports no
general accuracy, silicon stimulus, speed, scale or signoff claim. No limit was
changed and nothing was regraded.

## Next (user decision)

Nothing can turn this run into a pass, and these points cannot be held-out data for
any later model. Options:

1. Stop and record this as the model's result.
2. Calibration-only study (recommended). Hold out calibration nodes, predict them
   from the rest, and measure how often activity times miss on these plateaus.
   Look for the cause of the blend's error and decide from that data whether the
   model should change. Separately decide how held-out references treat corner
   steps, from calibration evidence and not from model errors: revision 15 covers
   the mixed form only, not the raw against raw form above. Any changed model then
   needs new coordinates, frozen predictions and the usual approval.
3. Change the timing gate. Not recommended now: a rule changed after seeing test
   errors is tuning unless calibration evidence supports it on its own, and even
   then it needs a fresh set.

This run's raw outputs stay until that decision. A further run needs 108 GiB free
under the current estimate; 78.6 GiB is free now.
