# CPU droop step 7: the block with its ground grid against transistor-level ngspice, PASS (November 16, 2026)

Result: **PASS** on both frozen edges; the worst share of any limit is 0.277. Design:
[cpu-droop-step7-design.md](../../../development/cpu-droop-step7-design.md), step 6 of "Steps".

## What ran

Step 6's block (the 57 cells around the chip's worst VDD dip, the same reduced VDD grid and the
same inputs) now has its cells' VGND and VNB on the VSS grid. That grid is cut 80 µm around the
block's VGND nodes (11,021 resistors, 189 ground points) and reduced exactly to those 57 nodes
plus one 0 V ground node; the reduction matches the full cut grid within 2.4e-15 V. ngspice
simulates the cells transistor by transistor with both grids attached, so the cells couple the
two rails inside themselves. Droop solves the two grids separately from its per-event curves
(the VDD curves as in step 6; the ground curves from the step 7 tables, which
[passed their held-out check](../2026-11-16-cpu-droop-step7-ground-tables/result.md)) and adds
them. Compared at every cell, each against step 6's limits:

- the VDD dip at its VPWR node,
- the VSS bounce at its VGND node,
- the squeeze, which is the dip plus the bounce at the same moment.

Frozen as `block-2`: contract `e271fd0b9e42f39ded354aa0d01b7ffbefdde98e785cd09abbbb356f77d64ce8`,
commit `e18da2d22`, edges `edge-0230-fall` and `edge-0159-rise` (step 6's two frozen edges);
both decide the outcome. Droop's predictions were saved before any reference existed; its VDD
traces are identical to step 6's frozen predictions. Independent contract check r1 found it
ready, with no P1 (`reviews/contract-check-r1.md`). Its P2 asked that the ground tables' held-out
check pass first and that nothing be committed before this check; both were done. The user
approved the run on November 16 ("Run both"). It ran once, 02:50:41 to 02:54:33 UTC on
November 17. All four decks exited 0, and their traces cover the whole deck and are finite. Every
cell output is at its expected level before the edge and at the window's end.

## Result

| Edge | Quantity | ngspice | Droop | Block | Worst part |
| --- | --- | --- | --- | --- | --- |
| `edge-0230-fall` | VDD dip | 2.214 mV at `clkload7` | 2.217 mV, same | 0.013 | 0.135 |
| | VSS bounce | 5.258 mV at `clkbuf_leaf_34_clk` | 5.278 mV, same | 0.037 | 0.072 |
| | squeeze | 6.033 mV at `clkbuf_leaf_33_clk` | 6.071 mV, same | 0.062 | 0.228 |
| `edge-0159-rise` | VDD dip | 6.791 mV at `clkbuf_6_8_0_clk` | 6.851 mV, same | 0.088 | 0.131 |
| | VSS bounce | 1.543 mV at `clkbuf_leaf_34_clk` | 1.531 mV, same | 0.079 | 0.277 |
| | squeeze | 6.952 mV at `clkbuf_6_8_0_clk` | 7.018 mV, same | 0.095 | 0.203 |

"Block" is the largest value's error as a share of its 10% limit, and "worst part" the worst
single node or cell against max(10%, 0.2 mV). Peak times agree within 2 ps (0.04 of the
50 ps limit). Level 1 agrees with level 0 within 0.02 of every limit.

On the falling clock edge the ground bounce, 5.3 mV, is more than twice the VDD dip there. The
clock buffers' outputs fall and discharge their loads into ground. The squeeze peaks at 6.0 mV,
close to the rising edge's 7.0 mV. On the rising edge the bounce adds about 0.16 mV to the worst
buffer's dip at that moment.

The calibration edge (`edge-0355-rise`, diagnostic, run before the freeze) has the same 42
clock events as `edge-0159-rise` and gave the same agreement (`calibration/`).

## What it supports

For the block around the chip's worst dip, with the same inputs and the same piece of both
grids, solving the two rails separately from per-event VDD and ground curves reproduces a
transistor-level simulation of the cells on both grids within the frozen limits, for the dip,
the bounce and the squeeze, on a rising and a falling clock edge. It does not test the 50
ground classes left to rough pulses (every ground event in these edges uses a table curve),
`clkinv_8` (not in the block), real driver waveforms (both sides use ramps), wire resistance,
the package, the rest of the chip or silicon. Both grids are cut 80 µm around the block, the
grid capacitance is a stand-in on both sides, and the ground and supply points are ideal.

## Files

`frozen/` (contract, block summary, VDD and VSS node lists and reduced grids, simulator identity,
prepare log), `edges/` (both levels' decks and ngspice logs, Droop's VDD and VSS events and solve
logs, expected outputs), `run/` (start record, exit codes, driver output, check report),
`calibration/edge-0355-rise/` (comparison and logs), `reviews/` (contract check r1, local paths
replaced), `outside-git.json` (traces, Droop's predictions, the cut grids, the whole-chip events
and tables and the solver binary, kept in `target/cpu-droop-step7-20261116` of the
`cell-current-inputs` checkout) and `sha256.json`.

## Simple Explanation

We put the 57 parts around the worst spot back on their real ground wiring and simulated them
transistor by transistor, then compared that with Droop's fast method. They agreed on the
power dip, the ground bounce and the two together, on both clock edges, within the limits set
in advance. On the falling edge the ground line bounces up 5.3 mV, more than twice the power
dip, so the ground side matters.
