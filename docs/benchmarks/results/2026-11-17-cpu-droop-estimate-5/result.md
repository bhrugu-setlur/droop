# CPU droop estimate 5: both rails (November 17, 2026)

An estimate, not a validated number. It is
[estimate 4](../2026-11-16-cpu-droop-estimate-4/result.md) with step 7's ground side added: the
VSS grid, every event's ground current, and the squeeze each cell feels (its VDD dip plus its VSS
bounce at the same moment). On VDD, `clkinv_8` now uses
transistor-level tables instead of rough pulses. Both table sets
[passed their held-out check](../2026-11-16-cpu-droop-step7-ground-tables/result.md) (108 of 108),
and the method passed [the block check](../2026-11-16-cpu-droop-step7-block/result.md) on the 57
cells around the worst VDD dip. Design: [step 7](../../../development/cpu-droop-step7-design.md).

## Result

| | Worst | Where | Edges |
| --- | --- | --- | --- |
| VDD dip | **6.87 mV** (6.868; estimate 4: 6.868) | `clkbuf_6_8_0_clk`, a `clkbuf_16`, 0.83 ns after the edge | every rising edge; falling edges 4.24 mV |
| VSS bounce | **14.56 mV** | `place2595`, a `buf_12` at (465.1, 726.2 µm), 1.91 ns after the edge | six rising edges; falling edges 8.45 mV at `clkbuf_6_26_0_clk` |
| Squeeze | **15.47 mV** | `place2595`: 0.91 mV dip plus 14.56 mV bounce at that moment | `edge-0253-rise` |

The VDD side is unchanged where it matters: the worst dip, its place and the falling edges are
estimate 4's to the microvolt. `clkinv_8`'s tables lowered the map only near its 14 cells, by up to
2.36 mV (`clkload31`, 3.74 to 1.38 mV); no map node rose by more than 0.001 mV. The rough pulses
had overstated it, as the [rough-current check](../2026-11-16-cpu-droop-rough-x2/result.md) allowed.

The ground side is new, and larger. On every falling clock edge the clock tree discharges into
ground: 8.45 mV at `clkbuf_6_26_0_clk`, about twice the falling edges' VDD dip. On six rising
edges (`edge-0059`, `0125`, `0197`, `0253`, `0311`, `0397`, repeating activity) the `buf_12`
`place2595` drives a 400 fF net low (one table event, input slew 182 ps, inside its table's grid)
while two `buf_4` beside it switch too, and its ground node rises 14.56 mV. About 3.2 mV of that
comes from the `buf_4`s' rough pulses (next section). The spot is worse on ground than on supply
for two reasons. The ground wiring there is weak: the layout tool's static check puts the cell's
VGND at 14 µV, close to the chip's worst 16 µV, against 6 µV on its VPWR. And the cell's falling
input is faster than its rising one (182 against 402 ps). Its own VDD dip peaks at 3.40 mV. The
same holds, a little less, at `place2702` (another `buf_12`, 11.06 mV bounce, 3.86 mV dip).

## Squeeze

On the 12 map edges, the 200 cells with the largest bound (worst dip plus worst bounce, each over
those edges) were traced on both grids at every picosecond. The worst squeeze is 15.47 mV at
`place2595`, 1.92 ns after `edge-0253-rise`. The largest bound of an untraced cell is 8.99 mV, so
this is the worst over those edges. 65 of the 200 traced cells squeeze more than the worst VDD
dip. At the worst-dip cell the squeeze is 7.04 mV (6.85 dip, 0.18 bounce); on falling edges it is
8.82 mV at `clkbuf_6_26_0_clk`. The two rails often peak at different moments: the traced
squeezes are 0.54 to 1.00 of their bound.

Over all 444 edges (each batch keeps every node's largest value), only `place2595`'s bound is above
15.47 mV (17.95 mV: its 3.40 mV dip comes on other edges). The largest bound of a cell that was
not traced is 14.92 mV (`place2702`). So the chip's worst squeeze is at `place2595`, between 15.47
and 17.95 mV; it is 15.47 mV on the traced edge where its bounce peaks, and the other five such
edges repeat the same activity.

## Rough ground pulses

`buf_4` is the largest user of rough pulses (647 pC in estimate 4), and two of them, `place2585`
and `place2589`, sit within 3 µm of `place2595` and switch with it. To see how much the worst spot
rests on rough ground pulses, the 12 map edges were solved again on the ground grid with every
rough ground pulse removed and doubled, VDD unchanged (`tools/rough-vss-check`, diagnostic):

| Rough ground pulses | Worst bounce | `place2595` bounce | Worst squeeze (`place2595`) |
| --- | --- | --- | --- |
| none | 11.76 mV (at `place2568`) | 11.38 mV | 12.28 mV |
| as estimated | 14.56 mV | 14.56 mV | 15.47 mV |
| doubled | 17.88 mV | 17.88 mV | 18.82 mV |

About 3.2 mV of the worst bounce comes from the neighbours' rough pulses. With none at all the
worst squeeze is still 12.3 mV, 1.8 times the worst dip. The clock buffers' figures do not move
(8.82 and 7.04 mV in all three): no rough cell switches near them. `buf_4` tables on both rails
would settle this spot.

## Charge

| | VDD | VSS |
| --- | --- | --- |
| Total over 444 edges | 31,649 pC (estimate 4: 31,671) | 31,642 pC |
| Accepted model | 77.9% | none (the accepted model has no ground current) |
| Tables | 17.5% | 95.1% |
| Rough triangles | 4.6% (estimate 4: 4.8%) | 4.9% |

The ground side's rough share includes the 50 small classes left to rough pulses on ground (0.23%
of the charge). Each rough event's ground pulse is its VDD triangle at the same time (design, step
3).

## Checks behind it

- Same 444 edges, activity, timing, VDD grid and accepted model as estimate 4. The VDD events are
  estimate 4's except `clkinv_8`'s 6,216, which now use its tables (848,110 table events); the
  1,233,818 accepted-model events are identical. The ground events (2,255,284) are the same events'
  ground side: 2,061,613 use ground-table curves and 193,429 rough pulses, 20,315 of them in the
  left-out classes.
- Both table files are byte for byte the builds that passed the held-out check, and each events
  file names its table set, so a swap is refused.
- Solver: step 6's build (`cpu_droop-step6`), the only one with the trace option. On two edges of
  estimate 4 it gives identical results to the build estimates 2 to 4 used.
- Per-event charges summed per edge agree with the solver's within 0.088% on VDD (median 0.060%)
  and 0.013% on VSS; the rest is standby current outside each 10 ns window.
- Every edge ends within 0.061 µV (VDD) and 0.029 µV (VSS) of where it started. Halving or doubling
  the grid capacitance changes the worst dip and bounce by under 0.001% and any map edge's worst by
  at most 0.02%.
- It ran once, unattended, from 21:50 on November 16 to 11:16 on November 17 (local time): ground
  batches, ground maps, VDD batches, VDD maps, then the traces. Nothing was stopped or rerun.
- The squeeze step first refused: the driver computed the bound from the two raw map solves, which
  do not record their window list, and `squeeze` checks that list. The bound was recomputed from the
  merged results (the same per-node maps); its 200 cells and both node lists came out identical to
  the ones the traces used, and `squeeze` then ran. `bound` now reads a raw solve's windows.

## Limits

All of estimate 4's limits remain: ideal supply and ground at the 4,360 top-metal points of each
grid (no package or bond wires), zero-delay switching timed by static timing, a stand-in grid
capacitance, leakage outside each event's curve left out, tables checked against the same
simulator and not silicon. The block check covered the 57 cells around the worst VDD dip; the
worst bounce and squeeze, at `place2595` and its neighbours, have not been checked against a
transistor-level simulation of their own block. The squeeze is traced on the 12 map edges only
(chosen from VDD), though they include the worst bounce's edge. Rough ground pulses copy the VDD
triangle, which treats rising and falling outputs alike; at the worst spot they carry about 3.2 mV
(12.3 to 18.8 mV squeeze from none to doubled).

## Files

`vdd/` and `vss/` (each rail's `summary.json`, `edges.csv` and `droop-map.svg`: largest dip or
bounce per 8.5 µm square over the 12 map edges), `squeeze/` (`bound.json` with the 200 traced
cells, `squeeze.json` with each one's squeeze per map edge), `comparison.json` (estimate 4 against
5 on VDD, the `clkinv_8` cells, the ground side, the bound over all edges, the rough-pulse check),
`events-summary.json`, `events-vss-summary.json`, `run-record.json` (fingerprints of the tables,
the solver and the large files kept outside git; how it ran) and `tools/` (the run script and the
rough-pulse check, local paths replaced).

Housekeeping, November 17: the raw simulator outputs of step 7's calibration attempts 1 and 2
(7,416 `trace.raw` files, 61 GB) were removed with the user's approval. Attempt 3 holds a
byte-for-byte copy of each. `raw-removal-manifest.json` in `target/cpu-droop-step7-20261116` lists
every file with its size and SHA-256, so the ground-tables evidence's fingerprints of those two
folders can still be recomputed.

## Simple Explanation

We redid the whole chip with the ground line added. The power line still sags at most 6.9 mV, at
the same clock buffer as before. The ground line bounces up more: 14.6 mV at one big buffer that
sends a long wire low, in a spot where the ground wiring is thin. A part feels both at once, and
the worst it sees is 15.5 mV at that buffer, more than twice the power sag alone. About a fifth of
that bounce comes from two small neighbouring buffers that still use rough guesses; even without
them the squeeze is 12.3 mV. That spot has not yet had its own transistor-level check.
