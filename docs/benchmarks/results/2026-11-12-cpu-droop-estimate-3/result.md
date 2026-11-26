# CPU droop estimate 3 (November 12, 2026)

An estimate, not a validated number. It is [estimate 2](../2026-11-11-cpu-droop-estimate-2/result.md)
run again with follow-up 1's transistor-level tables for `buf_12` and `inv_16`
([tables and their held-out check](../2026-11-12-cpu-droop-step5-followup-1/result.md): PASS,
10 of 10). Everything else is unchanged: the same program, activity, timing, grid, accepted
model, solver and step 5 tables. Follow-up 2's tables (unloaded `clkbuf_16` and `clkbuf_1`,
`mux4_2` select changes) came later and are not in this estimate; step 6 uses them.

## Result

The worst VDD dip is unchanged: **6.87 mV** on every rising clock edge, at the supply pin of
`clkbuf_6_8_0_clk` (96.1, 424.3 µm, 0.83 ns after the edge), a `clkbuf_16` clock buffer whose
current comes from the accepted model. Falling edges now reach 4.24 mV (estimate 2: 4.48 mV), at
`clkload85`, a `bufinv_16` clock-balancing buffer with a step 5 table.

Largest dip at each cell's grid node over the 12 map edges:

| Cell | Type | Estimate 2 | Estimate 3 |
| --- | --- | --- | --- |
| `clkbuf_6_8_0_clk` | `clkbuf_16`, accepted model | 6.87 mV | 6.87 mV |
| `place2563` | `buf_12`, rough, now table | 5.75 mV | 5.64 mV |
| `clkload8` | `inv_6`, table | 5.69 mV | 5.69 mV |
| `clkload62` | `bufinv_16`, table | 5.20 mV | 5.20 mV |
| `clkload85` | `bufinv_16`, table | 4.24 mV | 4.24 mV |
| `clkload40` | `inv_16`, rough, now table | 4.48 mV | 2.12 mV |
| `clkload0` | `inv_16`, rough, now table | 4.33 mV | 1.96 mV |

`place2563`, the data buffer estimate 2 flagged at 84% of the worst dip on a rough pulse, now
has a checked current and dips 5.64 mV (82%). The `inv_16` clock loads that set estimate 2's
falling-edge worst drop by more than half. The largest rise anywhere on the map is 0.18 mV (from
0.59 to 0.77 mV, near `place2542`); the largest drop is 2.37 mV (`clkload0`).

## Charge

| | Estimate 2 | Estimate 3 |
| --- | --- | --- |
| Total over 444 edges | 31,855 pC | 31,834 pC |
| Average current | 1.435 mA | 1.434 mA |
| Accepted model | 77.4% | 77.4% |
| Step 5 tables | 15.9% | 16.2% |
| Rough triangles | 6.7% | 6.4% |

`buf_12` drew 25.1 pC as rough triangles and 24.8 pC from its table; `inv_16` 62.2 pC and 41.7 pC.
The largest rough contributors left are `buf_4` (647 pC), `clkbuf_1` (234), `clkbuf_16` events
outside the accepted model's range (223) and `dfstp_2` (178). Follow-up 2 has since made tables
for `clkbuf_1`, those `clkbuf_16` events and the main `mux4_2` select changes.

## Checks behind it

- Same 444 edges, events and grid as estimate 2. 767,365 table events, 4,056 more than estimate
  2 (the follow-up 1 classes, replacing rough triangles one for one at the same node and time);
  the other 1,487,919 events are identical to estimates 1 and 2.
- Follow-up 1's tables passed their held-out check, 10 of 10 (worst 0.357 of the accepted
  model's allowances); its contract check asked that this result quote that outcome.
- Every edge ends within 0.061 µV of where it started. Halving or doubling the grid capacitance
  changes the worst dip by under 0.001% (6.86997 and 6.86992 mV against 6.86996 mV) and any of
  the 12 map edges' worst by at most 0.02%.
- Per-event charges (for the shares above) are composed as in estimate 2: accepted-model and
  rough events keep estimate 1's charges, table events take the tables' blended charge. Summed
  per edge they agree with the solver's within 0.087%; the rest is standby current outside each
  10 ns window.

## Limits

All of estimate 2's limits remain: the supply is ideal at the 4,360 top-metal points; only VDD is
modelled; switching comes from a zero-delay simulation timed by static timing; the grid
capacitance is a stand-in; leakage outside each event's curve is left out. 6.4% of the charge
still uses rough pulses. The tables cover only this CPU's slews and loads and were checked
against the same simulator, not silicon. Step 6 checks the method against a transistor-level
simulation of the block around the worst node.

## Files

`summary.json`, `edges.csv`, `droop-map.svg` (largest dip per 8.5 µm square over the 12 map
edges), `comparison.json` (estimate 2 against 3: worst dips, charges, shares, the spots above,
`buf_12` and `inv_16` charge), `events-summary.json`, `run-record.json` (fingerprints of the
tables, the solver binary and the large files kept outside git, how the run went) and `tools/`
(the run script with local paths replaced; the charge composition is estimate 2's
`tools/compose_charges.py`).

## Simple Explanation

We redid the whole-chip estimate with careful currents for two more kinds of parts. The worst
supply dip stays at 6.9 mV at the same clock buffer. The data buffer that came close is now
checked and stays below it, and the clock inverters that set the falling-edge worst turned out
to be milder.
