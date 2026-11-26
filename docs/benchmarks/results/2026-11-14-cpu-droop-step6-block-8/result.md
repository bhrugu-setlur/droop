# CPU droop step 6: the block against transistor-level ngspice, PASS (November 14, 2026)

Result: **PASS**. The frozen redo of the falling edge (`block-8`) passed. With frozen run 1's valid
rising-edge pass ([`block-7`](../2026-11-14-cpu-droop-step6-block-7/result.md), a repeat check),
step 6 passes. Design:
[cpu-droop-step6-design.md](../../../development/cpu-droop-step6-design.md), section "Frozen run 1
and the redo".

## What ran

- Frozen folder `block-8`, contract `03a9ca2455f9580272bb6681f2d5721d91e694a3bb815289d10adb3a38719dca`
  (`frozen/contract.json`), frozen from the clean tree at `6a8d012e2`. One edge,
  `edge-0230-fall`. The only change from run 1 is `.option itl4=100` in the decks (run 1 had
  1,000,000). Droop's predictions are run 1's files, made on November 12 before any ngspice
  reference existed; a fresh solve on November 14 gave identical traces (`frozen/droop-rerun.log`).
- Independent contract check r3 (`reviews/`): ready, no P1 or P2. On November 14 the user
  approved the run ("Run it now").
- `run` ran once, 01:36:32 to 01:39:24 UTC on November 15 (20:36 to 20:39 on November 14,
  local), from the clean tree at `6a8d012e2`; both levels exited 0. `check` then ran once and
  wrote `run/check-report.json`, which names contract `03a9ca24…`.

## Result: `edge-0230-fall`

| | ngspice (level 0) | Droop | Share of the limit |
| --- | --- | --- | --- |
| Largest dip in the block | 2.217 mV at `clkload7` | 2.217 mV, same node | 0.004 |
| Its time after the edge | 1.005 ns | 1.006 ns | 0.02 |
| Worst node against its own limit | 1.061 mV at `clkbuf_6_8_0_clk` | 1.031 mV | 0.149 |

Every node is within 0.149 of its limit. Level 1 agrees with level 0 within 0.017 of every limit.
Both traces cover 0 to 20 ns and every value is finite; every cell output is at its expected
level before the edge and at the window's end. `clkload7` is the unloaded `clkbuf_16` whose rough
pulse missed by 1.98 of its limit in the calibration; with follow-up 2's table
([PASS, 28 of 28](../2026-11-12-cpu-droop-step5-followup-2/result.md)) it now sets the falling
edge's worst dip and agrees within 0.04%.

## Step 6 as a whole

| Edge | Role | Worst share of a limit |
| --- | --- | --- |
| `edge-0355-rise` | calibration (diagnostic) | 0.124 (block dip 6.851 against 6.793 mV) |
| `edge-0159-rise` | run 1, repeat check | 0.124 |
| `edge-0230-fall` | redo, the new evidence | 0.149 |

In this block every rising edge has the same 42 clock events, so the two rising edges show the
same agreement; `edge-0159-rise` adds 28 `mux4_2` select changes, which change nothing the limits
can see. Run 1's rising pass used the old decks (itl4 1,000,000). The change does not matter
there: on the calibration edge the new decks give the same level-0 trace and a level-1 trace
within 0.34 µV.

What this supports: for the block of 57 cells around the chip's worst dip, with the same inputs
and the same piece of grid, Droop's method (one current curve per switching event, summed on the
grid) reproduces transistor-level ngspice within the frozen limits on a rising and a falling
clock edge. It does not test the activity model, real driver waveforms (both sides use ramps),
wire resistance, ground bounce, the rest of the chip or silicon. The cell tables were made and
checked with the same simulator and device models, the grid capacitance is a stand-in on both
sides, and the grid is cut 80 µm around the block.

## Diagnostics

Decided before the run (design note): run 1's falling level-0 trace, never compared with Droop,
is compared with the redo's level 0, ngspice against ngspice. 6,733 steps against 6,756; the
largest voltage difference is 0.31 µV, within 0.0015 of every limit
(`diagnostics/ngspice-vs-ngspice.json`). It cannot change the outcome.

`diagnostics/` also keeps the deck copies run after run 1 was stopped (progress with timestamps,
ngspice statistics, and each copy's changed lines): both edges at level 0 to 6 ns; both at
level 1 to 9.9 ns with the old limit (the falling copy stuck at 1.54 ns, the rising copy at
3.77 ns, until stopped); and the falling level-1 copy with the limit at 100 (to 9.9 ns in 52
seconds).

## Corrections to run 1's result

Run 1's `result.md` is kept as committed. Contract check r3 found three statements in its "Why
the falling edge was slow" wrong or too strong:

- "Before 4.95 ns the two decks differ only in the ten clock buffers' inputs": 18 inputs differ,
  including the select lines of four `mux4_2` cells, and the rising level-1 copy also stuck. The
  stall is not tied to the clock buffers.
- The shared machine "may have added to it": the iteration limit explains nearly all of it. Run
  1's falling level 1 got 43.9 CPU hours in 51.9 elapsed. The calibration's 1.15 CPU hours at
  level 0 on November 12 come from two time steps that never settle at any limit and were each
  tried a million times; with the limit at 100 or 10,000 the steps and the trace are the same.
- "The limit does not change what is accepted": it does not change the acceptance tests, but the
  sequence of steps can change slightly (above: 0.31 and 0.34 µV).

## Files

`frozen/` (contract, block summary, nodes, reduced grid, ngspice identity, Droop rerun log),
`edges/edge-0230-fall/` (decks and ngspice logs at both levels, Droop's events, expected
outputs), `run/` (start record, exit codes, driver output, check report), `calibration/`
(the calibration edge with the new decks: comparison and logs), `diagnostics/`, `reviews/`
(contract check r3, its one local path shortened), `outside-git.json` (sizes and hashes of the
files kept in `target/cpu-droop-step6-20261112` of the `cell-current-inputs` checkout: the
ngspice traces, Droop's predictions and rerun, the cut grid, the cell and device netlists, the
solver binary, the events and tables, run 1's falling level-0 trace, the block-6 calibration
traces, and a fingerprint of the accepted model) and `sha256.json`.

## Simple Explanation

We checked Droop's fast method against a full transistor simulation of the 57 parts around the
chip's worst supply dip. After fixing a simulator setting that had made the first attempt crawl,
the falling clock edge finished in three minutes and matched: the worst dip is 2.217 mV in both,
at the same part, 1 ps apart. The rising edges had already matched. So the fast method holds up
where it matters most, within the limits we set in advance.
