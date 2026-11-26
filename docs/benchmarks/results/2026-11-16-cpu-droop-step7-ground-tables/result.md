# CPU droop step 7: ground-current tables and their held-out check, PASS (November 16, 2026)

Result: **PASS**, 108 of 108 held-out points, none invalid; the worst point used 0.429 of an
allowance. Design: [cpu-droop-step7-design.md](../../../development/cpu-droop-step7-design.md),
step 2 to 4 and "Changes made while building".

## What was made

The cell decks of `tools/cell_char` now also save the ground current (the 0 V source that holds
VGND, which also carries VNB's current). One calibration plan of 104 event classes was simulated
and built twice, once per rail:

- VSS (ground) table set: 54 classes. These are the 36 existing table classes less two, the
  accepted model's two `clkbuf_16` classes and 16 `edfxtp_1` classes (variant "accepted
  range", since the accepted model has no ground current), and `clkinv_8`'s two classes.
- VDD table set: 38 classes, the 36 existing classes and `clkinv_8`'s two. Accepted-model
  classes are left out (`--skip-variants`); on VDD those events keep the accepted model.
- 50 ground classes are left to rough pulses (`inputs/leave-out-vss.json`): they failed the
  calibration's grid-density check with five points per axis and together carry 72.4 pC, 0.23%
  of estimate 4's charge. They are the accepted model's `mux2_2`, `nand2_1` and `inv_1`
  classes, 13 `edfxtp_1` data-pin classes and one small clock class, and two small existing
  classes (a `dfrtp_1` clock-rise class and `buf_12` rising).

Calibration took three attempts, all on the calibration side:

| Attempt | Change | Simulations |
| --- | --- | --- |
| 1 | five points per axis (the reused classes keep their earlier axes) | 3,432 |
| 2 | 17 × 17 points for the two loaded `clkbuf_16` ground classes, 17 slew points for `clkinv_8` | 552 new, 3,432 adopted |
| 3 | 33 slew points for `clkinv_8`'s rising class (VDD density 1.18 at 17) | 16 new, 3,984 adopted |

`adopt` copies the results of decks that are byte for byte an earlier attempt's. The final
builds pass every check: VDD precision 0.0003, storage 0.032, density 0.962; VSS 0.0003, 0.037,
0.956.

Tool check: the 36 existing classes' VDD curves from these simulations are bit for bit the tables
estimate 4 used (`calibration/toolcheck-same-curves.json`, largest difference 0). The new decks
differ from the old only in the saved-vector line.

## Held-out check

Frozen as `held-out-1` (contract `7bddadcca49c6a79595333cca5726c2eb553625878634fdbd41989386ffc3561`,
seed 20261116, tool commit `68c33a601`). There are two points per tabled ground class, 108
points in all, at levels 0 and 1, making 216 decks. Every point is checked on VSS. VDD is checked
only on `clkinv_8`'s four points: the 36 existing VDD classes passed their own held-out checks
(step 5 and follow-ups 1 and 2) and are unchanged. Independent contract check r1 found it ready,
with no P1 (`reviews/contract-check-r1.md`); its one P2 was a missing line in the design note,
added before the run. The user approved the run on November 16 ("Run both").

It ran once, 02:40:34 to 02:49:22 UTC on November 17, from the clean tree at `e18da2d22` (no
tool change since the freeze). All 216 decks finished; `check` wrote `held-out/check-report.json`.

| Rail | Cells | Points | Worst share of an allowance |
| --- | --- | --- | --- |
| VSS | `edfxtp_1` (accepted range) | 32 | 0.429 (integrated current; a `D` rise class) |
| VSS | `inv_6` | 4 | 0.238 |
| VSS | `clkinv_8` | 4 | 0.222 |
| VSS | `mux4_2` | 16 | 0.215 |
| VSS | `dfrtp_1` | 22 | 0.183 |
| VSS | `clkbuf_16` (accepted range) | 4 | 0.093 |
| VSS | others (`inv_16`, `clkinv_16`, `buf_12`, `clkbuf_8`, `clkbuf_1`, `bufinv_16`, unloaded `clkbuf_16`) | 26 | 0.168 or less |
| VDD | `clkinv_8` | 4 | 0.207 |

Level 1 agrees with level 0 within 0.0003 of every allowance at every point.

## What it supports

At this CPU's slews and loads, the ground-current tables reproduce the cell tool's own
transistor-level simulation within the accepted model's limits, and so do `clkinv_8`'s new
supply-current tables. The check compares the tool with itself: it cannot catch an error shared
by the tables and the references, such as a wrong deck rule (the tool check against the accepted
model in step 5 covers the VDD side of that). The 50 left-out ground classes stay rough and are
not validated. The accepted model's VDD curves are unchanged; for its events the ground curves
come from these tables, not from the accepted model.

## Files

`inputs/` (the model tally, grids 2 and 3, the leave-out list), `calibration/` (attempt 3's
plan, both build reports and table indexes, attempts 1 and 2 in summary, the tool check, the
simulator identity), `held-out/` (contract, run records, check report, every deck with its log
and status), `reviews/` (contract check r1, local paths replaced), `outside-git.json` (the
simulation folders, tables, predictions and other large files kept in
`target/cpu-droop-step7-20261116` of the `cell-current-inputs` checkout, fingerprinted) and
`sha256.json`.

## Simple Explanation

Each part now also has a measured curve for the current it sends into the ground line, made
from the same transistor simulations as before. We tested those curves on 108 new cases, frozen
in advance and checked by someone else first. All 108 passed, the worst at well under half of
what is allowed. The old supply-side curves came out exactly the same as before.
