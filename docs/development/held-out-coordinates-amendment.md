# Amendment: fresh held-out coordinates (October 21, 2026)

Status: approved by the user on October 21, 2026, with the recommended 1/12
and 11/12 coordinates. It changes a public part of the five-cell design. It
authorizes no native run; the run still needs its own contract and approval.

## Reason

The original held-out set (four conditions per event at one quarter and three
quarters of each cell's legal slew and load range, `events.rs` `axis_values`)
is consumed. Two attempts generated 47 of its references and eight solver
comparisons. The proposed reference-precision rule in
[acceptance-scaled-precision-plan.md](acceptance-scaled-precision-plan.md) was
chosen after seeing those results, so a rerun on the same conditions would be
exploratory only. A fresh acceptance claim needs conditions whose references
have never been generated.

## Proposed coordinates

Keep the design's shape: 84 events, two slews by two loads, 336 conditions,
each at the center of a calibration grid cell so it tests interpolation only.
Calibration uses uniform sixths of each range. The six cell centers are 1/12,
3/12, 5/12, 7/12, 9/12 and 11/12; 3/12 and 9/12 are the consumed quarter points.

Selected: 1/12 and 11/12 of each axis, the outer cells. They sit exactly as
far from their nearest calibration points (1/12 of the range) as the old
points did, and no earlier run has tested them. For the shared slew range
(10 ps to 1.5 ns) that is about 134.2 ps and 1,375.8 ps. Loads follow each
cell's own legal range. The central cells (5/12 and 7/12) were the
unselected alternative.

The choice is made now, before any reference at these points exists, and is
not tuned to calibration or held-out results.

## What stays fixed

- Events, cells, physical inputs, windows, control recipes, solver settings
  and the candidate54 model (`38737f18`) are unchanged.
- Model accuracy allowances in `compare_curves` are unchanged.
- Predictions for all 336 new conditions are generated from the frozen model
  and saved, with an ordered hash index, before any new held-out reference.
- The reference-precision rule is frozen in the new contract before the run.
- The consumed quarter-point attempts, their labels, markers, predictions and
  evidence stay untouched and are cited as exploratory exposure.

## Implementation outline

1. A distinct held-out set identity (the quarter-point set keeps working for
   the consumed records), new case kinds or a set selector, matching
   inventories, decks and evidence naming. Default tests stay synthetic.
2. Save the new predictions and their index; independent check that they
   precede any reference.
3. The new reference policy and precision route, the new contract, run label
   and resources, an independent contract checkpoint, then exact-run approval.
