# Closer-load pilot (calibration only, November 2026)

Status: plan, fixed before any point is simulated. The user chose this step on
November 3 after the [remaining-failures note](uneven-grid-closer-slew-remaining-failures.md).
The exact run still needs independent review and the user's approval. This pilot
changes no model, limit or held-out record, and its rows never enter a model.

## Question

Do closer load nodes clear the misses that closer slews left, without adding new ones?
The note found that MUX2 event 27's three misses come from mixing two loads, that closer
slews do not touch them, and that the miss grows as load nodes get further apart. That
suggests closer loads would help, but it was not measured.

## Design

Same targets and slews as the [closer-slew pilot](uneven-grid-closer-slew-pilot.md),
closer loads. Each of its 146 targets, a saved probe row at the geometric centre of a
model cell, is predicted from four new anchors: that pilot's slews `a 2^(1/4)` and
`a 2^(3/4)`, at loads `l r^(1/4)` and `l r^(3/4)`, where the load cell runs from `l` to
`r l`. The target stays at the centre of a cell half as wide on both log axes. 81
targets sit in factor-2 load cells. The other 65 sit in the upper load cells of every cell
type (inverter 5, NAND2 7, MUX2 23, clock buffer 7, flip-flop 23), where `r` is 1.2 to
1.99, so their load anchors are 1.10 to 1.41 apart.

Against the closer-slew pilot only the load spacing changes. Against production both
change. Everything else stays as in those runs: the inverter's phase blend and the
other cells' quantile blend, straight lines in physical slew and load, the comparison
and its allowances, rung `q` with the base recipe. The two stricter-recipe targets,
failed (7,1,3) and near (7,3,0), keep the same limit as before.

The anchor slews are the closer-slew pilot's, to the bit, so a test already keeps them
away from every consumed held-out slew.

Node checks: the closer-slew pilot's ten (event, load) pairs again, two per cell type,
re-simulating the 80 ps node through this build. Each saved row must equal the model's
row, and a test holds their decks equal to the calibration's apart from comment lines.

The pilot's anchors are named by slew index `16 + 2 c + side` and load index
`2 k + side` for slew cell `c` and load cell `k`; the node checks use slew index 26 at
their load node. The pilot index bound rises from 16 to 32 for this. Targets, anchors
and node checks are pinned in `fixtures/cell-current/uneven-grid-closer-load-policy.json`,
built by a script kept with the run's preparation records.

## Run

The closer-slew pilot's route, rung and checks: the calibration recipes, window and
limits, with comparison revision 15 and row-to-raw residuals kept. Failed conditions are
recorded and not retried. Each validated condition saves its row and removes its three
switching raws. Control raws stay.

Size: 594 conditions (584 anchors and 10 node checks), 5,346 requests and 2,958
distinct simulations (1,782 switching and 1,176 control), about 3.3 h at the closer-slew
pilot's measured 4.07 s per simulation. Every anchor load is new, so no control deck is
shared with an earlier run. Control raws should take about 16 GiB at the probe's mean
of 14.3 MiB, and up to about 30 GiB at its largest. The job runs as `Interactive`, on
AC power, lid open, with the storage guard at 8 GiB free. The exact counts and the
launch floor go in the run contract.

Free space is about 19 GiB, not enough. The interior probe's and the closer-slew pilot's
kept raws, about 28 GiB, are raw outputs of finished calibration-only runs. Removing
them under the retention rule, with a raw-removal manifest each, needs the user's
approval. This pilot compares with the closer-slew pilot through its saved grades and
rows only, never its raws, so removing them does not affect the comparison.

## Grading

As in the closer-slew pilot: predict each target from its four anchors with the
production blend and compare with its saved row under the acceptance comparison. A
target with an invalid anchor is not graded. Pair each result with the target's
production grade (`graded/interior-probe.jsonl`) and its closer-slew grade
(`graded/closer-slew.jsonl`).

The grader is the closer-slew pilot's, with the anchors' own loads in place of the load
nodes. Given closer-slew anchors it must regrade that pilot byte for byte, and given
production nodes it must reproduce the probe, as before.

The instrument check comes first, as before: if any valid node check's row differs from
the model's row, or a cell type has no valid node check, the result is inconclusive.

## Decision rules, fixed now

Coverage, as before: at least 90% of the failed group and of the near and other groups
together must be graded, and each cell type needs at least 5 of its 10 other points
graded. Otherwise no rule applies and the gaps go to the user. An ungraded failed point
counts as still failed.

`r''` is the closer-slew pilot's estimate on these grades:

    r'' = sum of w (f + n + m U / R) / G

with `f` the failed group still failing, `n` near points failing and `m` other points
failing out of `R` graded, per cell type, and `U`, `G` and `w` as before. The closer-slew
pilot gave `r'` = 0.349% with 11 failed points left.

1. `r''` up to 0.2%: closer nodes in both directions look enough at these points. Sizing
   a model with the closer slews and loads becomes the recommendation.
2. `r''` over 0.2% but no higher than 0.349%, no more than 11 failed points left
   (ungraded included) and at most one other point failing: closer loads do not reach
   the line. Where the rest sit goes to the user.
3. Anything else: closer loads lose ground against closer slews alone, so this does not
   support refining the load axis.

Apply the rules at the near-limit extremes and with the two stricter-recipe targets at
their production result, as before. In each of these readings, rule 2's bounds are the
closer-slew pilot's result under the same reading: 0.309% and 10 when near-limit
failures pass, 0.349% and 11 when near-limit passes fail, 0.371% and 12 with the two
targets at their production result. The bounds are the exact values in the closer-slew
pilot's `analysis.json`, shown here rounded, and a rate equal to its bound is within it.
If any reading gives a different rule, the outcome is not settled.

Also reported, as description and not a rule:

- The note's prediction: event 27's three misses, (27,0,5), (27,0,7) and (27,3,2), pass.
  If they do not, its explanation is wrong or incomplete.
- Each of the closer-slew pilot's 11 still-failing points, and any point that newly fails.
- The paired ratio of each target's worst check, closer slews over closer loads and
  production over closer loads, by group and cell type.

No result here adopts anything. Rule 1 is a recommendation, and a new held-out set stays
unfair until a rebuilt model has been checked.

## Limits

- The closer-slew pilot's limits all carry over: fast-slew cells only, the middle of a
  cell, a selected sample, saved-row comparisons, and an estimate from about 10 other
  points per cell type, where one failing point moves `r''` by 0.2 to 5.4 points.
- The anchors are new simulations in both directions, so against the closer-slew pilot
  the change is load spacing measured through different anchor rows.
- A model refined in both directions would hold far more rows than either pilot. This
  pilot does not size or predict it.
