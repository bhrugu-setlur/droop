# Cell currents in the grid solver (design, November 10, 2026)

Status: frozen before its ngspice reference was made. User request (November 10): finish the
five-cell merge and start the next milestone ("ok proceed until all of that is finished and looks
correct. full send").

## The milestone

The five-cell milestone gave an accepted model (`34d48aab`) of the supply current each of five
SKY130 cells draws during one input change. The original design lists what comes next: deliver
those currents into Droop's RC grid solver, map CPU activity to cell events, add grid capacitance,
then whole-CPU runs. This note covers the first step only: Droop must take a cell's current curve
as a source and solve the grid correctly. Activity mapping, real grid extraction and CPU runs are
later steps with their own designs.

## What changes

- A piecewise-linear current source, `I<name> <n+> <n-> PWL(t1 i1 t2 i2 ...)`, as a new element
  (`Element::PwlCurrentSource`, `netlist::Pwl`). It follows ngspice PWL rules: linear between
  points, first value before the first point, last value after the last. Times must strictly
  increase; repeated times are an error because ngspice only warns about them.
- Each backward-Euler step uses the source's exact mean current over the step, so every step
  removes the curve's charge exactly, even for features shorter than the 1 ps step. The DC
  starting point uses the value at time 0, as ngspice does.
- PULSE sources are untouched: same end-of-step sample, same arithmetic, so week-one results
  cannot change. The parser joins `+` continuation lines (week-one decks have none).
- `tools/grid-delivery-deck` builds a deck from a spec and the saved predictions of the accepted
  model, checking each prediction against its index. The predicted curves are staircases: each
  value is held for a step (about 100 fs near the event; per-source medians 16 to 371 fs, and
  some steps under 1 fs) and then jumps. Each jump is moved 1 fs after the previous point.
  Where steps are shorter than 1 fs these moves add up: in deck 1 they shift points by up to
  0.13 ps in source 0 and at most 0.003 ps in the others. The charge change is negligible
  (review r1 put its effect at about 0.2 µV on the grid). Curves are cut to the run window with
  interpolated end points. Droop and ngspice read the same deck, so the comparison is exact to
  the deck's curves, which follow the model's curves within those shifts.
- `tools/grid-delivery-reference` runs ngspice on a deck and keeps every computed point.
- `tests/grid_delivery_vs_ngspice.rs` compares Droop with that reference.

## The test deck

`fixtures/grid-delivery/deck-1.cir` (SHA-256 `7049eef9…`, from `spec-1.json`, `3c670ae0…`):

- An 8 × 8 mesh, 30 Ω segments, 10 Ω straps from the 1.8 V supply to row 0, 3 pF from each node
  to ground. The values are synthetic. They make the cell pulses give millivolts of droop with
  time constants of tens of picoseconds, which tests the time stepping. They are not a real
  chip's grid.
- 16 sources, one per event from all five cells: events 0, 1 (inverter), 2, 5, 9 (NAND2), 10, 17,
  25, 33 (MUX2), 34, 35 (clock buffer) and 36, 48, 60, 72, 83 (flip-flop). For event e the case
  is `4e + 2(e mod 2) + ⌊e/2⌋ mod 2` of the November 10 held-out predictions. Source j sits at
  row 3 + (j mod 5), column 3j mod 8, with its event at 0.2 + 0.12 j ns. The run lasts 3 ns.
  Event charges are about 1e-15 to 3e-13 C. Source 1's early activity begins about 16 ps
  before the run starts, so the starting DC point already includes part of its current; both
  solvers start from that same DC point.
- Droop uses 1 ps steps (3,001 samples). The reference uses ngspice 47, trapezoidal integration,
  reltol 1e-7, abstol 1e-14, vntol 1e-11 and a 0.02 ps maximum step, as week-one did.

The grid was chosen from Droop-only runs, before any reference existed. For a first-order method
the difference between 2 ps and 1 ps runs estimates the 1 ps error. On this grid that estimate
was 0.20 of the tolerance below for peak droop and 0.24 for the waveform, with 14.5 mV largest
droop and 42 gated nodes. Two other drafts showed the lowest point jumping 87 ps and 846 ps
between those runs, because a node sees several dips of nearly equal size.

## Frozen rules

- Reference validity: ngspice runs the deck as written and again with the maximum step halved.
  The reference is valid only if both agree within 1 µV at every node's minimum and every 1 ps
  sample. Otherwise the result is INVALID; no rule changes.
- Gated nodes: week-one's rule, droop at least 10% of the largest reference droop.
- Tolerance per node: week-one's, the larger of 2% of the reference droop and 50 µV.
- PASS needs, on every gated node: the peak droop error within the tolerance, and every 1 ps
  sample of the waveform within the tolerance of the reference (linear interpolation of
  ngspice's points onto the same grid).
- Peak time is reported, not gated: with several similar dips per node its time is not a stable
  measure. The waveform rule still catches timing errors, since a shifted edge shows up as a
  voltage error.
- Order: commit the deck, tools, rules and the comparison test (disabled) first; then make the
  reference once; then enable the test unchanged. A FAIL or INVALID is reported as it is.

## What a pass would support

Droop delivers the accepted model's current curves into its RC solver and matches converged
ngspice within week-one's tolerance on this synthetic grid. It would not show accuracy on a real
chip grid, with package inductance, for other cells or activity patterns, or the speed of large
runs.

## Simple Explanation

Droop can now use a cell's real current curve as a load on the power grid, not just a simple
pulse. To check it, both Droop and a trusted simulator solve the same test grid with 16 cell
currents, and Droop must match within the limits used in week one. The limits were fixed before
the simulator's answer existed.
