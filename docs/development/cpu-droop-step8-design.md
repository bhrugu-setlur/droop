# CPU droop step 8: the worst squeeze against transistor-level ngspice (design, November 25, 2026)

Status: approved (November 25: "build out the rest. full send", which also approves the frozen runs
once the council's contract check finds nothing blocking). Both frozen checks PASSED: the hot-spot
tables' held-out check, 8 of 8 (worst 0.187), and the block on all three edges (worst 0.258; at the
worst squeeze the bounce at `place2595` is 11.25 mV in ngspice and 11.40 mV in Droop). Result:
[2026-11-25-cpu-droop-step8](../benchmarks/results/2026-11-25-cpu-droop-step8/result.md). Frozen
check 3 (November 26, the edge where estimate 6 puts the worst squeeze) PASSED too, worst 0.684:
the bounce at `place2595` is 16.22 mV in ngspice and 15.40 mV in Droop
([result](../benchmarks/results/2026-11-26-cpu-droop-step8-check-3/result.md)).

## Goal

[Estimate 5](../benchmarks/results/2026-11-17-cpu-droop-estimate-5/result.md) put the chip's worst
squeeze (VDD dip plus VSS bounce at the same moment) at `place2595`, a `buf_12` at (465.1, 728.9)
µm: 15.47 mV on `edge-0253-rise`, almost all of it ground bounce. Step 7's block check covered the
57 cells around the worst VDD dip, not this spot. About 3.2 mV of the bounce there comes from two
neighbouring `buf_4`s (`place2585`, `place2589`, within 6 µm) that still use rough pulses on both
rails. Step 8 checks Droop's method at this spot against a transistor-level simulation of the
cells around it, rough pulses included, with step 7's tools and limits.

The first plan was to check the rough pulses as they are. The calibration edge showed they fail
at node level (below), so, as in step 6, the block's rough classes got transistor-level tables
before the freeze, and the rough ground rule was corrected for the rest of the chip. If the frozen
check fails, the result says by how much, and ngspice's number replaces Droop's for this spot in
the final report. Every edge with the deciding activity is identical inside the block, so a fix
after the run would be a diagnostic, not a new check.

## Block

- Cells: every active cell whose VPWR attaches to a grid node within 25 µm (in x and y) of
  `place2595`'s VPWR node, as step 6 picked its block: 28 cells (10 `dfrtp_1`, 10 `mux2_2`,
  3 `buf_4`, 3 `clkbuf_16`, 1 `buf_12`, 1 `clkbuf_1`). Every netlist is already pinned in
  `fixtures/cell-char/sources.json`. At 40 µm the block would hold 78 cells and four cell types
  (`a22oi_1`, `a222oi_1`, `a22o_1`, `mux2_4`) with no pinned netlist.
- Grids: both cut 80 µm around the block's nodes and reduced exactly to them, as in step 7. Cells
  outside the block are left out on both sides, so the block's numbers are smaller than the
  whole-chip ones. This checks the method at the spot, not the 15.47 mV itself.
- Events: estimate 5's (accepted model, step 5 and 7 tables, rough pulses), the same solver
  build (`cpu_droop-step6`) and tables.

## Edges

The block sees 12 distinct activity patterns over the 444 edges (event lists compared exactly).

- Calibration (diagnostic, before the freeze): `edge-0261-rise`, a pattern no other edge has.
  `place2595`'s output rises and one `mux2_2` switches; the `buf_4`s do not. It checks the decks
  (the first block with `dfrtp_1` and `mux2_2`), the expected outputs and the agreement on the
  clock cells without showing the deciding edge's activity.
- Frozen, all deciding:
  - `edge-0253-rise`: the worst squeeze. `place2595` drives its 400 fF net low while both
    `buf_4`s' outputs rise (rough on both rails in estimate 5, tabled now). The same pattern as
    `edge-0059`, `0125`, `0197`, `0311` and `0397`.
  - `edge-0245-rise`: `place2595`'s output rises (a rough ground pulse in estimate 5, tabled
    now). The same pattern as ten other rising edges. It is nearly the calibration edge (see
    "Council contract check" below), so it is not new evidence.
  - `edge-0230-fall`: the falling clock edge. All 221 falling edges are identical in the block.

## Comparison and pass rules

Step 7's, unchanged: at every cell, the VDD dip at its VPWR node, the VSS bounce at its VGND node
and the squeeze, each with the block's largest value within 10% of ngspice's (and at the same node
or within 10% at ngspice's worst node), every node within max(10%, 0.2 mV), and the time of the
largest value within 50 ps. ngspice at levels 0 and 1 (`step6_block.BLOCK_LEVELS`); level 1 must
agree with level 0 within a tenth of every limit. An edge is invalid if ngspice fails, its trace
does not cover the deck, or a cell output is not at its expected level before the edge and at the
window's end. PASS if every edge is valid and passes, FAIL if any valid edge fails, otherwise
INVALID. Droop's predictions are saved before any reference exists. The frozen run starts once,
from the contract's clean commit; it is not resumed or rerun.

## Process

Prepare and calibrate (`step6_block prepare --center 465.06,728.96 --half 25 --ground ...`), then
freeze the three edges, then an independent contract check by the council (Claude Opus, GPT Sol
and Claude Fable, read-only), then the run (minutes), the check and the evidence. Data folder:
`target/cpu-droop-step8-20261125` of the `cell-current-inputs` checkout. The calibration led to
two tool changes and new tables (below).

## Changes made while building (November 25)

- Calibration 1 (`block-1`, `edge-0261-rise`, estimate 5's events): the VDD dip agreed (worst
  0.21 of a limit), the bounce did not. At `place2595`'s VGND Droop gave 5.29 mV against
  ngspice's 0.96 mV. Its output rises there, and its ground side was a rough pulse (the `buf_12`
  rising class is left out on VSS), a copy of the supply triangle. A rising output's supply
  triangle includes the C*V its load keeps, which never reaches ground.
- Rough ground rule (`pulses.ground_parts`): each output's supply triangle moves by its load's
  charge, less C*V for a rising output and more for a falling one (charge conservation over the
  event), keeping its sign as the supply triangles do. Checked against the 54 tabled ground
  classes: for the 4 whose tables have a load, the rough ground charge goes from 0.07 to 3.4 times
  the table's to 0.88 to 1.7 times; the 50 unloaded classes do not change (the library's energies
  put them anywhere from -20 to 5.5 times the table, 15 with the wrong sign). The VDD events file
  is byte for byte estimate 5's.
- Calibration 2 (`block-2`, the new rule, the same ngspice traces since the decks are identical):
  the block's largest bounce agrees (1.588 against 1.613 mV), but at `place2595` Droop gives
  0.235 against 0.964 mV (3.6 times the node limit). A rough triangle cannot carry a two-stage
  buffer's internal node emptying into ground.
- So the block's rough classes get transistor-level tables first, as step 6 did: `buf_4` with
  input A rising (both rails) and `buf_12` with input A rising (ground; its VDD table exists),
  over 0.8 to 1.25 times this block's slew and load (`hotspot-tally.json`), 5 by 5 points, step 5's
  deck rules and checks (`tables-1`; `buf_12` is left out of the VDD build). Both builds pass
  every check (grid density worst 0.71 on VDD, 0.62 on VSS). Against these tables (class medians,
  `buf_12` then `buf_4`) the old rough ground charge was 17 and 23 times too large and the new
  rule's 0.71 and 0.68 times (lowest point 0.62): for a rising output it leans low, the unsafe
  direction for bounce. VDD minus ground for `buf_4` is C*V within 1.7%.
- Merged table sets: VDD 39 classes, VSS 56; every earlier class is bit for bit the one in use
  (`same-curves`), and the sets keep their left-out classes (`merge-tables` now carries them, so a
  `buf_12` rising event outside the new grid still gets a rough ground pulse). New events
  (`events-8`): 239 `buf_4` rising events use the tables on both rails and 17 more `buf_12` rising
  events on ground; 66 VDD and 211 VSS windows change.
- Calibration 3 (`block-3`'s `edge-0261-rise`, against `block-1`'s traces; decks identical):
  every ratio at most 0.245. The three frozen edges now have no rough event on either rail.

## Frozen checks

Both approved by "full send" once the council's contract check finds nothing blocking. Nothing is
committed between the freeze and the checks.

1. The new tables' held-out check (`held-out-1`), as in steps 5 and 7: four points per class
   drawn with seed 20261125 away from the grid points (`buf_4` on both rails, `buf_12` on VSS),
   predictions saved first, references at levels 0 and 1, the accepted model's limits.
2. The block (`block-3`): `edge-0253-rise`, `edge-0245-rise` and `edge-0230-fall`, with the rules
   above. It runs after the held-out check passes; if that fails, the block is not run.

Estimate 6 then solves the whole chip again on both rails with `events-8` and the merged tables,
as estimate 5 did.

Contracts: held-out `534432ec81095f5c6c9ddf0be0aeea8dc7e9493af52a6e8b19f664e8fa484332`, block
`61a382edbcc028892e69c47f3205ad3f8142c43ac73d21a449b39d2676200c6a`, both at tool commit
`f9acec451`.

## Council contract check (November 25, before either run)

Claude Opus, GPT Sol and Claude Fable, each read-only and independent: no blocker. Held-out check
ready (9/10 from each), the block ready once the held-out check passes (8/10 from each). Their
points, recorded before the runs:

- `edge-0245-rise` repeats the calibration edge (all three). Its 15 events on each rail are the
  calibration's 16 less one `mux2_2` select change 6.7 ns after the edge; the decks differ only in
  that input and the idle level of the two `buf_4` inputs. Its deciding event, `place2595` rising,
  is the one calibration 2 missed and calibration 3 then matched (0.245). So it stays frozen and
  can still fail, but it is not counted as new evidence. No unseen edge exists where `place2595`
  rises. New evidence: `edge-0253-rise` (Droop's prediction: 11.40 mV bounce at `place2595`) and
  `edge-0230-fall`. The only independent check of `buf_12`'s rising ground side is the held-out
  points.
- Run both from the clean `.worktrees/cpu-droop` checkout at `f9acec451`, held-out first and the
  block only if it passes, and commit nothing there until both checks are written. The held-out
  tools record the commit but do not enforce it; the result confirms it from the run records.
- Check that every reference trace is finite with increasing time before accepting a PASS (the
  block check tests only the trace's end points).
- What a PASS covers. The tables span 0.73 to 1.375 times the block's slew and load (the tool
  widens the tally's range by 1.1), and the held-out points come from that box; they do not
  validate `buf_4` or `buf_12` rising across the chip (239 and 17 events use them; 1,903 `buf_4`
  rising events stay rough). No frozen edge has a rough event, so neither check tests the new rough
  ground rule; its evidence is the charge comparison and calibration 2, where it still missed
  `place2595` by 3.6 times the node limit. No `mux2_2` and no flip-flop output switches on a frozen
  edge. The held-out check has 8 points.
- Nits kept as they are: the block decks' title says step 7 (frozen); `hotspot-tally.json` is
  hand-made (it sets only ranges and order, and the plan fingerprints it); the merged VDD set lists
  `buf_12` rising as left out while tabling it (the VDD path ignores the list); about 70,000 of the
  193,000 rough ground triangles are negative, as about 74,000 were in estimate 5.

## Frozen check 3: edge 237 (November 26)

Estimate 6 moved the worst squeeze to the other group of edges where `place2595` drives its net
low (`edge-0083`, `0155`, `0237`, `0355`): 15.65 mV traced, 15.40 mV of it ground bounce. On those
edges the two `buf_4` neighbours' outputs fall (input A falls at 1.51 ns with a 141 ps slew), so
the new rising-output tables do not apply and their pulses are rough on both rails. The corrected
ground rule now carries their load's charge into ground (0.33 and 0.35 pC, against 0.017 pC as a
copy of the VDD triangle in estimate 5), which is what raised this group from 11.76 to 15.65 mV.
Against step 7's tables, the rule's ground charge for loaded falling outputs is 1.03 to 1.17 times
the table's, but no frozen check has tested it.

So the block runs once more, on `edge-0237-rise` (`block-4`): the same 28 cells, cut grids, tools,
levels, limits and rules as `block-3`, Droop's events from estimate 6 (`events-8`), its prediction
saved before any reference (block bounce 15.40 mV at `place2595`). This activity has not been
simulated before (`block-1` ran `edge-0261-rise`; `block-3` ran `0253`, `0245` and `0230`), so it is
a fresh check of the rough falling-output pulses at the spot that sets the chip's worst squeeze.
Approved by "full send" once the council's contract check finds nothing blocking. If it fails,
the final report gives ngspice's block value beside Droop's.

Council contract check (November 26, before the run; contract
`54217bb68052d350a3d0f71d88982477acffe0b437886ec188f89444dca8435f`, tool commit `d6897b7ed`): ready,
no blocker (Claude Opus 9/10, GPT Sol 8/10, Claude Fable 8/10). Their points, recorded before the
run: the decks differ from `block-3`'s `edge-0253-rise` only in the inputs of `place2585` and
`place2589`, so the new evidence is those two rough falling `buf_4` pulses (one class, one slew of
141 ps, loads of 172 and 186 fF); the 10% limit at `place2595` tolerates an error of roughly a
quarter to a third in their contribution, so a PASS means the total there is right within the
limits, not that the rough rule is accurate across the chip; `edge-0269-rise` belongs to the same
group (five edges); the reference traces must be finite with increasing time before a PASS is
accepted; the step 6 and 7 folders named `edge-0237-rise` belong to the other block (around the
worst dip) and hold none of these cells. Run once from the frozen checkout; nothing is committed
there until the check report exists.

## Reading the step 8 result

The [result](../benchmarks/results/2026-11-25-cpu-droop-step8/result.md) is kept as first
committed. After the council's code review, two of its sentences read more precisely as: the rough
rule's 0.07 to 3.4 times becoming 0.88 to 1.7 times concerns the 4 of step 7's 54 ground classes
whose tables have a load (the 50 unloaded ones do not change and stay between -20 and 5.5 times
the table, 15 with the wrong sign); and against the new tables the old rule's 17 and 23 times and
the new rule's "about 0.7 times" are class medians (`buf_12`, `buf_4`: 0.71 and 0.68, lowest
point 0.62), so the new rule leans low for rising outputs. No number from the checks changes.

## What it will and will not show

It will show whether Droop's per-event curves (the accepted model and transistor-level tables,
now including `buf_4` and `buf_12`'s rising ground side) reproduce a transistor-level simulation of
the cells around the worst squeeze, on both grids, for the dip, the bounce and the squeeze. The
held-out check shows whether the new tables interpolate within the accepted limits. It will not test cells outside the block, the package, real input
waveforms, other corners or silicon, and the grid capacitance stays a stand-in.

## Simple Explanation

The chip's worst spot is a big buffer where the ground wire bounces about 15 mV. Part of that
came from two small neighbours whose currents were rough guesses. A practice run on a different
clock edge showed the rough guesses for the ground wire were badly off, so we fixed the guessing
rule for the whole chip and measured those three parts' currents properly. Then we simulate the 28
parts around the spot transistor by transistor and compare with Droop on three clock edges, with
the same limits as before, after the rules are frozen.
