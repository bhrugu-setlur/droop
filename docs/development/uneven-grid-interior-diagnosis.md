# Interior probe diagnosis (calibration only, November 2026)

Status: done, with the result at the end. The findings were read from the data. The
comparators and their criteria were committed at `2568ff5ff`, before their numbers were
computed. Independent review (GPT-6.1-Sol) reproduced the verdicts and tables and asked
for the narrower wording used here, which was not re-reviewed. The user chose this step after the
[probe result](uneven-grid-interior-probe-results.md). It runs no simulator and changes
no model, limit, profile or held-out record, and no held-out trace is read.

## Question

Why does model `3cc94429` miss at the probe's points, and which remedy does the
calibration evidence support?

## Findings so far

All of this is description, chosen after seeing the numbers. Scripts and outputs are in
`target/uneven-interior-probe-diagnosis-20261102-r1`.

Averaged current, 46 non-inverter failures:

- The worst miss is a steep edge of the main pulse landing a little off. A local time
  shift of 2.2 ps at the median and 4.2 ps at most clears 44 of the 46 within 15 ps of
  the worst point, and 41 over the whole window.
- 38 of all 51 averaged-current failures sit at the end of the input ramp, where 1,611
  of the 2,058 rows have a step. But 1,103 of the 2,007 other points have their largest
  miss there too, and step heights match (6.4 and 6.3 uA), so the step alone does not
  explain a failure.
- The edge time bends with slew. No single weight fixes it: the best slew weight is
  near 0.48 in the two slow cells, 0.32 in 40-80 ps and near 0.05 in 10-20 ps,
  against 0.414 in production.
- Over nine activity fractions, on 1,555 non-inverter points outside the 10-20 ps cell,
  the production straight line in slew has a median time error of 0.32 ps (90th
  percentile 1.94 ps). A straight line in log slew is worse overall, 1.30 ps (4.89). A
  four-node curve is better, 0.12 ps (0.84).

Why the 80-160 ps cell: in the events that fail there, the miss grows with slew while
the allowance falls with the peak, and they meet there. Event 30 misses by 3.5, 5.5,
7.8, 10.4 and 2.4 uA across the five cells, against allowances of 27.8, 18.6, 13.4,
10.0 and 10.0 uA. In that cell, non-inverter points with a peak of 30 to 50 uA have a
median miss of 1.00x their allowance and hold 31 failures, and the other peak bands
have medians under 0.3x.

Many failures look related. Events 30, 33, 76, 79, 80 and 83 carry about 4.1 fC with
almost the same timing, and load barely changes them. They may be one input stage seen
from several events, but that is a hypothesis: the cells' transistors were not
inspected.

Timing, 14 failed marks: in all 12 non-inverter marks the blend's own curve moved the
mark further than transport did, and transport alone stays inside the allowance. So
these come from how the blend redistributes activity, not from the anchors' times. The
two inverter marks differ: their anchors' t90 times are 84 and 162 ps apart, and the
recorded transport, a whole-window stand-in for the inverter's phase blend, misses too.

Spacing: slew-only hide-one checks with anchors 4x apart fail averaged current 20.7% of
the time, against 2.4% for probe points with anchors 2x apart, and the median miss is
about twice as large (paired ratio 2.0). The two groups differ in target, slew weight,
load position and load blending, so this does not show how error scales with spacing.

## Comparators

Test-only. Neither is adopted by this note.

1. Four-slew. At each activity fraction, time and signed charge are weighted over four
   slew nodes in each of the cell's two load columns: the cell's two nodes and one more
   on each side, or the first four nodes in the first cell. The slew weights are the
   Lagrange polynomial in physical slew, and the load weights stay linear. Everything
   else is production: bilinear baselines, 4,096 fractions, the quiet-timing rule and
   the staircase, which clamps any backward time. The inverter keeps its phase blend.
2. Phase for all. The approved inverter phase blend, unchanged, on every cell. An
   earlier trial on the older grid added six NAND failures, so this is a check and not
   an expectation.

Comparator 1 was chosen after seeing the time errors above, and a sweep had shown a
slew weight of 0.5 clears 36 of the 46. That is a peek at a related quantity, so this
is post hoc and labelled that way. A straight line in log slew is not tested, because
its time error is worse everywhere.

## Criteria, fixed now

A comparator is worth proposing only if all three hold:

1. Failed counted points at least halve, from 66 to 33 or fewer.
2. No check name fails more often by more than the larger of 10% or two points.
3. Total failed checks do not rise on the slew-only hide-one checks with anchors 4x
   apart. Comparator 1 uses nodes `i-2, i-1, i+1, i+2` there and skips nodes without
   them, and the skipped count is reported.

The weighted rate `r` is reported for each, and passing does not require it to reach
0.2%. Passing proposes a change and does not adopt one. Adoption is a separate user
decision and needs a new model, new coordinates, frozen predictions and approval.
Limits do not move.

Comparator 1 is graded by a numpy port of the blend and comparison, which must first
reproduce every production outcome and failed-check list on the points it is used on.
Comparator 2 runs on the existing Rust code, which must reproduce the production
grading byte for byte.

## Result (November 2, 2026)

Neither comparator is worth proposing. Both fail all three criteria.

| | Production | Four-slew | Phase for all |
| --- | --- | --- | --- |
| Failed counted points | 66 | 127 | 175 |
| Cleared, newly failed | | 36, 97 | 50, 159 |
| `r` | 3.54% | 7.30% | 10.05% |
| Inverter | 7 | 7 | 7 |
| NAND2 | 5 | 12 | 7 |
| MUX2 | 30 | 53 | 59 |
| Clock buffer | 0 | 0 | 21 |
| Flip-flop | 24 | 55 | 81 |
| Averaged current | 51 | 111 | 162 |
| Shape | 2 | 96 | 57 |
| t10, t50, t90 | 1, 4, 9 | 58, 35, 20 | 1, 3, 57 |

On the slew-only hide-one checks, four-slew takes failed checks from 1,060 to 1,809 on
the 3,039 checks it can use, skipping 1,013. Phase for all takes them from 1,305 to
2,849 on all 4,148.

The grading is sound. The numpy port reproduces every production outcome and
failed-check list: 1,950 of 1,950 non-inverter probe points and 4,052 of 4,052 hide-one
checks. With the test-only switch in place, the Rust production grading reproduces
`bbfde6b5` byte for byte.

That match cannot validate negative weights, because production never uses them, so the
reviewer's separate eight-row signed-weight check matters too, and it agreed. One port
detail differs: it keeps idle knots for any nonzero timing weight, where production
needs a positive one. That touches 12 probe points and 12 hide-one checks, and the
literal rule changes no classification. Separately, the comparators section says log
slew is worse "everywhere". It is worse overall. That section stays as committed.

### Cause

Description, and the last step is a likely explanation and not proven.

The averaged-current misses are small time errors on steep edges. The blend places an
edge a few picoseconds from where it really is, because that edge does not move in a
straight line with slew, and on a slope of about 1.7 uA/ps that reaches the allowance.
The miss peaks where a pulse's falling edge meets the end of the input ramp.

Aligning the ramp supports this part. Phase for all clears 43 of the 46 non-inverter
averaged-current failures, including all 34 at the ramp end. The cost is 154 new ones:
54 at the ramp end and 100 not, though most sit close to it (0.82 to 1.08 of the
half-width from the 10th to the 90th percentile, 0.50 to 1.48 in full). It is not a clean
test of alignment, because splitting into phases also changes how charge is shared and
cancels. So the rows seem to hold two kinds of feature, some tied to the input ramp and
some tied to the cell's own delay. Production lines up by activity share and phase by
ramp position, and neither lines up both. This fits the inverter too, which has the
phase blend and the highest failure share.

Four-slew's curve fits times better at a fixed activity fraction, and it clears 36
failures, but it adds far more. With negative weights the blended time runs backward at
638 counted non-inverter points, including 92 of its 97 new failures, and the staircase
then clamps it. The reviewer's post hoc split points the same way. Non-inverter failures
are 59 in production, 120 in full four-slew, 134 with four-slew timing and linear charge,
and 63 with linear timing and four-slew charge. So timing and clamping look like major
contributors, though that does not show every new failure has that cause.

The timing misses are a separate cause, listed above: the blend redistributes activity.

### Would more nodes help?

Not known. It is an unmeasured hypothesis. The spacing comparison above is suggestive
(paired ratio 2.0, 10th to 90th percentile 1.1 to 2.7, and about 1.46 for timing's tail).
But it compares different targets and leaves out the inverter, so it does not measure
what closer nodes would do.

The table is arithmetic on a condition, not a forecast. It shrinks each failed point's
worst error by `k`, with every passing point assumed to stay passing. It is shown two
ways because nothing here says the inverter's failures would shrink at all.

| `k` | Every cell shrinks | Inverter stays as it is |
| --- | --- | --- |
| 2.0 | 2 left, 0.06% | 8 left, 0.19% |
| 1.46 | 4 left, 0.12% | 9 left, 0.23% |
| 1.1 | 18 left, 0.75% | 20 left, 0.80% |

The inverter's seven failures alone contribute 0.15% of `r`, so closer nodes reach the
0.2% line only if the other cells shrink a lot or the inverter shrinks too. Slow-slew,
light-load cells stay unmeasured.

## Next step

This is the user's decision. No limit changes, and a new held-out set is still not fair.

Options, with the recommendation first:

1. A small pilot: reuse saved probe rows as targets and simulate only new anchors around
   them at the same loads, such as 95 and 135 ps around 113 ps. The same target is then
   predicted from closer anchors, so this measures what closer nodes do. Include failing
   families, passing controls and inverter timing cases. It needs a new policy, review
   and approval of the exact run, and would be sized first.
2. Add all five new slews: about 5,190 conditions, about 23 h, then a fresh held-out
   set.
3. Stop here and record the model's limits.

A blend that handles both kinds of feature is possible but untested, and two simpler
attempts have now failed.
