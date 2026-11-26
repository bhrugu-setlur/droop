# CPU droop estimate 2 (November 11, 2026)

An estimate, not a validated number. It is [estimate 1](../2026-11-10-cpu-droop-estimate-1/result.md)
run again with step 5's transistor-level current tables for five more cell types
([tables and their held-out check](../2026-11-11-cpu-droop-step5-tables/result.md),
[design](../../../development/cpu-droop-step5-design.md)). Everything else is unchanged: the
same program, activity, timing, grid and accepted model.

## Result

The worst VDD dip is unchanged: **6.87 mV** on every rising clock edge, at the supply pin of
`clkbuf_6_8_0_clk` (96.1, 424.3 µm, 0.83 ns after the edge), a `clkbuf_16` clock buffer whose
current comes from the accepted model. Falling edges now reach 4.48 mV (estimate 1: 5.93 mV), at
`clkload40`, an `inv_16` clock-balancing inverter that still uses a rough pulse.

Estimate 1 warned that its rough clock cells might be underestimated and could move the worst
place. With transistor-level currents they came out lower, not higher (largest dip at each
cell's grid node over the 12 map edges):

| Cell | Type | Estimate 1 | Estimate 2 |
| --- | --- | --- | --- |
| `clkbuf_6_8_0_clk` | `clkbuf_16`, accepted model | 6.87 mV | 6.87 mV |
| `clkload2` | `clkinv_16` | 5.93 mV | 2.28 mV |
| `clkload8` | `inv_6` | 5.92 mV | 5.69 mV |
| `clkload62` | `bufinv_16` | 5.43 mV | 5.20 mV |
| `clkload40` | `inv_16`, rough in both | 4.49 mV | 4.48 mV |

## Charge

| | Estimate 1 | Estimate 2 |
| --- | --- | --- |
| Total over 444 edges | 36,688 pC | 31,855 pC |
| Average current | 1.65 mA | 1.43 mA |
| Accepted model | 67.2% | 77.4% |
| Step 5 tables | — | 15.9% |
| Rough triangles | 32.8% | 6.7% |
| Rising edge, median (range) | 94.2 pC (91–132) | 85.5 pC (82–123) |
| Falling edge | 68.6 pC | 55.5 pC |

The flip-flop `dfrtp_1` drew 8,081 pC as rough triangles and now 3,558 pC from the tables plus
23 pC from its three classes that stay rough; its tabled classes alone went from 8,057 to 3,558
pC, 2.26 times less. Review r1 of estimate 1 had measured 2.3 to 2.8 times on the similar `edfxtp_1`,
and estimate 1 predicted a model share near 77% and about 1.4 mA. The clock cells also drew
less: `bufinv_16` 1,281 to 1,061 pC, `clkbuf_8` 496 to 410, `clkinv_16` 38 to 24, `inv_6` 40 to
26. The largest rough contributors left are `buf_4` (647 pC; its range was too wide for the
tables), `clkbuf_1` (234), `clkbuf_16` events outside the accepted model's range (223) and
`dfstp_2` (178).

## Checks behind it

- Same 444 edges, events and grid as estimate 1. 763,309 table events replace rough triangles of
  the characterized classes one for one, at the same node and time; the other 1,491,975 events
  are identical.
- The tables passed their held-out check, 48 of 48 points (worst 0.40 of the accepted model's
  allowances).
- Every edge ends within 0.061 µV of where it started. Halving or doubling the grid capacitance
  changes the worst dip by under 0.001% (6.86997 and 6.86992 mV against 6.86996 mV) and any of the
  12 map edges' worst by at most 0.33%.
- Per-event charges for the attribution above: accepted-model and rough events keep estimate
  1's charges (the events are identical), and table events take the tables' blended charge
  (`tools/compose_charges.py`). Two `cpu_droop charges` runs were stopped because the shared
  machine ran out of memory. Summed per edge, these charges agree with the solver's within 0.09%
  (estimate 1: 0.07%); the rest is standby current outside each 10 ns window.

## Limits

- All of estimate 1's limits remain: the supply is ideal at the 4,360 top-metal connection
  points; only VDD is modelled; switching comes from a zero-delay simulation timed by static
  timing, and glitches are not passed on; the grid capacitance is a stand-in; leakage outside
  each event's curve is left out; the page table is loaded at start-up as the FPGA build does.
- 6.7% of the charge still uses rough pulses, and the falling-edge maximum sits at one of them.
  The highest spot resting on a rough pulse is not a clock cell: `place2563`, a `buf_12` data
  buffer near (988, 343) µm, dips 5.75 mV in both estimates (84% of the worst) with no modelled
  cell nearby. If its triangle's peak were about 20% low, it would become the worst place.
- The tables cover only this CPU's slews and loads and were checked against the same simulator,
  not silicon. Nothing here is compared with a transistor-level simulation of the chip; that is
  step 6.

## Files

`summary.json` (numbers above), `edges.csv` (every edge, now with table events), `droop-map.svg`
(largest dip per 8.5 µm square over the 12 map edges), `comparison.json` (estimate 1 against 2:
worst dips, charges, shares, the clock spots and the characterized cells' charge),
`events-summary.json`, `run-record.json` (fingerprints of the tables, the solver binary and the
large files kept outside git, how the run went) and `tools/` (the run script with local paths
replaced, and the charge composition).

## Simple Explanation

We redid the whole-chip estimate with careful currents for five more kinds of parts. The worst
supply dip stays at about 6.9 mV, at the same clock buffer, which uses our most carefully
checked current model. The other clock parts that might have been worse turned out to be
milder. The chip's average current is about 13% lower than the first estimate said, and only
about 7% of its current still comes from rough guesses.
