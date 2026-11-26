# Refined grid: sizing (November 3, 2026)

Status: sizing only. No simulator ran and nothing is decided. The
[closer-load pilot](uneven-grid-closer-load-pilot-results.md) gave rule 1, which
recommends sizing a model with the closer slews and loads. The user chose to size it.

## The grid the pilot supports

The pilot predicted points from anchors half as far apart as today's nodes, on both log
axes, in the fast-slew cells (10 to 320 ps), and its rate was 0.102%. The matching grid:

- Slews: add the midpoint `a sqrt(2)` of each of the five factor-2 slew cells, so the
  fast slews are `sqrt(2)` apart: 16 slews instead of 11.
- Loads: add the geometric midpoint of every load cell: 23 loads instead of 12 (inverter,
  NAND2, flip-flop), 25 instead of 13 (MUX2), 29 instead of 15 (clock buffer).

The closer-load pilot's anchors then sit exactly at the centres of the new grid's fast
cells, and the closer-slew pilot's at the middle of their slew span on load nodes, so
the rebuilt model can be checked there with no new simulation. The interior probe's
points become nodes. Its policy says its rows never enter a model, so those nodes are
simulated again rather than reused.

## Options

| | A: closer slews and loads | B: loads only for inverter, NAND2, MUX2 | C: closer slews only |
| --- | --- | --- | --- |
| Conditions | 31,872 | 22,976 | 16,608 |
| New conditions | 20,454 | 11,558 | 5,190 |
| New simulations | about 62,500 | about 35,300 | about 15,600 |
| Run time | about 3 to 3.6 days | about 1.7 to 2 days | about 18 to 21 h |
| New disk use | about 21 GiB | about 12 GiB | about 1 GiB |
| Tested by a pilot | yes, at the fast cells | in part | no: 0.349% |

New simulations are three per new condition plus control decks for each new load,
about 1,100 for A and 600 for B; today's 11,418 rows are kept. Run time uses 4.07 to
4.95 s per simulation, the pilots' rate and the October calibration's (35,448 in 48.7 h).
Disk is mostly control raws at the pilots' 14 to 15 MiB each, plus records. The model
file grows from 904 MB to about 2.5 GB for A.

B rests on a description, not a test. In the pilot, closer loads left the flip-flop's
and clock buffer's worst checks unchanged (median ratio 1.00), and every flip-flop
failure cleared with closer slews alone. But that is 46 and 7 targets, and the flip-flop
holds 48 of the 84 events, so a miss there weighs most. C is what the closer-slew pilot
measured, and it was not enough.

## Storage

A needs a launch floor of about 37 to 43 GiB: 21 GiB for the run, the 8 GiB guard, 4 to
10 GiB for other activity on the shared disk (about 6 GB over the October run's 48 h,
but 12 GB over the probe's 8 h) and 4 GiB of margin. About 26 GiB is free. Two sources
could cover it, each with the user's approval:

- the closer-load pilot's kept raws, 16.25 GiB, once its rows serve as the model check
  (its rows stay);
- stale input snapshots, up to about 11 GiB (747 now, some pinned as evidence), with the
  reviewed cleanup helper of October 24.

The October calibration's 18 GB of control raws stay: it is the current accepted
calibration.

## Work, in order

1. A plan with the grid, the run and the model checks, fixed before any simulation.
2. Code: the refined grid and its input manifest, a calibration route that runs only
   the new nodes and keeps the existing rows, assembly over both with fills for invalid
   nodes, and tests. Code review.
3. The run, as `Interactive` on AC power with the lid open for its whole length, then
   failed-point reruns as before (about 1 h).
4. Calibration-only checks of the rebuilt model: the closer-load pilot's 591 rows at the
   new fast cells' centres, and the closer-slew pilot's 579 on load nodes. Slow-slew
   cells (320 to 1,500 ps) stay unmeasured; a small probe there, a few hours, is advisable.
5. A fresh held-out set (about 336 conditions, about 6 h), after the model is frozen,
   with the independent contract check and the user's approval of the exact run.

## Held-out separation

No new node may coincide with a consumed held-out condition. The new fast slews are the
interior probe's slews, which a test already keeps away from every consumed held-out
slew. The new load midpoints at today's node slews are not covered by any test yet, so
the new grid needs one.

Exact counts in the [plan](uneven-grid-refined-plan.md) supersede these estimates: the
new nodes need 2,292 control decks, not about 1,100, so A keeps about 39 GiB and needs a
63 GiB launch floor.

## Recommendation

A. It is what the pilot measured in every cell type. B saves about 1.5 days of run time
but extrapolates from 7 to 46 targets per cell type, and a held-out failure costs more:
a consumed set and another long run.
