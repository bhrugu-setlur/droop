# CPU droop step 8: the worst squeeze against transistor-level ngspice, PASS (November 25, 2026)

Result: **PASS** on both frozen checks. The new tables' held-out check passed 8 of 8 (worst 0.187
of a limit), and the block around the chip's worst squeeze passed on all three frozen edges (worst
0.258). Design and every change made while building:
[cpu-droop-step8-design.md](../../../development/cpu-droop-step8-design.md).

## What ran

[Estimate 5](../2026-11-17-cpu-droop-estimate-5/result.md) put the chip's worst squeeze (VDD dip
plus VSS bounce at the same moment) at `place2595`, a `buf_12`, about a fifth of it from two
neighbouring `buf_4`s with rough current pulses. Step 8 took the 28 cells whose VPWR attaches
within 25 µm of `place2595`, both grids cut 80 µm around them and reduced exactly, and compared
Droop's per-event curves with ngspice simulating the cells transistor by transistor, with step 7's
tools and limits.

The calibration edge (`edge-0261-rise`, diagnostic) changed the plan before the freeze:

| Calibration | Droop's ground side | Bounce at `place2595`: ngspice / Droop | Worst share of a limit |
| --- | --- | --- | --- |
| 1 | estimate 5 (rough ground pulse = copy of the VDD triangle) | 0.96 / 5.29 mV | 22.8 |
| 2 | rough ground pulse moved by the load's charge (new rule) | 0.96 / 0.24 mV | 3.6 |
| 3 | transistor-level tables for the block's rough classes | (all within limits) | 0.245 |

- The rough ground rule now conserves charge: a rising output's load keeps the C*V the supply gave
  it, and a falling one empties C*V into ground. Against step 7's 54 ground tables the rough ground
  charge of loaded classes went from 0.07 to 3.4 times the table's to 0.88 to 1.7 times
  (`calibration/rough-ground-rule-vs-step7-tables.json`). VDD events are unchanged byte for byte.
- A rough triangle still could not carry a two-stage buffer's internal node emptying into ground,
  so the block's rough classes got transistor-level tables before the freeze, as step 6 did:
  `buf_4` with input A rising (both rails) and `buf_12` with input A rising (ground; its VDD table
  exists). The grids span 0.73 to 1.375 times the block's slew and load, 5 by 5 points; both builds
  pass every check (grid density 0.71 and 0.62 of the limit). Against them, the old rough ground
  charge was 17 to 23 times too large and the new rule's about 0.7 times
  (`calibration/rough-ground-rule-vs-step8-tables.json`).
- The merged table sets keep every earlier class bit for bit (`tables/same-curves-*.json`).

Both checks were frozen at tool commit `f9acec451`: held-out contract
`534432ec81095f5c6c9ddf0be0aeea8dc7e9493af52a6e8b19f664e8fa484332`, block contract
`61a382edbcc028892e69c47f3205ad3f8142c43ac73d21a449b39d2676200c6a`. Predictions were saved before
any reference existed. The council (Claude Opus, GPT Sol, Claude Fable, each read-only) found no
blocker: held-out ready, 9/10 from each; block ready after the held-out pass, 8/10 from each
(`reviews/council-contract-check.md`). The user approved both runs ("full send", November 25). The
held-out decks ran once from 00:25:38 UTC on November 26, the block's six decks from 00:26:43 to
00:27:29 UTC, both from the clean frozen checkout; every run and check record names `f9acec451`
with clean tracked files. All decks exited 0. Every block trace covers the deck, is finite and has
increasing time, and every cell output is at its expected level before the edge and at the end.

## Result

Held-out check (`held-out/check-report.json`): 8 points, 4 per class, seed 20261125, references at
levels 0 and 1, the accepted model's limits.

| Class | Rails checked | Points | Worst share of a limit |
| --- | --- | --- | --- |
| `buf_12`, input A rising | VSS | 4 | 0.178 |
| `buf_4`, input A rising | VDD and VSS | 4 | 0.187 |

Block (`block/run/check-report.json`), each value against the 10% block limit, max(10%, 0.2 mV)
per node and 50 ps:

| Edge | Quantity | ngspice | Droop | Block | Worst part |
| --- | --- | --- | --- | --- | --- |
| `edge-0253-rise` (worst squeeze) | VDD dip | 5.385 mV | 5.424 mV, same node | 0.074 | 0.198 |
| | VSS bounce | 11.253 mV at `place2595` | 11.397 mV, same | 0.128 | 0.159 |
| | squeeze | 12.011 mV at `place2595` | 12.164 mV, same | 0.128 | 0.246 |
| `edge-0230-fall` | VDD dip | 1.246 mV | 1.214 mV, same node | 0.258 | 0.161 |
| | VSS bounce | 6.247 mV | 6.286 mV, same node | 0.062 | 0.062 |
| | squeeze | 6.663 mV | 6.705 mV, same cell | 0.063 | 0.105 |
| `edge-0245-rise` (repeat, see below) | VDD dip | 5.385 mV | 5.424 mV | 0.074 | 0.209 |
| | VSS bounce | 1.613 mV | 1.588 mV | 0.159 | 0.159 |
| | squeeze | 5.755 mV | 5.819 mV | 0.110 | 0.246 |

Peak times agree within 4 ps (0.08 of the limit). Level 1 agrees with level 0 within 0.02 of every
limit. The block's numbers are smaller than the whole chip's because cells outside the block are
left out on both sides.

## What it supports

New evidence comes from `edge-0253-rise` and `edge-0230-fall`. With the accepted model and
transistor-level tables (now including the two `buf_4`s and `buf_12`'s rising ground side), Droop's
separate VDD and VSS solves reproduce a transistor-level simulation of the 28 cells around the
worst squeeze within the frozen limits, for the dip, the bounce and the squeeze. At the deciding
edge the bounce at `place2595` is 11.25 mV (ngspice) against 11.40 mV (Droop).

`edge-0245-rise` is not counted: its events are the calibration edge's less one late `mux2_2`
select change, and its deciding event is the one the calibration had already shown (the council
pointed this out before the run; it stayed frozen and could still have failed). The held-out points
are the only independent check of `buf_12`'s rising ground side.

It does not test the new rough ground rule (no frozen edge has a rough event), which still covers
193,173 ground events chip-wide, nor `buf_4` and `buf_12` rising outside the tables' narrow box
(1,903 `buf_4` rising events stay rough), nor a switching `mux2_2` or flip-flop output, cells outside
the block, the package, real input waveforms, other corners or silicon. The grid capacitance stays
a stand-in, and the supply and ground points are ideal.

## Files

`tables/` (inputs, plan, both builds' reports and table indexes, the merged sets' indexes and merge
records, the tool check), `held-out/` (contract, decks, statuses, check report, run start),
`block/frozen/` (contract, block summary, reduced grids, node lists, simulator identity, prepare
log), `block/edges/` (both levels' decks and ngspice logs, Droop's events and solve logs, expected
outputs), `block/run/` (start record, exit codes, check report), `calibration/` (the three
calibration comparisons and the rough-rule comparisons), `reviews/` (the council's contract check),
`tools/` (run scripts and the rough-rule check, local paths replaced), `outside-git.json` (traces,
Droop's predictions, cut grids, the whole-chip events, table data and the solver binary, kept in
`target/cpu-droop-step8-20261125` of the `cell-current-inputs` checkout) and `sha256.json`.

## Simple Explanation

The worst spot on the chip is a big buffer whose ground wire bounces up. A practice run showed our
rough guesses for the ground wire were badly off when an output goes high, so we fixed the guessing
rule for the whole chip and measured the three nearby parts properly. Then we simulated the 28 parts
around the spot transistor by transistor and compared with Droop on clock edges whose rules were
fixed in advance. They agree within the limits: at the worst moment the ground bounces 11.25 mV in
the full simulation and 11.40 mV in Droop.
