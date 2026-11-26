# CPU droop estimate 4 (November 16, 2026)

An estimate, not a validated number. It is [estimate 3](../2026-11-12-cpu-droop-estimate-3/result.md)
run again with follow-up 2's transistor-level tables for unloaded `clkbuf_16` and `clkbuf_1` and
the main `mux4_2` select changes
([tables and their held-out check](../2026-11-12-cpu-droop-step5-followup-2/result.md): PASS,
28 of 28). That gives the 36-class table set that step 6 used; the events and tables are byte for
byte step 6's. Everything else is unchanged: the same program, activity, timing, grid, accepted
model and solver.

## Result

The worst VDD dip is **6.87 mV** (6.868 mV; estimate 3: 6.870 mV), on every rising clock edge, at
the same place: the supply pin of `clkbuf_6_8_0_clk` (96.1, 424.3 µm, 0.83 ns after the edge), a
`clkbuf_16` clock buffer whose current comes from the accepted model. Falling edges still reach
4.24 mV at `clkload85`, a `bufinv_16` with a step 5 table. Step 6 checked this block against
transistor-level ngspice with these same events and passed
([result](../2026-11-14-cpu-droop-step6-block-8/result.md)).

Largest dip at each cell's grid node over the 12 map edges:

| Cell | Type | Current | Estimate 3 | Estimate 4 |
| --- | --- | --- | --- | --- |
| `clkbuf_6_8_0_clk` | `clkbuf_16` | accepted model | 6.870 mV | 6.868 mV |
| `clkbuf_leaf_350_clk` | `clkbuf_16` | accepted model | 5.50 mV | 5.76 mV |
| `clkload17` | `clkbuf_16`, unloaded | rough, now table | 3.60 mV | 3.99 mV |
| `place2563` | `buf_12` | table | 5.64 mV | 5.64 mV |
| `clkload8` | `inv_6` | table | 5.69 mV | 5.69 mV |
| `clkload62` | `bufinv_16` | table | 5.20 mV | 5.19 mV |
| `clkload85` | `bufinv_16` | table | 4.24 mV | 4.24 mV |
| `clkload52` | `clkbuf_16`, unloaded | rough, now table | 1.94 mV | 2.59 mV |
| `clkload7` | `clkbuf_16`, unloaded | rough, now table | 1.88 mV | 2.22 mV |
| `clkload283` | `clkbuf_1` | rough, now table | 1.99 mV | 1.78 mV |
| `clkload371` | `clkbuf_1` | rough, now table | 0.58 mV | 0.39 mV |

The new tables move the map near the cells they cover. The largest rise is 0.65 mV at
`clkload52`, an unloaded `clkbuf_16` like `clkload7`, whose rough pulse step 6's calibration
found too low; the largest drop is 0.22 mV at `clkload283`, a `clkbuf_1`. 929 of the 232,378 grid
nodes move by more than 0.1 mV. The highest of them is `clkbuf_leaf_350_clk`, an accepted-model
`clkbuf_16`, from 5.50 to 5.76 mV (84% of the worst dip), because the unloaded `clkbuf_16`
`clkload17` 6.9 µm away now draws its table current. The worst dip itself moves by 0.002 mV.

## Charge

| | Estimate 3 | Estimate 4 |
| --- | --- | --- |
| Total over 444 edges | 31,834 pC | 31,671 pC |
| Average current | 1.434 mA | 1.427 mA |
| Accepted model | 77.4% | 77.8% |
| Tables (step 5 and follow-ups) | 16.2% | 17.4% |
| Rough triangles | 6.4% | 4.8% |

The follow-up 2 cells drew less than their rough triangles: `clkbuf_1` 148.0 pC against 233.8
(55,056 events), the unloaded `clkbuf_16` 182.3 pC against 223.0 (4,884 events), and `mux4_2`
25.6 pC from its table plus 6.5 pC for 755 events in classes without one, against 69.0 pC. The
largest rough contributors left are `buf_4` (647 pC), `dfstp_2` (178), `clkinv_2` (83),
`o21ai_0` (58), `clkinv_8` (56) and `clkinv_1` (47).

## Checks behind it

- Same 444 edges and grid as estimate 3. 841,894 table events, 74,529 more than estimate 3 (the
  follow-up 2 classes, replacing rough triangles one for one at the same node and time); the
  accepted-model events are identical.
- Follow-up 2's tables passed their held-out check, 28 of 28; step 6 then passed with them.
- Every edge ends within 0.061 µV of where it started. Halving or doubling the grid capacitance
  changes the worst dip by under 0.001% (6.86805 and 6.86800 mV against 6.86804 mV) and any of
  the 12 map edges' worst by at most 0.02%.
- Per-event charges (for the shares above) are composed as in estimates 2 and 3. Summed per edge
  they agree with the solver's within 0.088%; the rest is standby current outside each 10 ns
  window.
- A first start on November 15 stopped after 30 of the first batch's 74 edges, with nothing
  saved, when the assistant session it was started from was shut down. The driver was restarted
  unchanged in its own process session and ran to the end in 6.5 hours (`run-record.json`).

## Limits

All of estimate 3's limits remain: the supply is ideal at the 4,360 top-metal points; only VDD is
modelled; switching comes from a zero-delay simulation timed by static timing; the grid
capacitance is a stand-in; leakage outside each event's curve is left out. 4.8% of the charge
still uses rough pulses. The tables cover only this CPU's slews and loads and were checked
against the same simulator, not silicon. Step 6 checked the method on the 57-cell block around
the worst node only.

## Files

`summary.json`, `edges.csv`, `droop-map.svg` (largest dip per 8.5 µm square over the 12 map
edges), `comparison.json` (estimate 3 against 4: worst dips, charges, shares, the spots above,
the follow-up 2 cells' charge), `events-summary.json`, `run-record.json` (fingerprints of the
tables, the solver binary and the large files kept outside git, how the run went) and `tools/`
(the run script with local paths replaced; the charge composition is estimate 2's
`tools/compose_charges.py`).

## Simple Explanation

We redid the whole-chip estimate with careful currents for three more kinds of parts: two clock
buffers and a selector. The worst supply dip stays at 6.9 mV at the same clock buffer, the place
step 6 checked against a full transistor simulation. Spots near spare clock buffers moved by under
1 mV, and none of them reaches the worst spot. Under 5% of the chip's charge still uses rough
guesses.
