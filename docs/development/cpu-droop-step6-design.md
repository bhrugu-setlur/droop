# CPU droop step 6: a block against transistor-level ngspice (design, November 11, 2026)

Status: approved (November 11: "Go ahead with this plan"), built and calibrated. After the
calibration the user chose to model the block's rough cells first (November 12, "Model rough
parts first"; follow-up 2's held-out check passed, 28 of 28). On November 12 the user approved
the frozen run, to start once the independent re-check of the refrozen contract finds nothing
blocking. That run (`block-7`) is INVALID: on November 14 the user had its stalled falling edge
stopped. The redo below (`block-8`), approved the same day, PASSED; step 6 passes.

## Goal

Check Droop's way of estimating droop (one current curve per switching event, summed on the
grid) against a transistor-level simulation of the same cells on the same grid, for the block
of the chip where the worst dip happens. Steps 1–5 checked single cells in isolation and the
grid solver with given currents; nothing has yet checked many real cells switching together on
a shared, drooping supply.

## Block

- Cells: every active cell whose supply pin attaches to a grid node within 40 µm of the worst
  node, `clkbuf_6_8_0_clk` at (96.1, 424.3) µm: 57 cells (32 `edfxtp_1`, 14 `mux4_2`,
  7 `clkbuf_16`, 3 `clkbuf_1`, 1 `buf_4`). Fill, tap and diode cells are left out. In every
  edge the clock network switches (the 32 flip-flops' clock pins and the 10 clock buffers);
  on some rising edges `mux4_2` select lines change too.
- Grid: the extracted VDD grid inside a square 80 µm wider than the block on each side
  (10,028 nodes, 10,594 resistors), with its own 168 top-metal supply points; only parts
  connected to a supply point are kept. Resistors that leave the square are dropped. Only the
  57 cell nodes carry capacitance, so the cut grid is reduced exactly (a Schur complement) to
  those nodes and one ideal supply node: 1,653 resistors, matching the full cut grid within
  5e-15 V on a test. Both sides use the same reduced grid, node capacitance stand-in and
  supply, so the cut changes both alike.
- Edges: calibration `edge-0355-rise`, not used in the frozen comparison. Frozen:
  `edge-0230-fall` and `edge-0159-rise`. In this block every rising edge has the calibration
  edge's 42 clock events (same nodes, times, slews and loads) and every falling edge the same
  42 falling ones; edges differ only in `mux4_2` select changes, which move any node's dip by at
  most 0.03 mV. So only the falling edge is new evidence; `edge-0159-rise` (the most select
  changes, 28) mainly checks those events and that nothing else moved. The design's first
  choice (`edge-0237-rise`, `edge-0155-rise`, `edge-0230-fall`, `edge-0148-fall`) was replaced
  for this reason, and a first freeze with `edge-0359-rise` and `edge-0027-rise` as well was
  replaced after its contract check pointed out that they add nothing the limits can see; the
  user chose the falling edge plus one rising edge (November 12), about 14 CPU hours.

## Two sides

Both sides see exactly the same inputs: each cell input follows its gate-level change at its
static-timing arrival and slew (linear ramps, as in every cell deck so far), and each output
drives a grounded capacitor equal to its wire and receiving-pin capacitance (Droop's load).

- ngspice: the 57 cells as transistor circuits (the pinned netlists), VPWR and VPB at their
  grid nodes, VGND and VNB grounded, the accepted device models. Flip-flops are first set to
  their recorded states (the deck tool's recipe, all cells at once, finished by 7 ns); the
  edge comes at 10 ns and the window runs 10 ns. The cell decks' tolerances would take days
  here, so the block uses its own two levels: level 0 relative tolerance 1e-5 with steps of
  at most 5 ps, level 1 1e-6 with at most 2.5 ps (KLU solver). The step bound matters only in
  quiet stretches; error control sets the step wherever anything switches.
- Droop: the same events as the whole-chip estimate (accepted model, step 5 tables, rough
  pulses where nothing better exists), solved on the same reduced grid. `cpu_droop` writes the
  voltage of the block's nodes over time.

This isolates the event-curve method: per-event curves against real cells switching together,
including several events in one cell and the cells' response to their own droop. It does not
test real driver waveform shapes (both sides use ramps), wire resistance, VGND, or the activity
model; the limits section of the result will say so.

## Calibration (`edge-0355-rise`)

- Worst dip: ngspice 6.793 mV, Droop 6.853 mV, same node (`clkbuf_6_8_0_clk`), same time
  (0.83 ns after the edge): 0.09 of the block limit.
- The largest misses are all at or next to rough pulses: the unloaded clock-load `clkbuf_16`
  `clkload7` (2.09 mV against Droop's 1.68 mV, 1.98 of its limit), the three unloaded
  `clkbuf_1` and a flip-flop 0.7 µm from one of them (0.37 each). Every other node agrees
  within 0.18 of its limit.
- Level 1 agrees with level 0 within 0.02 of every limit (the rule asks 0.1); every cell
  output is at its expected level before the edge and at the window's end.
- Run time on the shared machine: about 1.2 CPU hours at level 0 and 6 at level 1.

The frozen edges carry the same rough clock cells, and on the falling edge `clkload7` sets the
worst dip, so with rough pulses the frozen run would test the pulses we already know are rough.
The user chose to model them first: step 5's follow-up 2 (in
[cpu-droop-step5-design.md](cpu-droop-step5-design.md)) makes tables for the unloaded
`clkbuf_16` and `clkbuf_1` and the main `mux4_2` select changes, with their own held-out check.
Droop's events are then rebuilt with every table, and the calibration edge is compared again
(diagnostic) before freezing. The limits below are unchanged.

Rebuilt with the 36-class table set (step 5's 20 classes and follow-ups 1 and 2), the block has
no rough events left: in each edge 38 events use the accepted model and the rest the tables.
The ngspice decks are byte for byte the calibration's. Compared again on the calibration edge:
worst dip 6.851 mV against 6.793 mV (0.08 of the limit), every node within 0.12 of its limit
(`clkload7` went from 1.98 to 0.04: 2.102 against 2.093 mV), largest voltage difference over the window 0.11 mV. The frozen run uses
these predictions, so it starts only after follow-up 2's held-out check passes.

## Comparison and pass rules

Measured at every cell's grid node, for each edge: the largest dip, its time, and the voltage
error over the window. Limits, frozen with the run contract:

- largest dip in the block within 10% of ngspice's (and at the same node or within 10% of the
  dip at ngspice's worst node);
- every node's largest dip within max(10% of it, 0.2 mV);
- time of the block's largest dip within 50 ps.

The reference must agree with itself at level 1 within a tenth of each limit. An edge is
invalid if ngspice fails or its trace does not cover the whole deck, or a cell output is not at
its expected level before the edge and at the window's end. The outcome is PASS, FAIL or
INVALID as before, and every node is reported. The run and the check refuse any file that
differs from the contract or a tool other than the contract's clean commit; the run also
refuses another ngspice.

## Frozen run 1 and the redo

Run 1 (`block-7`, contract `84b667fa…`, edges `edge-0230-fall` and `edge-0159-rise`) is INVALID
([result](../benchmarks/results/2026-11-14-cpu-droop-step6-block-7/result.md)). The rising edge
is valid and passes (every node within 0.124 of its limit), as a repeat check. The falling edge's
level-1 reference crawled and was stopped at the user's request after 52 hours, at 10.49 of
20 ns: it still needed 5 days to 2 weeks, and the user's laptop cannot stay on that long
(November 14). The cause is the decks' `.option itl4=1000000`, copied from the single-cell
decks. When a time step does not settle, ngspice tries up to a million iterations before cutting
the step. A few steps never settle at any limit, and each cost about half an hour; the falling
deck has many more of them than the rising ones. A level-1 copy of the falling deck stuck at
1.54 ns for 5 CPU minutes (the rising copy also stuck, at 3.77 ns); with the limit at 100 it ran
to 9.9 ns in 52 seconds. The same limit explains the calibration's 1.2 CPU hours at level 0
(two such steps); the shared machine's load cost little (run 1's falling level 1 got 43.9 CPU
hours in 51.9 elapsed). Contract check r3 found these.

The redo (`block-8`) changes one thing: the decks use `.option itl4=100` (commit `d62e0da33`).
It does not change the acceptance tests (a step is kept only when it meets the tolerances),
though the sequence of steps can change slightly.
Everything else is run 1's: block, grid, inputs, levels, limits and rules, and Droop's
predictions (run 1's files, made on November 12 before any reference existed; solved again on
November 14 with identical traces). `prepare` at the new commit gives files identical to
run 1's apart from that line and the shorter edge list in `block.json`.

- Edge: `edge-0230-fall` only, the new evidence. `edge-0159-rise`'s pass in run 1 stands as the
  repeat check, and step 6's result reports both.
- Run 1's level-0 trace of the falling edge was never compared with Droop and is not used. After
  the redo, its level 0 is compared with it (both ngspice) as a diagnostic.
- Calibration with the new decks (`edge-0355-rise`, diagnostic): level 0 gives the same trace as
  before (same 6,556 steps); level 1 takes 14,082 steps against 14,086 and differs from before
  by at most 0.34 µV. Droop against the new level 0: largest dip 0.084 of its limit, every node
  within 0.124, peak time 0.0, as before; level 1 agrees with level 0 within 0.02 of every limit.
  The two levels took 72 and 118 seconds.
- Outcome: the redo's falling edge decides step 6 (PASS, FAIL or INVALID by the same rules).
  If it is invalid, nothing is retried without a new decision.

The redo ran on November 14 after contract check r3 (ready, no P1 or P2) and the user's approval:
**PASS** ([result](../benchmarks/results/2026-11-14-cpu-droop-step6-block-8/result.md)). The
falling edge's largest dip is 2.217 mV at `clkload7` in both (0.004 of the limit, 1 ps apart),
every node within 0.149 of its limit, level 1 within 0.017 of level 0. Both levels took under
3 minutes.

## What it will and will not show

It will show whether Droop's method reproduces transistor-level droop for the block that sets
the worst dip, with the same inputs and grid. It will not validate the activity model, real
input waveforms, ground bounce, the rest of the chip, or silicon.

## Simple Explanation

We take the small patch of the chip where the supply dips most, 57 parts, and simulate it two
ways: Droop's fast method, and a full transistor-by-transistor simulation, with the same inputs
and the same piece of power grid. A first trial edge agreed closely at the worst spot; it missed
only at parts whose currents are still rough guesses, so we are giving those parts careful
currents before the real test. If the dips then agree within the limits we set in advance, the
fast method is trustworthy where it matters most.
