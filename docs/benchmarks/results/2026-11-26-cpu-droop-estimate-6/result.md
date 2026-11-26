# CPU droop estimate 6: both rails, final (November 26, 2026)

An estimate, not a validated number. It is [estimate 5](../2026-11-17-cpu-droop-estimate-5/result.md)
with step 8's changes: rough ground pulses that conserve charge (a rising output's load keeps the
charge the supply gave it; a falling one empties it into ground) and transistor-level tables for the
hot spot's `buf_4` rising events (both rails) and `buf_12` rising events (ground). Design:
[step 8](../../../development/cpu-droop-step8-design.md). Open `viewer.html` for the map, the worst
spots and each traced cell's voltages over time.

## Result

| | Worst | Where | Edges |
| --- | --- | --- | --- |
| VDD dip | **6.87 mV** (6.868, as estimate 5) | `clkbuf_6_8_0_clk`, a `clkbuf_16`, 0.83 ns after the edge | every rising edge; falling edges 4.24 mV |
| VSS bounce | **15.40 mV** (estimate 5: 14.56) | `place2595`, a `buf_12` at (465.1, 726.2 µm), 1.88 ns after the edge | five rising edges (`0083`, `0155`, `0237`, `0269`, `0355`); falling edges 8.45 mV |
| Squeeze, traced | **15.65 mV** (estimate 5: 15.47) | `place2595`: 0.25 mV dip plus 15.40 mV bounce at that moment | `edge-0237-rise` |

The worst spot is the same cell as in estimate 5, on a different group of edges. `place2595` drives
its 400 fF net low on two groups of rising edges. On the `0253` group its two `buf_4` neighbours'
outputs rise; those are now tabled, and the squeeze there fell from 15.47 to 12.16 mV. On the `0237`
group the neighbours' outputs fall; those stay rough, and the corrected rule now sends their load's
charge into ground (0.33 and 0.35 pC each, against 0.017 pC as a copy of the VDD triangle before),
which raised that group from 11.76 to 15.65 mV.

[Frozen check 3](../2026-11-26-cpu-droop-step8-check-3/result.md) simulated the 28 cells around
`place2595` on `edge-0237-rise` transistor by transistor: PASS (worst 0.684 of a limit), with
ngspice giving a 16.22 mV bounce and a 16.40 mV squeeze against Droop's 15.40 and 15.65 mV. So at
this spot Droop reads about 5% low. Step 8's first block check had passed the `0253` group
(ngspice 11.25 mV bounce, Droop 11.40).

## Squeeze over all edges

The squeeze is traced on the 12 map edges for the 200 cells with the largest dip plus bounce there.
Over all 444 edges, each cell's worst dip plus worst bounce caps its squeeze. `place2595`'s cap is
18.80 mV. One other cell's cap reaches the traced 15.65 mV: its neighbour `place2589` (a `buf_4`),
at 15.67 mV, whose traced squeeze is 13.79 mV. So the chip's worst squeeze is at `place2595` or
`place2589`, between 15.65 and 18.80 mV in Droop. No untraced cell's cap on the 12 map edges is above
9.00 mV. Recomputing the cap ranking with the 1 µV floor for nodes the solver leaves out (step 8's
code fix) picks the same 200 cells.

## Charge

| | VDD | VSS |
| --- | --- | --- |
| Total over 444 edges | 31,649 pC (estimate 5: 31,649) | 31,591 pC (31,642) |
| Accepted model | 77.9% | none |
| Tables | 17.7% (17.5%) | 95.3% (95.1%) |
| Rough pulses | 4.4% (4.6%) | 4.7% (4.9%) |

The average current is 1.43 mA, about 2.6 mW. 239 `buf_4` rising events now use the new tables on
both rails, and 17 more `buf_12` rising events on ground. Of the 193,415 rough ground triangles,
69,974 are negative (-203 pC in all), as about 74,000 were in estimate 5: the library's falling
energies can be negative and the rule keeps their sign. The ground side's typical rising-edge
bounce rose (median 3.87 mV, estimate 5: 3.06) because falling outputs now put their load's charge
into ground.

## Checks behind it

- Same 444 edges, activity, timing, both grids and accepted model as estimate 5; the same solver
  build (`cpu_droop-step6`). The VDD events differ from estimate 5's only in the 239 `buf_4` events
  (66 edges); 211 edges change on ground.
- Per-event charges summed per edge agree with the solver's within 0.088% on VDD (median 0.060%) and
  0.013% on VSS (median 0.006%); every edge ends within 0.061 µV (VDD) and 0.029 µV (VSS) of where it
  started. Halving or doubling the grid capacitance changes any map edge's worst by at most 0.02%.
- It ran once, unattended, from 16:17 on November 25 to 04:10 on November 26 (local time): ground
  batches, ground maps, VDD batches, VDD maps, then the traces. Nothing was stopped or rerun. The
  post-processing (merges, charges, reports, squeeze, the cap recheck and the comparison) ran
  afterwards; the comparison script first failed on two file lookups and was fixed and rerun.

## Limits

All of estimate 5's: ideal supply and ground at the 4,360 top-metal points of each grid (no package
or bond wires), zero-delay switching timed by static timing, a stand-in grid capacitance, leakage
outside each event's curve left out, tables and block checks against the same simulator and not
silicon. Rough pulses carry 4.4% (VDD) and 4.7% (VSS) of the charge; they were checked by a frozen
block run only at the two worst spots (step 6 and 7 around the worst dip, step 8 check 3 here), and
they lean low here by about 5%. The squeeze is traced on 12 edges; the rest are bounded.

## Files

`vdd/` and `vss/` (each rail's `summary.json`, `edges.csv` and `droop-map.svg`), `squeeze/`
(`bound.json` and `squeeze.json` from the run, `bound-recheck.json` from step 8's code),
`comparison.json` (estimate 5 against 6, the worst spot per edge, the all-edge caps, the traced-set
recheck, the rough ground triangles), `viewer.html`, `events-summary.json`,
`events-vss-summary.json`, `run-record.json`, `tools/` (the run, post-processing, charge and
comparison scripts and the viewer's notes, local paths replaced), `outside-git.json` (the events,
tables, solves, traces and solver binary, kept in `target/cpu-droop-step8-20261125` of the
`cell-current-inputs` checkout) and `sha256.json`.

## Simple Explanation

We redid the whole chip with the fixed rule for rough ground currents and the newly measured parts.
The power line still sags at most 6.9 mV. The ground line bounces up to 15.4 mV at the same big
buffer as before, now on clock edges where its two small neighbours switch low. The worst squeeze is
15.6 mV there. A full transistor simulation of that spot on that edge gives 16.4 mV, within our
limits, so Droop reads a little low at the worst spot.
