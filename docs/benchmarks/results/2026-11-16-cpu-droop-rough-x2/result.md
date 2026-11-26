# CPU droop: could the rough currents move the worst dip? (November 16, 2026)

A diagnostic, not a new estimate. [Estimate 4](../2026-11-16-cpu-droop-estimate-4/result.md)
still uses rough triangle pulses for 4.8% of the charge. Some of them sit where the dip is deep,
so we asked whether an error in them could move the worst dip. We solved estimate 4's 12 map
edges again with every rough triangle doubled (19,464 events; same width, so twice the charge and
twice the peak). Everything else is estimate 4's: events, tables, grid, accepted model, solver.

## Result

With rough currents doubled, the rising edges' worst is unchanged (6.868 mV at
`clkbuf_6_8_0_clk`), but the two falling map edges reach **7.48 mV** at
`clkload31`, a `clkinv_8` clock-load inverter (3.74 mV in estimate 4). The only other cell node
above 6.868 mV is `clkload32`, also a `clkinv_8` (3.54 to 7.07 mV). At these nodes the dip
doubles almost exactly, so it comes from the inverter's own rough current.

How much too low each rough cell type's current would have to be for its node to reach
6.868 mV (straight-line from the two solves, at the node where that is smallest):

| Rough cell type | Factor | At | Dip in estimate 4 |
| --- | --- | --- | --- |
| `clkinv_8` | 1.84 | `clkload31` | 3.74 mV |
| `buf_4` | 2.22 | `place1830` | 3.10 mV |
| `mux2_4` | 2.28 | `_10103_` | 3.01 mV |
| `a21oi_1` | 2.31 | `_15342_` | 2.98 mV |
| `dfrtp_4` | 2.40 | `cache.l2.state[3]$_DFF_PP0_` | 2.86 mV |

Every other rough type needs more than 2.5 (12 of 123 types are under 3).

## What it means

So far, giving a rough cell a transistor-level table has moved its own dip by these factors:
`clkinv_16` 2.6 times lower (estimate 2), `inv_16` about 2 times lower (estimate 3), unloaded
`clkbuf_16` up to 1.34 times higher (estimate 4; step 6's calibration found the same direction).
None was too low by anything near 1.84, and the closest relative of `clkinv_8`, `clkinv_16`,
was much too high. So the rough currents are unlikely to move the worst dip, but `clkinv_8` has
the thinnest margin and a table for it would close the question.

Limits: only the 12 map edges were solved (the 10 rising edges with the most charge and 2
falling edges); a rough cell might switch harder on another edge. The factor assumes each node's
dip grows in a straight line with the rough currents. The grid is linear, so at a fixed time it
does; the time of the largest dip can shift slightly.

## Files

`summary.json` (worst dips, every window's worst place, the nodes above 6.868 mV, the factor for
all 123 rough cell types, fingerprints of the large files kept in
`target/cpu-droop-step5-20261111/estimate-4-rough-x2` of the `cell-current-inputs` checkout and of
the solver binary) and `tools/` (the events maker, run inline and kept as run, and the run script
with local paths replaced). The solve took 11 minutes, started in its own process session.

## Simple Explanation

We pretended every rough current guess was twice too small and re-ran the detailed part of the
chip. The worst spot moved in only one case: a kind of clock inverter (`clkinv_8`), which would
need its guess to be 1.84 times too small. Past guesses for similar inverters were too big, not too
small, so the real worst spot very likely stays put. Measuring that one inverter properly would
settle it.
