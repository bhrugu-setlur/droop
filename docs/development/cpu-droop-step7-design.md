# CPU droop step 7: the ground side (design, November 16, 2026)

Status: approved (November 16: "go"). Both frozen checks PASSED on November 16 (the user
approved both runs: "Run both"): the ground tables' held-out check, 108 of 108
([result](../benchmarks/results/2026-11-16-cpu-droop-step7-ground-tables/result.md)), and the
block with its ground grid ([result](../benchmarks/results/2026-11-16-cpu-droop-step7-block/result.md)).
Estimate 5 ran on November 17: worst dip 6.87 mV, worst bounce 14.56 mV, worst squeeze 15.47 mV
([result](../benchmarks/results/2026-11-17-cpu-droop-estimate-5/result.md)).

## Goal

Droop so far models only the supply rail (VDD) dipping. The ground rail (VSS) also rises when
cells dump current into it, and each cell works on the difference between its two rails. Step 7
adds the ground grid and ground currents, reports the ground bounce and the combined squeeze
(VDD dip plus VSS rise at each cell, at the same moment), and checks the result against
transistor-level ngspice on step 6's block. It also gives `clkinv_8` transistor-level currents on
both rails, which closes the rough-current question
([rough-current check](../benchmarks/results/2026-11-16-cpu-droop-rough-x2/result.md)).

## What we have

- The layout has a VSS grid (the `VSS` special net, joining every cell's VGND and VNB pins) laid
  out like VDD. OpenROAD can write it the same way (`write_pg_spice -net VSS`).
- The solver handles it unchanged. A grid whose supply points are held at 0 V, with each cell's
  ground current entered as drawn current, falls below 0 V by exactly the bounce, because the
  grid is linear. So the ground run's "droop" is the bounce. Its per-node trace option
  (`CPU_DROOP_TRACE_NODES`, built for step 6) gives the time-aligned squeeze.
- The cell decks of `tools/cell_char` already have their own ground source (`V_VGND`, with VNB
  tied to it), so the ground current is one more saved vector from the same runs. The flip-flop
  preparation already handles flip-flops without a reset, such as `edfxtp_1`.
- The accepted model gives VDD current only. Its cells therefore need ground curves from
  `cell_char`. Estimate 4 uses 66 accepted-model event classes (`edfxtp_1` 30, `mux2_2` 24,
  `nand2_1` 8, `inv_1` 2, `clkbuf_16` 2) and 36 table classes. With `clkinv_8`'s 2 classes, that
  is 104 classes.

## Steps

1. **Ground grid.** Extract again with the VSS lines added, into a new folder. Every file the
   November 10 extraction wrote must come out identical (otherwise stop and report). The VSS
   grid gets the same stand-in node capacitance as VDD: each cell's pin capacitance, at its
   ground node.
2. **Ground curves.** `cell_char` saves both supply currents and builds two table sets from the
   same runs: VDD (the 36 existing classes plus `clkinv_8`) and VSS (all 104 classes). Same
   deck rules, grids, interpolation, 0.25 ps storage and limits as step 5. The VDD curves of the 36
   existing classes must match the tables now in use, as a tool check. About 2,100 runs at about
   10 s: roughly an hour on six cores.
3. **Rough cells.** The library's energy numbers do not say how a cell's charge splits between
   its two supply pins, and the 'half' reading Droop uses treats rising and falling outputs
   alike. So a rough event's ground pulse is its VDD triangle, at the same time. This covers
   4.6% of the charge (4.8% less `clkinv_8`).
4. **Held-out check** of both new table sets, as in step 5: two points per class drawn with a
   fixed seed away from grid points, predictions saved first, references at the normal and
   halved step, the accepted model's limits. Before the run: the frozen file, an independent
   contract check, and your approval. About 210 points, minutes to run.
5. **Estimate 5.** The whole chip as in estimate 4, twice: VDD (estimate 4 plus `clkinv_8`'s
   tables) and VSS. Reported: worst dip, worst bounce, and the squeeze. For every cell, the sum
   of its worst dip and worst bounce is an upper bound on its squeeze. For the 200 cells with
   the largest bound, the true squeeze (both rails at the same moment) comes from traces on the
   12 map edges. About 13 hours of solving in detached, saved batches.
6. **Block check (frozen).** Step 6's block and edges, now with VGND and VNB on the cut VSS grid
   (reduced exactly, like VDD) instead of ideal ground. ngspice simulates the 57 cells with both
   grids. Droop solves the two grids separately and adds them. The cells couple the two rails
   inside themselves; Droop does not, so this is the real test of solving them separately. Limits
   as step 6, applied to the dip, the bounce and the squeeze at every cell. Before the run: the
   frozen contract, an independent contract check, and your approval. Minutes to run.

## Code

All on a new branch: VSS in `extract.tcl`; a second saved current and table set in `cell_char`;
a ground events file in `step4_events` (`rail_v` 0, every event as a table or rough triangle);
dip, bounce and squeeze in `step4_report`; VSS on the cut grid in `step6_block`. No change to the
solver or the accepted model. Tests use synthetic data; none launch ngspice or Docker.

## Changes made while building (November 16)

- Ground grid: extracted into `target/cpu-droop-step7-20261116/extract` of the
  `cell-current-inputs` checkout. 4,360 ground points and 14,276 cell attachments; every file
  of the November 10 extraction came out identical apart from the SPEF's date line.
- Review r1 (independent, before any freeze): nothing blocking; signs and the VDD-only paths
  confirmed. Its fixes: events files name their table set (rail and `tables.bin` hash) and a
  swap is refused; `freeze --only` refuses unknown cells; the squeeze report says whether the
  traced cells hold the chip's worst squeeze; the block tool refuses outside cells on block
  VGND nodes and uses level 1 as its precision reference, as step 6 does.
- Calibration attempt 1 (3,432 simulations, all finished): the 36 existing classes pass every
  check on VDD. Of the 68 new classes, 53 failed the grid-density check with five points per
  axis on VDD and 51 on VSS; on VSS, two existing classes also failed (a `dfrtp_1` clock-rise
  class, 240 events; `buf_12` rising, 32 events).
- Attempt 2: 17 points per axis for the two loaded `clkbuf_16` ground classes (the accepted
  model's `clkbuf_16` events, 62% of all charge) and 17 slew points for `clkinv_8`. The 3,432
  decks that are byte for byte attempt 1's keep its results (`cell_char.run adopt`); 552 new
  decks run. Ground now passes every check (54 classes, density 0.96). On VDD, `clkinv_8`'s
  rising-input class still failed (1.18 at every point, as `mux4_2` did in step 5's follow-up 2).
- Attempt 3: 33 slew points for that class; 16 new decks, the rest adopted from attempt 2. Both
  builds pass every check (VDD: 38 classes, density 0.962; VSS: 54 classes, density 0.956). Tool
  check: the 36 existing classes' new VDD curves are bit for bit the tables in use.
- Held-out freeze (`held-out-1`, contract `7bddadcc`, seed 20261116): 108 points, two per tabled
  ground class, 216 decks. Every point is checked on VSS; VDD only on `clkinv_8`'s 4 points,
  since the 36 existing VDD classes are bit-identical to the tables in use and passed their own
  held-out checks (step 5 and follow-ups 1 and 2), and accepted-model events keep the accepted
  model on VDD. The 50 ground classes left to rough pulses are not checked. Independent contract
  check r1: ready, no P1; its one P2 (this record) and its wording points are fixed here.
- Left to rough pulses on ground (VDD unchanged), as step 5 left its tiny classes: 50 classes
  that fail the ground density check and together carry 72.4 pC, 0.23% of estimate 4's charge:
  the accepted model's `mux2_2`, `nand2_1` and `inv_1` classes (34), 13 of the 14 `edfxtp_1`
  data-pin classes and one small `edfxtp_1` clock class, and the two existing classes above.
  The ground table set lists them (`leave-out-vss.json`), and the events builder refuses any
  other event without a ground curve. The VDD table set leaves out every accepted-model class
  (`--skip-variants`): on VDD those events keep the accepted model.

- Solver: estimates 2 to 4 used a build without the trace option, so estimate 5 and the block
  use step 6's build (`cpu_droop-step6`, the same solver source since step 6). On two whole-chip
  edges of estimate 4 it gives identical results (`target/cpu-droop-step7-20261116/binary-check`).
- Ground tables' held-out check: ran once on November 17 (UTC); PASS, 108 of 108, worst 0.429
  (VSS, an `edfxtp_1` data-pin class); `clkinv_8` on VDD 0.207.
- Block: calibration on `edge-0355-rise` (`block-1`, diagnostic) agreed within 0.28 of every
  limit for the dip, bounce and squeeze; Droop's VDD traces equal step 6's. Frozen as `block-2`
  (contract `e271fd0b`) with step 6's two edges, both deciding; independent contract check r1:
  ready, no P1; its P2 (run after the held-out pass, no commit before the check) was followed.
  PASS: worst 0.277. On the falling edge the bounce is 5.26 mV (ngspice) against a 2.21 mV dip.
- Estimate 5 (November 17): ran once as planned. `bound` had been given the raw map solves, which
  record no window list, so `squeeze` refused; the bound was recomputed from the merged results
  (identical cells and node lists) and `bound` now reads a raw solve's windows. Because the worst
  bounce sits beside two rough `buf_4`s, a diagnostic reran the map edges' ground side with rough
  ground pulses removed and doubled: worst squeeze 12.3 to 18.8 mV, against 15.5 mV.

## What it will and will not show

It will show how big the ground bounce is next to the VDD dip, and the squeeze each cell feels.
On the block, it shows whether solving the two rails separately holds against transistor-level
simulation. It will not cover the package and bond wires (inductance is out of scope), the
substrate, real input waveforms, other process corners, or silicon. The grid capacitance stays a
stand-in, and the supply and ground points stay ideal.

## Simple Explanation

So far we measured only the power line sagging. The ground line also bounces up, and each part
runs on the gap between the two. We will pull the ground wiring out of the layout and record
each part's ground current in the same transistor simulations we already run. Then we redo the
whole chip for both lines, and check the result on the same 57-part patch against a full
transistor simulation. The new simulations take about an hour; the whole-chip run about 13
hours. The two checks that decide anything are frozen first and need your go-ahead.
