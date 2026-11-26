# CPU droop step 8, frozen check 3: the worst squeeze's edge, PASS (November 26, 2026)

Result: **PASS**, worst 0.684 of a limit. Design: "Frozen check 3: edge 237" in
[cpu-droop-step8-design.md](../../../development/cpu-droop-step8-design.md).

## What ran

Estimate 6 put the chip's highest traced squeeze at `place2595` on the group of edges where both
neighbouring `buf_4`s (`place2585`, `place2589`) have falling outputs. Those two events have no
transistor-level table, so they are rough pulses on both rails, and the corrected ground rule
carries their load's charge into ground. Step 8's first block check covered the other group
(`edge-0253-rise`, where the `buf_4` outputs rise and are tabled). This check runs step 8's block
(the same 28 cells, cut grids, tools, levels, limits and rules) on `edge-0237-rise`, whose decks
differ from `edge-0253-rise`'s only in those two cells' inputs.

Frozen as `block-4`: contract `54217bb68052d350a3d0f71d88982477acffe0b437886ec188f89444dca8435f`,
tool commit `d6897b7ed`. Droop's prediction (estimate 6's events filtered to the block) was saved
before any reference existed. The council found it ready with no blocker (Claude Opus 9/10, GPT
Sol 8/10, Claude Fable 8/10; `reviews/council-contract-check.md`). Approved by "full send"
(November 25). It ran once, 14:56 UTC on November 26, from the clean frozen checkout; both decks
exited 0, both traces cover the deck and are finite with increasing time, every cell output is at
its expected level, and the run and check records name `d6897b7ed` with clean tracked files.

## Result

| Quantity | ngspice | Droop | Block | Worst part |
| --- | --- | --- | --- | --- |
| VDD dip | 5.385 mV | 5.424 mV, same node | 0.073 | 0.397 |
| VSS bounce | 16.223 mV at `place2595` | 15.404 mV, same node | 0.505 | 0.684 (at `place2589`) |
| squeeze | 16.404 mV at `place2595` | 15.645 mV, same cell | 0.462 | 0.629 (`place2589`) |

Peak times agree within 4 ps (0.08 of the 50 ps limit); level 1 agrees with level 0 within 0.02 of
every limit.

## What it supports

At the spot and on the edge that set estimate 6's highest traced squeeze, Droop's separate rail
solves, with the two rough falling-output `buf_4` pulses, reproduce a transistor-level simulation of
the 28 cells within the frozen limits. Droop is lower than ngspice there: 0.82 mV (5%) on the bounce
and 0.76 mV on the squeeze, so the rough pulses lean low at this spot. The PASS covers the total at
the spot, not the rough rule in general: the limit tolerates an error of roughly a quarter to a
third in the two pulses' contribution, and only one class at one slew and two similar loads is
tested. It does not test cells outside the block, the package, real input waveforms, other
corners or silicon.

## Files

`frozen/` (contract, block summary, reduced grids, node lists, simulator identity, prepare log),
`edge/edge-0237-rise/` (both levels' decks and ngspice logs, Droop's events and solve logs, expected
outputs), `run/` (start record, exit codes, check report, driver output), `reviews/`, `tools/` (the
run script, local paths replaced), `outside-git.json` (traces, predictions and cut grids, kept in
`target/cpu-droop-step8-20261125` of the `cell-current-inputs` checkout) and `sha256.json`.

## Simple Explanation

The newest whole-chip run moved the worst spot to a clock edge where two small neighbouring buffers
switch the other way, with currents that are still rough guesses. We simulated the 28 parts around
that spot transistor by transistor on that edge, with the rules fixed in advance. They agree within
the limits: the ground bounces 16.2 mV in the full simulation and 15.4 mV in Droop.
