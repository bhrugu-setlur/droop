# Droop final report (November 26, 2026)

Droop is a Rust tool that estimates how much a chip's power and ground wires sag and bounce while
its cells switch. It models the wiring as resistors and capacitors, feeds it each switching event's
current, and solves it over time. This report closes the project: the answer for the 8-bit CPU it
was built for, what the checks support, the limits, and what was left out.

## The answer for the CPU

The CPU is the 8-bit design's routed SKY130 layout (14,103 cells; power and ground grids of about
255,000 nodes each), running its built-in demo for 222 clock cycles at 10 MHz (444 clock edges), at
typical process, 1.8 V and 25 °C. The final estimate is
[estimate 6](benchmarks/results/2026-11-26-cpu-droop-estimate-6/result.md); its
[viewer](benchmarks/results/2026-11-26-cpu-droop-estimate-6/viewer.html) shows the whole chip, the
worst spots and each traced cell's voltages over time.

| | Droop, whole chip | Where | The cells around it, ngspice against Droop |
| --- | --- | --- | --- |
| Power (VDD) dip | 6.87 mV | a `clkbuf_16` clock buffer, every rising edge | 6.79 against 6.85 mV ([step 7 block](benchmarks/results/2026-11-16-cpu-droop-step7-block/result.md), 57 cells) |
| Ground (VSS) bounce | 15.40 mV | `place2595`, a `buf_12` driving a 400 fF net low, five rising edges | 16.22 against 15.40 mV ([check 3](benchmarks/results/2026-11-26-cpu-droop-step8-check-3/result.md), 28 cells) |
| Squeeze (dip and bounce at once), highest traced | 15.65 mV | `place2595`, edge 237 | 16.40 against 15.65 mV (same check) |

The block columns simulate only the cells around each spot, on a cut of the same grids, so they are
compared with Droop's numbers for that block, not with the whole chip's. At `place2595` Droop's
block and whole-chip values coincide (15.404 and 15.645 mV in both): its bounce there is local.

The squeeze is traced for 200 cells on 12 of the 444 edges. Over all edges, each cell's worst dip
plus worst bounce caps its squeeze: `place2595`'s cap is 18.80 mV, and only one other cell's cap
(its neighbour `place2589`, 15.67 mV) reaches the highest traced value. So in Droop the chip's
worst squeeze is at one of these two buffers, between 15.65 and 18.80 mV. At the highest traced
moment, the transistor-level check of the cells around it reads about 5% higher than Droop.

These are simulation estimates for one workload and one process corner, not measurements of a chip.

## What was checked

Every check's limits and inputs were frozen before the comparison, and each frozen run happened
once. From the five-cell held-out test on, Droop's predictions were also saved before the fresh
references were generated (for grid delivery, the deck, rules and test were committed first);
reused or repeated cases are named in each result. Frozen runs that went invalid (for example week
one's final-1 to final-3, the five-cell model's earlier held-out rounds, step 6's `block-7`) were
recorded and followed by new frozen runs, never rerun. From step 5 on, each freeze also had an
independent contract check before the run (the three-model council from step 8).

| Check | Result |
| --- | --- |
| Grid solver against ngspice on two networks and PDNSim on one (static, one worst-drop value, extraction shared with PDNSim), August 27 | passed ([decision](benchmarks/results/2026-08-27-week-one-gate-final-4-decision.txt)) |
| Five-cell current model `34d48aab`, 336 held-out points, November 10 | passed ([result](development/uneven-grid-refined-held-out-results.md)) after earlier model versions had used up earlier held-out sets; the two completed uneven-grid rounds before it were graded INVALID ([October 29](development/uneven-grid-held-out-results.md); [the next](development/uneven-grid-lower-cells-results.md), with 3 of 335 graded points failing on timing) |
| Cell currents delivered into the grid solver, 42 nodes, November 10 | passed ([result](benchmarks/results/2026-11-10-grid-delivery-1/result.md)) |
| Transistor-level current tables for the CPU's other cells | held-out checks passed: [step 5](benchmarks/results/2026-11-11-cpu-droop-step5-tables/result.md) 48/48, [follow-up 1](benchmarks/results/2026-11-12-cpu-droop-step5-followup-1/result.md) 10/10, [follow-up 2](benchmarks/results/2026-11-12-cpu-droop-step5-followup-2/result.md) 28/28, [step 7](benchmarks/results/2026-11-16-cpu-droop-step7-ground-tables/result.md) 108/108, [step 8](benchmarks/results/2026-11-25-cpu-droop-step8/result.md) 8/8 |
| 57 cells around the worst VDD dip, VDD only (step 6) and both grids (step 7) | passed ([step 6](benchmarks/results/2026-11-14-cpu-droop-step6-block-8/result.md), [step 7](benchmarks/results/2026-11-16-cpu-droop-step7-block/result.md)) |
| 28 cells around the worst squeeze, both grids (step 8) | passed on four edges, three of them new evidence: [253 and 230](benchmarks/results/2026-11-25-cpu-droop-step8/result.md) and [237](benchmarks/results/2026-11-26-cpu-droop-step8-check-3/result.md); 245 repeated the practice edge |

What they support: at the two places that set the chip's worst numbers, Droop's method (per-event
current curves summed on the extracted grids, the two rails solved separately) reproduces a
transistor-level simulation of the surrounding cells on the same cut grids within the frozen limits
(the largest value within 10%; every node within max(10%, 0.2 mV); the peak time within 50 ps).
Both sides use the same extracted grid, the same activity and the same input ramps, so these checks
test the current curves and the solver, not the extraction or the activity.

## How the answer moved

Estimate 1 (November 10) first reported an 11.4 mV VDD dip; its review traced that to rough pulses
too narrow for unloaded clock cells, and the corrected estimate gave 6.9 mV, which has not moved
since. Step 7 (November 16) added the ground side and found the ground bounce larger: 14.6 mV at
`place2595` (estimate 5). Step 8 (November 25) found in a practice run that the rough ground pulses
copied each rough cell's supply pulse, which put the load's charge on the wrong rail; the corrected
rule moves it (a rising output's load keeps it, a falling one empties it into ground). Step 8 also
tabled the hot spot's rising-output events. With both, estimate 6 moved the highest traced squeeze
from 15.47 mV (edge 253) to 15.65 mV (edge 237) at the same cell. Edge 237's two neighbouring `buf_4`
events are still rough, so a third frozen block check ran on it and passed.

## Limits

- Every check compares with simulation (ngspice with the SKY130 models), not with a measured chip.
- One workload: the demo program, 222 cycles. Its gate-level run loads a page table at start-up
  that the built chip has no way to load, and the zero-delay activity trace does not propagate
  glitches from cell to cell. Other programs may switch more cells at once.
- The grid's resistances come from one extraction (OpenROAD, the platform's rules) that was never
  checked independently; every comparison uses the same grid on both sides.
- No package, bond wires or inductance; the supply and ground points are ideal. Inputs switch as
  straight ramps timed by static timing; one process corner, voltage and temperature.
- Rough pulses carry about 4.4% of the supply charge and 4.7% of the ground charge. A frozen check
  has tested them only once: the two `buf_4` falling pulses in check 3, which measured the combined
  response of the 28 cells; Droop's total at the spot read 5% low, and the check cannot say how much
  of that comes from the two pulses. In practice runs at both worst spots
  they missed the node limits and were replaced by tables before the freeze. Against the
  transistor-level tables, the rough ground charge (class medians) of loaded classes is 1.03 and
  1.17 times the table's for two falling-output classes, 0.68 to 0.88 times for three rising ones,
  and 1.70 for one flip-flop class; for the 50 tabled classes with no output load it ranges from
  -20 to 5.5 times, 15 with the wrong sign, and 69,974 of the chip's 193,415 rough ground pulses are
  negative. Elsewhere on the chip they are untested library estimates.
- The block checks cover the cells around the two worst spots, not the whole chip. The squeeze is
  traced on 12 of the 444 edges; the rest are bounded by each cell's worst dip plus worst bounce.
- The grid capacitance is a stand-in (halving or doubling it moves the worst value of each of the
  12 map edges by under 0.02% on either rail), and leakage outside each event's curve is left out.

## Left out on purpose

- **Heat.** Droop's switching charge for the demo averages 1.43 mA, about 2.6 mW (leakage left out);
  the week-one contract recorded an OpenROAD estimate of 17.6 mW for the same chip at 10 MHz. A
  rough calculation, not saved as evidence (the die as a plain silicon slab 300 to 700 µm thick with
  a conductivity of 100 to 130 W/(m·K), its bottom held at one temperature, a package of 20 to
  200 K/W, no package data), puts the hottest spot about 0.01 to 0.02 °C above the rest of the die
  and the whole die 0.05 to 0.5 °C above its surroundings at 2.6 mW; both rises scale about 7 times
  at 17.6 mW (0.35 to 3.5 °C for the die). The droop estimates assume 25 °C throughout; the effect of
  self-heating on them was not quantified, and a hotter environment would be a separate corner.
- **An outside benchmark and speed or scale claims.** Droop was not compared on a public power-grid
  benchmark. For scale only: one clock edge on this chip (10,000 steps of 1 ps on a 255,000-node
  grid) takes about 4 to 5 minutes on one core, and a whole estimate (444 edges on both rails, plus
  maps and traces, six edges at a time) about 12 hours on this 8-core Mac.
- **RLC, GPU, ML, process variation and two-way thermal coupling** stayed out of scope from the
  start.

## Corrections to estimate 6's record

Estimate 6's [result](benchmarks/results/2026-11-26-cpu-droop-estimate-6/result.md) and its
viewer's notes are kept as first committed. After the council's review of this report, these
statements read more precisely as follows: the rough pulses were tested by a frozen check only in
check 3 (not around the worst dip, where steps 6 and 7 had replaced them with tables); "they lean
low here by about 5%" is Droop's total at the spot, not the pulses alone; of the viewer's "four
clock edges" around the worst squeeze, three are new evidence; the viewer's "six held-out checks"
of the tables are five; and the viewer's 2.6 mW is Droop's switching estimate, not the chip's whole
power (at the contract's 17.6 mW the rises are about 7 times larger, the hot spot still about
0.1 °C above the rest).

## Where things are

- The [README](../README.md) and the [documentation index](README.md). Each step's design is in
  `development/` and its evidence in `benchmarks/results/` (summaries, decks, logs, records, hash
  lists, and the council's reviews from step 8 on).
- Large files (raw traces, the 2.5 GB model library, whole-chip event files and solves) are kept
  outside git in the `cell-current-inputs` checkout's `target/`, fingerprinted in each evidence
  folder's `outside-git.json`.
- The evidence archives' logs were missing from git until November 25 and 26; all were found
  unchanged and added ([evidence logs](development/evidence-logs.md)).
- About 255 cell-current tests read private inputs that are not in git (the SKY130 source copies and
  two local r3 files); without them they skip themselves, so a fresh copy's tests pass
  ([development checks](development/checks.md)).
- The public repository is a fresh copy without the 83 SKY130 files that the cell-current runs
  copied ([SKY130 files](sky130-files.md)). One of them, a Liberty file, has an unsettled licence,
  so the full history stays in a private archive. Droop itself is under the MIT licence.

## Possible future work

None of this is planned. Tables for the remaining rough classes (`buf_4` falling, `dfstp_2` and the
small ground classes); tracing the squeeze on more edges; other workloads; an independent check of
the extraction; a package model; other process corners; a comparison on a public power-grid
benchmark; a single command for the chip workflow.

## Simple Explanation

Droop works out how much a chip's power and ground wires sag and bounce when its clock ticks. For
our small CPU running its demo, the worst spot is a big buffer whose ground wire bounces about
15 mV. The highest squeeze we traced there is 15.6 mV, about 1% of the 1.8 V supply. On clock edges
we did not trace it could reach up to 18.8 mV. A full transistor-level simulation of that spot says
16.4 mV, within the limits we set in advance, so Droop reads a little low there. The power wire
alone sags at most 6.9 mV. These are simulation results for one program and one set of conditions,
not a measured chip. Heat was left out: a rough estimate says the chip warms by a few degrees under
the assumed package conditions, and we did not measure how that would change the numbers.
