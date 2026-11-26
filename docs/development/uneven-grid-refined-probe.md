# Refined model probe (calibration only, November 2026)

Status: plan, fixed before any simulation. The [refined plan](uneven-grid-refined-plan.md)
named a short slow-slew probe as the step after the model check. On November 8 the user
chose to widen it to the fast cells as well ("ok go with option 2"). The exact run still
needs code review, its run contract, the independent check and the user's approval. This
probe changes no model, limit or held-out record. Its points are not held-out data, and
its rows never enter a model.

## Question

How often does the refined model (`4ed25c8d`) fail between its nodes?

- Slow-slew cells (320 to 1,500 ps): no model has been checked there.
- Fast-slew cells (10 to 320 ps): the refined model's evidence there is selected. The
  model check graded points next to hard spots (1.74%), and the closer-load pilot's
  0.102% rests on about 47 unselected points.

## Design

Each point sits at the geometric centre of one refined model cell, on both axes, as in
the interior probe, and is named by that cell's lower nodes.

- Fast-slew cells: the ten refined cells from 10 to 320 ps (slew cells 0 to 9), so 11.89
  to 269.09 ps, the closer pilots' anchor slews.
- Slow-slew cells: 320-507, 507-755, 755-1,003, 1,003-1,252 and 1,252-1,500 ps (slew
  cells 10 to 14), so 402.66, 618.49, 870.35, 1,120.64 and 1,370.22 ps. Linear centres
  would be 630.83, 1,127.5 and 1,375.83 ps for three of these, which are consumed
  held-out slews.
- Loads: the geometric centre of every refined load cell: 22 (inverter, NAND2,
  flip-flop), 24 (MUX2) or 28 (clock buffer) of them.
- Every event gets the same number of points, as held-out sets do (four per event). So
  each failure weighs the same, and the rate is close to the one such a set would face.
  For an event at place `i` in its cell type, with `L` load cells:
  - fast slew cell `s` takes the load cells `l` with `(i + s + l) mod L == 0`: one point
    per cell, ten per event;
  - slow slew cell `s` takes those with `(i + s + l) mod (L/2) == 0`: two points per
    cell, one in each half of the load cells, ten per event.
- Node checks: 10 conditions at the 755 ps node. Each cell type's first event sits on load
  node 4 (2 fF, an uneven-grid node whose row came from the October main pass) and its
  last on load node 5 (2.83 fF, a new node whose row came from the new-node run). Each
  saved row must equal the model's row exactly. A test holds their decks equal to the
  calibration decks apart from comment lines.

That is 1,680 points and 10 node checks: 1,690 conditions, pinned in
`fixtures/cell-current/uneven-refined-probe-policy.json`. A script kept with the run's
preparation records wrote the file; the code accepts it only if it matches its own list.

The rule uses no held-out error. The slow-slew cells were chosen because the plan left
them unmeasured. One fresh held-out failure (case 110, 630.83 ps, 3 fF) sat in a slow
cell; that is disclosed, not used. A test keeps every point's slew more than 0.1% from
every consumed held-out slew of its event; the closest is 0.28%, at 134.54 ps. The next
held-out design must keep away from these points too.

## Size

From rendering every request (ignored test `refined_probe_deck_counts`): 15,210 requests,
5,070 switching decks (none shared) and 2,175 distinct control decks, so 7,245
simulations. Control decks hold the inputs still, so they do not depend on slew.

Run time: about 8.2 to 10.0 h at 4.07 to 4.95 s per simulation, the October and refined
runs' rates. The refined run's calls took the same time at slow and fast slews (15.4 and
15.6 s mean), and this probe has the calibration's mix of events.

Disk: about 31 GiB kept, nearly all control raws at about 14.4 MiB each, plus records
and the raws of any invalid condition (about 40 MB each). Launch floor about 50 GiB: the
run, the disk guard's 8 GiB, other use of the shared disk and a margin. About 164 GiB is
free, so nothing has to be removed first.

For scale, the plan's slow cells alone (option 1) would have been 840 points and about
5.3 to 6.4 h.

## Run

Policy `uneven-refined-probe-policy.json` on the refined-grid inputs, through the failed-
point rerun route with the new-node run's summary as its source. Its one rung is the
interior probe's: the refined calibration recipe, window and limits, comparison
revision 15, and case records that keep row-to-raw residuals. Failed conditions are
recorded and not retried. Each validated condition saves its row and removes its three
switching raws; control raws stay. The job runs as `Interactive`, on AC power with the
lid open, with the disk guard at 8 GiB free, from a clean build checkout, after the run
contract, run checkpoint and the user's approval of the exact run.

## Grading

The ignored test `refined_probe_grade` grades with the refined model check's grader:
place each point with `locate_axis`, predict it with the production blend, and compare
with its saved row under the acceptance comparison and allowances. The reference is the
saved row, as in every probe. A node check passes if its row's curve and endpoints equal
the stored row's.

Each point is failed (mismatch or blend error), passed, or not graded (invalid condition,
invalid reference or comparison error). Points touching a filled node are reported and
left out of the rate and coverage. Near-limit points use the interior probe's bounds from
the row-to-raw residuals. An analysis script, pinned by the run contract, applies the
rules below.

## Decision rules, fixed now

First the instrument check: if any valid node check's row differs from the model's row,
or a cell type has no valid node check, the result is inconclusive.

Coverage: each cell type needs at least 90% of its counted points graded, and at least
half of its counted points in each slew cell. Otherwise no rule applies and the gaps go
to the user.

`r` is each cell type's failed share of graded points, weighted by its share of the 84
events, over all 1,680 points. Each region's rate is also reported.

1. `r` up to 0.2%: no sign the model needs more nodes before a held-out set. At 0.2%, 336
   points have about a 50% chance of a clean set. The next step is the new held-out
   design, with its own contract check and the user's approval.
2. `r` over 0.2%: stop. The failures go to the user by event, slew cell and region, with
   a sizing of nodes where they sit.

With every point graded, rule 1 allows three failures. Apply the rules at the two
near-limit extremes as well: every near-limit failure counted as a pass, and every
near-limit pass as a failure. If either gives a different rule, the outcome is not
settled and goes to the user.

## Limits

- One point per cell measures near the middle only, and the centre may not be the worst
  place.
- The inverter and clock buffer have two events each, so they get 20 points per region.
  The rate is a whole-model figure, not a per-cell-type one.
- Comparisons are with saved rows. Near-limit points bound the row-to-raw effect.
