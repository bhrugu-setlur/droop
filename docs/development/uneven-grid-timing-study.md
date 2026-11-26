# Uneven-grid timing study (calibration only, November 2026)

Status: done, with the result at the end. The plan and the follow-up's criteria
were each committed before their numbers were computed. Independent review
(GPT-6.1-Sol) round 1 reproduced the counts and asked for the corrections made here;
round 2 passed.
The user chose option 2 of the [fresh set's result](uneven-grid-lower-cells-results.md).
This study changes no model, limit, profile or held-out record. It runs no
simulator. A changed model would still need new coordinates, frozen predictions
and the usual approval.

## Questions

1. How often does the model miss an activity time at a node it has not seen?
2. Are those misses on plateaus, where one point of accumulated share moves the
   time by at least the allowance?
3. Is the cause the blend? At each activity fraction the blend averages the time
   each row reaches that fraction, so a mark whose rows sit on opposite sides of a
   plateau lands inside it. Signed charge also averages, so opposite-sign rows can
   cancel and shrink the blend's own activity.
4. How much of the real model's grid is exposed to this?
5. Should the model change?

The three held-out failures suggested these questions, so the plateau idea is not
independent of them. Nothing here is chosen from held-out errors: no held-out
trace or prediction enters the data, and those points stay consumed.

## Data

The rows of model `3cc94429` (`uneven-model-20261028-r2-1`): 11,415 measured rows
and three fills. A row is the finest trace resampled onto the event's grid. Rows
are the reference here, so grading is against the row and not the raw trace.

## Hide-one checks

For every event and every node with neighbours on both sides, predict the node
from those neighbours with the model's own blend and physical linear weights, and
grade with `compare_curves` over the event's window. Three kinds:

- slew: the nodes one step either side at the same load;
- load: the nodes one step either side at the same slew;
- both: the four diagonal nodes, the closest match to a real query.

A check touching a filled node is reported as skipped. A zero-weight blend error
is retried with the same mixture split between duplicate rows, as in the pilot, and
any remaining error is reported.

Hiding a node doubles the cell. Anchors are 4x apart on the factor-2 ladders, where
the real model's are 2x apart, so these rates overstate the real model's. The
report splits checks into close (every hidden axis's anchors at most 2.5x apart)
and wide (the rest). Only close checks compare in size with real queries. Wide
checks show patterns, not rates.

## Measures for each mark (t10, t50, t90)

- Exposure: `max(t(f+1%) - t(f), t(f) - t(f-1%)) / allowance` on the hidden row,
  the same definition as the fresh set's report. Exposed means at least 1.
- Transport time: the blend's activity-weighted average of the anchors' times at
  that fraction. Straddled means the anchors' times differ by at least the
  allowance.
- Prediction's share at the true time, and how far that is from the target share.
- The blend's activity against the rows' weighted average, which measures
  cancellation.

## Model cell scan

For each real model cell (four adjacent nodes) and mark, the spread of the four
corners' times over the cell's smallest allowance. If the true time stays between
the corners, a spread under 1 rules out a miss from this mechanism inside that
cell. The report gives the share of cells at 1x and above by cell and mark. Only
afterwards, as a description, it says whether the cells of the three held-out
failures are flagged.

## Decision rules, fixed now

- Timing misses count as plateau misses if at least 80% of close timing failures
  are exposed.
- The blend counts as the main cause if at least half of close timing failures
  are straddled and their transport time alone misses the allowance.
- A model change is worth trying only if the blend is the main cause and at least
  1% of real cell and mark pairs are at 1x and above.
- If close checks have too few timing failures to decide (under 20), the report
  says so and uses wide checks for pattern only.

## Follow-up, fixed before computing it

The first planned numbers showed most timing failures were neither exposed nor
straddled, and that the blend's own curve moved a mark further than transport did
in most of them. The timing miss rate also rose steeply with cancellation. So this
is a post hoc comparator, and it is labelled that way.

It blends each row's positive and negative excess separately and adds the two
results, so rows of opposite sign at one activity fraction cannot cancel. Total
signed charge is unchanged. It is test-only code on the same hide-one checks.

It is worth proposing only if all three hold, on close and on wide checks alike:

1. timing failures at least halve;
2. total failed checks do not rise;
3. no check name fails more than 10% more often.

Passing proposes a change and does not adopt one. Adoption is a separate user
decision and needs a new model, new coordinates, frozen predictions and approval.
Held-out traces and predictions are not used to judge it.

## Not in this study

Changing the timing limit. How held-out references treat corner steps is the
second half of option 2 and gets its own section once this part is done.

## Result (November 1, 2026)

Commit `b9618b99d`, ignored test `uneven_timing_study`, on model `3cc94429`. No
simulator ran. Outputs are in `target/uneven-timing-study-20261101` and
`-by-sign-r2`; the analysis scripts are in `-analysis`. `hide-one.jsonl` is
`8903d98b` and a repeat from the committed tree matched it byte for byte. All 80,142
mark times agree with the comparison's own timing errors. No blend or comparison
failed.

The comparator figures are from `-by-sign-r2` (`386f9953`). Review found its merge
could lose a step between adjacent representable times. The fix changed no check's
outcome or failed-check list from the first comparator run.

### Planned rules

| Rule | Measured | Outcome |
| --- | --- | --- |
| At least 20 close timing failures | 15 | Too few to decide |
| Plateau misses: 80% of close failures exposed | 6.7% (wide 8.4%) | Inconclusive; wide points to no |
| Blend main cause: 50% straddled and transport misses | 26.7% (wide 14.4%) | Inconclusive; wide points to no |
| Model change worth trying | Needs the rule above | Not met |

So the plan's answer to question 5 is no. Under the 20-failure rule the close
figures decide nothing alone and the wide ones show pattern only, but both point
the same way.

The inverter limits these figures. Its production prediction uses the phase blend,
while the transport measure and the comparator use the whole-window blend, so for
the inverter neither isolates what production does. All four close failures
counted as straddled and transport misses are inverter failures. Without the
inverter it is 0 of 6 close and 73 of 567 wide, and exposed is 1 of 6 and 50 of 567.

| Group | Checks | Failed | Failed timing marks |
| --- | --- | --- | --- |
| Close | 7,927 | 251 (3.2%) | 15 of 23,781 (0.06%) |
| Wide | 18,787 | 2,773 (14.8%) | 630 of 56,361 (1.1%) |

28 checks were skipped for touching a fill. Failures are mostly not timing. Averaged
current fails 208 times in close checks and 2,221 in wide ones, shape 34 and 757.

Exposure is a real risk factor but not the main one. On wide checks an exposed mark
misses 5.4% of the time and an unexposed one 1.0%, yet 92% of misses are unexposed.
Exposed marks are 2.0% of all marks.

The fresh set's misses were unusual. All three were exposed, with a share gap of
about 1 point. Here only 2 of 15 close and 53 of 630 wide misses have a gap that
small, and the median gap is 4.7 and 2.8 points.

Close checks do not reach every place the fresh set failed. Cases 68 and 69 sit in
the 20 to 40 ps slew cell, and no close check hides a slew below 507 ps. Hiding a
fast slew doubles its cell to 4x, so calibration rows alone cannot measure a factor-2
fast-slew cell. That would need new calibration simulations inside those cells.

The model cell scan and "straddled" turned out to be broad risk indicators, not
sufficient tests. The plan did not foresee this. 49.0% of cell and mark pairs are at
1x and above, so rule 3's 1% floor adds nothing here. The three failing cells are
flagged (2.65x, 2.12x, 6.07x), but so is about half of the grid, and marks also move
smoothly with slew, which transport handles. Without labels inside real cells the
scan's predictive value is unknown. Straddled marks do carry risk: on wide checks
they miss 1.89% of the time against 0.44% otherwise, and hold 78.7% of misses while
being 46.5% of marks.

### After the plan: cancellation

Post hoc, and labelled as such. In 531 of 630 wide and 9 of 15 close failures the
blend's own curve moved the mark further than transport did. Timing misses rise
with cancellation (1 - blend activity / the rows' weighted mean activity):

| Cancellation | Wide checks | Timing failed |
| --- | --- | --- |
| under 0.2% | 12,012 | 0.6% |
| 0.2-1% | 2,471 | 0.2% |
| 1-3% | 1,835 | 2.2% |
| 3-6% | 1,418 | 8.7% |
| 6-12% | 452 | 12.6% |
| over 12% | 599 | 42.7% |

The sign-separated comparator stops opposite signs cancelling at one activity
fraction, but its separately placed lobes can still overlap in time. Activity loss
over 0.2% falls from 2,404 to 1,621 close checks and from 6,775 to 3,224 wide ones,
and reaches 26.6%. It fails its criteria:

| | Close | Wide |
| --- | --- | --- |
| Timing failures | 15 to 37 | 630 to 493 |
| Total failed checks | 251 to 263 | 2,773 to 2,572 |
| Averaged current | 208 to 208 | 2,221 to 2,149 |
| Shape | 34 to 30 | 757 to 541 |
| t10 | 0 to 0 | 131 to 46 |
| t50 | 0 to 0 | 164 to 113 |
| t90 | 15 to 37 | 335 to 334 |

Without the inverter, whose comparator also drops the phase blend, it still fails:
timing goes from 6 to 30 close and 567 to 467 wide.

It helps MUX2 (wide timing 259 to 141) and hurts NAND2 (close timing 5 to 15) and the
flip-flop (0 to 15). It is not proposed. The paired wide results show why the totals
need care:

| Wide mark | Fixed | New | Stayed |
| --- | --- | --- | --- |
| t10 | 107 | 22 | 24 |
| t50 | 52 | 1 | 112 |
| t90 | 72 | 71 | 263 |

On close checks t90 has 8 fixed, 30 new and 7 stayed. So sign handling is associated
with t10 and t50 misses, without proving it causes them, and this prototype gives no
net t90 benefit. That does not rule out cancellation as a part of t90 misses. All 15
close timing failures are t90, and their cause stays unknown.

### What this means

- The plateau explanation in the [result note](uneven-grid-lower-cells-results.md)
  describes those three failures. It does not describe calibration's timing misses
  in general.
- A timing exemption for plateaus would have no calibration support. It would
  remove 8% of wide misses and 7% of close ones, yet all three fresh-set failures,
  which is what tuning to test errors looks like.
- No model change follows from this study.
- All 336 conditions must pass. Taking the fresh set's 3 failures in 335 as a shared
  independent rate gives about a 5% chance of a clean set. That is an illustration,
  not a measured probability for any particular set: failures are sparse and
  clustered. It is enough to say a new set with this model is not worth its six
  hours. Calibration's rates (3.2% close, 14.8% wide) come from wider spacing or
  other coordinates and do not refine it.

## Corner steps

Reference evidence only; no model error enters this. Saved event 7 traces were
replayed through the production checks with and without revision 15. `n/a` means
that attempt's raw outputs were removed because it validated.

| Point | Main | Rung a | Rung b | Rung c |
| --- | --- | --- | --- | --- |
| (7,0,5) 10 ps, 16 fF | valid | valid | valid | valid |
| (7,1,3) 20 ps, 4 fF | valid | valid | valid | n/a |
| (7,1,4) 20 ps, 8 fF | valid | valid | valid | valid |
| (7,2,2) 40 ps, 2 fF | valid | invalid | invalid | valid |
| (7,2,3) 40 ps, 4 fF | valid | n/a | not run | not run |
| (7,3,0) 80 ps, 0.5 fF | valid | n/a | not run | not run |

These are the states under revision 15. Under the frozen comparison every replayed
state above is invalid, so revision 15 changed all of them except the two rung
`a` and `b` entries at (7,2,2).

Point (7,2,2) repeats case 28's pattern. At its corner the main pass and rung `c`
are mixed (level 2 has a jump, levels 0 and 1 stay raw) and validate. Rungs `a` and
`b` keep all three levels raw and fail with the same error, 4.93 µA against 1 µA.
So the stricter retries are what produce the raw against raw form here. No main
pass in these six points or in case 28 shows it.

As a safety check only, all 336 fresh-set references were replayed under revision
15. All 336 validate. Case 28 changes to valid, and the other 335 keep their state
and comparison diagnostics. This changes no outcome, it is not the basis for the
decision below, and case 28's model error was not computed.

Decision for a future held-out set: use revision 15 from the main pass, so that
these points validate before the retry ladder is reached. Add no raw against raw
rule now. Revision 15 acts only on an unmatched corner jump, so a future main pass
that keeps every level raw would still leave that point invalid. Nothing here shows
the main recipe prevents that, so the response to it must be frozen with the next
protocol. All of this needs the user's approval with any future set; nothing is
changed now.

## Conclusion

Keep the model and the limits as they are. The model's held-out result stays 332 of
335 graded, with the run INVALID. Calibration evidence supports neither a model
change nor a plateau exemption. The next step that could change that is new
calibration simulations at the centres of fast-slew, light-load cells, which is a
new scope and cost for the user to decide.
