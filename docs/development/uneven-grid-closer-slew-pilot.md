# Closer-slew pilot (calibration only, November 2026)

Status: plan, fixed before any point is simulated. The user chose this step on
November 2 after the [diagnosis](uneven-grid-interior-diagnosis.md). The exact run still
needs independent review and the user's approval. Review round 1 tightened the rules
below, also before any point was simulated. This pilot changes no model, limit or
held-out record, and its rows never enter a model.

## Question

Do closer slew nodes clear the probe's misses? The diagnosis could not measure this,
because its spacing comparison used different targets.

## Design

Same target, closer anchors. Each target is a saved probe row at the geometric centre of
a model cell. Production predicts it from slews a factor 2 apart, `a` and `2a`. The pilot
predicts it from new anchors a factor 1.41 apart, `a 2^(1/4)` and `a 2^(3/4)`, so the
target stays at the centre of a cell half as wide on a log axis. Those are 11.9, 16.8,
23.8, 33.6, 47.6, 67.3, 95.1, 134.5, 190.3 and 269.1 ps.

Everything else stays as production: the cell's two load nodes and load weight, the
inverter's phase blend and the other cells' quantile blend, a straight line in physical
slew, the comparison and its allowances. Only the slew spacing changes, so this tests
what extra slew nodes would do, with two limits:

- Two targets also change how their anchors were simulated. Failed target (7,1,3) and
  near target (7,3,0) use production nodes that came from stricter reruns, and the pilot
  uses the base recipe. The analysis also keeps them at their production result, and if
  that changes the rule the outcome is not settled.
- Rung `q` admits a condition under comparison revision 15, and most production nodes
  passed revision 14. The row is built the same way, so this changes which conditions
  validate and not what a row holds. The node checks test this directly.

The diagnosis suggested anchors at the target's own load. That would also remove load
blending and mix two effects, so the pilot uses the load nodes.

The new anchors form a grid shifted from the one option 2 would build, because a target
cannot be its own anchor. The test is cell width, not those exact coordinates.

## Targets

| Group | Rule | Points |
| --- | --- | --- |
| Failed | Every failed counted point | 66 |
| Near | Every pass whose worst check is at least 0.9 of its allowance | 30 |
| Other | Two other passes per cell type and slew cell, lowest SHA-256 of `closer-slew-pilot\|event\|slew cell\|load cell` | 50 |

| Cell type | Failed | Near | Other |
| --- | --- | --- | --- |
| Inverter | 7 | 0 | 10 |
| NAND2 | 5 | 5 | 10 |
| MUX2 | 30 | 13 | 10 |
| Clock buffer | 0 | 0 | 10 |
| Flip-flop | 24 | 12 | 10 |

Failed points were chosen because they failed, so some would clear with any small change.
The near group is the other side of that: if the new anchors only add noise, some of them
will fail, and each one counts. The other group looks for new failures. At 50 points it
would have about a 92% chance of catching a problem that fails 5% of points, the scale
of the two rejected comparators, if failures were independent. They cluster by event, so
the true chance is lower. It cannot show a rate near 0.2%.

Ten node checks, two per cell type, re-simulate an existing 80 ps node through this route.
The saved row must equal the model's row. They use (event, load) pairs already in the
pilot whose node came from the main calibration pass, so they add no control decks, and a
test holds their decks equal to the calibration's apart from comment lines.

Targets, anchors and node checks are pinned in
`fixtures/cell-current/uneven-grid-closer-slew-policy.json`. The scripts that build it and
apply the rules below are kept with the run's preparation records, and the run contract
pins both.

## Run

The probe's route, rung and checks: the calibration recipes, window and limits, with
comparison revision 15 from the main pass and row-to-raw residuals kept. Failed conditions
are recorded and not retried. Each validated condition saves its row and removes its
three switching raws. Control raws stay.

Size: 582 conditions (572 anchors and 10 node checks), 5,238 requests and 2,613 distinct
simulations (1,746 switching and 867 control), about 2.4 h on four workers, or about
2.9 h with the probe's measured overhead. Control raws should take about 13 GiB. The job runs as `Interactive`,
on AC power, lid open, with the same storage guard at 8 GiB free. The exact counts and the
launch floor go in the run contract.

## Grading

Predict each target from its four anchors, with the production blend, and compare with its
saved row under the acceptance comparison. Each target takes one of the probe's results.
A target with an invalid anchor is not graded. Pair each result with the same target's
production grade, which is already saved in `graded/interior-probe.jsonl`.

The grader must reproduce production: given the production nodes as its anchors, it must
give the same result as the probe's grader, and a test holds it to that.

A check on the instrument comes first. If any valid node check's row differs from the
model's row, or a cell type has no valid node check, the result is inconclusive and the
rules below do not apply until that is explained.

## Decision rules, fixed now

Coverage: at least 90% of the failed group and of the near and other groups together must
be graded, and each cell type needs at least 5 of its 10 other points graded. If not, the
result is inconclusive, no rule applies and the gaps go to the user. An ungraded failed
point counts as still failed.

For each cell type, `f` is failed points still failing, `n` is near points now failing and
`m` is other points now failing, out of `R` graded other points. `U` is that cell type's
remaining passing probe points, `G` its graded probe points and `w` its share of the 84
events. The estimated rate is the sum over cell types:

    r' = sum of w (f + n + m U / R) / G

1. `r'` up to 0.2%: closer nodes look enough in the fast cells. Adding all five slews
   becomes the recommendation.
2. `r'` over 0.2%, the failed group at least halves (33 or fewer left, ungraded included)
   and at most one other point fails: closer nodes help but are not enough alone. Take
   where the rest sit to the user.
3. Anything else: this does not support the 23 h run.

Apply the rules at the probe's two near-limit extremes too, with its table of row-to-raw
moves on each target's error and allowance, and once more with the two stricter-recipe
targets at their production result. If any of these gives a different rule, report the
outcome as not settled.

Also report, as description, the paired ratio of each target's worst check (production
over closer anchors) by group, cell type and failed check, and the inverter on its own,
since its seven failures alone contribute 0.15% of `r`.

No result here adopts anything. Rule 1 is a recommendation, and a new held-out set stays
unfair until a rebuilt model has been checked.

## Limits

- This measures the fast-slew cells only. Slow-slew, light-load cells stay unmeasured, and
  held-out case 110 sat there (630.83 ps, 3 fF).
- It measures the middle of a cell, as the probe did.
- The rate is an estimate from a small sample. Failures cluster by event, and `U / R` is
  large, so one other point can move `r'` a long way.
- A model with new slews would hold rows the pilot does not, so this does not predict that
  model's rate at any other point.
- Comparisons are with saved rows, as in the probe.
