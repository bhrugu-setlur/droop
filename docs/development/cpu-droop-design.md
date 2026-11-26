# First whole-CPU droop estimate (design, November 10, 2026)

Status: built and run (approved November 10: "you have my ok"). Result: worst VDD dip 6.9 mV;
see [the estimate](../benchmarks/results/2026-11-10-cpu-droop-estimate-1/result.md). The user
approved the direction on November 10 ("proceed with this. you can choose a program to run on the
cpu") and running OpenROAD in Docker.

## Goal

Produce Droop's first end-to-end estimate of supply droop for the real CPU: which cells switch,
when, how much current each draws, where it enters the power grid, and the resulting voltage dip.
It covers steps 1 to 4 of the plan. Step 5 (upgrade the cells that matter most) and step 6 (check
a small block against transistor-level ngspice) come later. The result is an estimate, labelled
as such; it is not validated against a reference.

## Fixed inputs

- CPU: the 8-bit CPU in `~/dev/cpu-design` at commit `9a831a3`. Gate netlist `6_final.v`
  (`861852dd…`, 14,103 cells of 146 types; the same file the five-cell design counted), layout
  `6_final.def` (`8f0f09f1…`; 1.09 × 1.09 mm, 127,881 fill, 15,879 tap and 173 diode cells, no
  decoupling capacitors), clock constraint `constraint.sdc` (`5cd66eac…`, 100 ns period).
- Program: the virtual-memory demo `program.mem` (`eae26c6e…`). The flow reads this file into
  the instruction ROM at synthesis, and the file predates the July 17–18 build, so it should be
  the only program the built chip can run without a rebuild; step 2's check confirms it. It
  walks page tables, flushes the TLB after a page-table write, remaps, then faults on purpose
  (PC `0D`, address `40`, R3 = `5A`) and freezes. It exercises the CPU, caches, MMU and TLB.
- Cell library: SKY130 HD typical, 1.8 V, 25 C (`sky130_fd_sc_hd__tt_025C_1v80.lib`,
  `ec0e1067…`), the same bytes inside the OpenROAD image and in the five-cell evidence.
- OpenROAD: Docker image `openroad/orfs:latest`, id `sha256:1671dead…`, run through
  `tools/openroad`. Only containers this work starts are touched.
- Cell currents: accepted model `34d48aab` for its five cells, inside its calibrated slew and
  load range; library power tables for everything else.

## Step 1: rough currents for any cell

The library gives, for each input-to-output arc, the internal energy per switch as a table over
input slew and output load, plus the output transition time and leakage per input state. It
gives no current shapes. For one switching event:

- Charge drawn from the supply = internal energy / 1.8 V, plus output load × 1.8 V when the
  output rises (that charge also comes from the supply). Leakage adds a constant current.
- Shape: a triangle starting at the input's 50% crossing, as wide as twice the output
  transition time, with that charge. Negative internal energy (which the library allows) gives
  a negative triangle.
- Events the library does not describe (an input change with no output change in a cell without
  a matching power arc) get only their table energy if one exists, otherwise zero, and are
  counted.

How rough it is gets measured, not assumed: compare these pulses with the ngspice references of
the November 10 held-out run (336 points over the five cells; their raw traces are kept) and
report charge, peak current and timing errors. This is a description of the stand-in, with no
pass mark; its numbers set the warning that goes with every result.

## Step 2: which cells switch, and when

- Generate simple logic models for the 146 cell types from the library's own `function`,
  flip-flop and latch descriptions, so the method works for any library. No external download.
- Simulate the gate netlist with Icarus Verilog, zero delay, 100 ns clock, from reset until the
  fault freezes the CPU plus 10 idle cycles. Record every net change.
- Check: the gate-level run must reproduce the existing design-code simulation of the same
  program cycle for cycle (PC, halt/fault, registers, fault address). Any difference stops the
  work until it is explained.
- Limits: zero delay means no glitches; each net changes at most once per clock edge. Timing
  comes from step 3.

## Step 3: wiring, timing and the power grid

In OpenROAD (Docker), from the layout:

- Extract wire resistance and capacitance with the platform's `rcx_patterns.rules`.
- Run timing analysis with the library, the clock constraint and the extracted wiring. Keep, for
  every cell pin, its slew, its output load and its arrival time after the clock edge.
- Write the VPWR power grid as a resistor network with each cell's attachment node, as fixture C
  did (`write_pg_spice`, which gives resistance only).
- Grid capacitance: with no decap cells, the grid's own capacitance is small and not given by
  these tools. The first version uses an explicit stand-in: each node gets the summed library
  pin capacitance of the cells attached to it. Results are repeated with that capacitance halved
  and doubled, and the spread is reported.
- Only VPWR is modelled. Ground bounce on VGND is out of scope for this step.

## Step 4: combine and solve

- Each recorded input change becomes one event: cell, input, edge, the other inputs' states and
  the stored bit, at clock edge + its arrival time, with its slew and load.
- Five-cell events inside the model's range use the accepted model's curve. Everything else uses
  step 1's triangle. Changes the model forbids (two inputs at once, events too close together)
  use the triangle and are counted.
- Currents are summed per grid node. The clock period (100 ns) is far longer than the grid's
  settling time, so each clock edge is solved on its own: a 10 ns window at 1 ps steps, starting
  from the steady state. The tool checks that the grid has settled by the end of every window.
- Outputs, per clock edge and overall: worst droop and where, a map of droop across the chip,
  the cells contributing most, and the share of charge coming from the accepted model versus the
  rough pulses. This share decides which cells step 5 should upgrade.

## Changes made while building (November 10)

The user approved the design ("you have my ok"). These points differ from, or add to, the text
above:

- Energy reading (step 1). The library's falling-output energies are negative, so the formula
  above (internal energy plus C·V² on rising edges) does not fit. The library removes half of
  C·V² from every output edge. Supply charge is therefore (internal energy + ½·C·V²) / 1.8 V on
  each output edge. Against the accepted model this halves the median relative charge error on
  output-switching events (23% against 49%; worst cases 568% against 22,352%).
- Step 1 compares against the accepted model's 336 saved predictions, which matched the ngspice
  references within the frozen limits, rather than re-reading 44 GiB of raw ngspice traces.
- Pulse width (changed after review r1). A triangle as wide as twice the output transition was
  far too narrow for lightly loaded cells: the 39 unloaded clock-balancing inverters (`bufinv_16`)
  got 48 ps spikes and set the first run's 11.4 mV worst dip, although they take about 165 ps to
  switch. An output's triangle now runs from the input's crossing until the output has finished
  switching: the arc's delay plus its output transition, with the arc chosen by timing sense. On
  step 1's output-switching cases the rough-to-model peak ratio moves from median 1.43 (90% within
  4.30, worst 6.28) to median 1.10 (1.47, 2.06), and from 2.77 to 1.02 for loads under 5 fF. Events
  that change no output keep a width of twice the input slew; their peaks are a median 0.72 of the
  model's (90% within 4.3, worst 10.6). Charges are unchanged. This rule was chosen on the five modelled cells, so step 1's
  figures for it are in-sample.
- Step 2. The design code loads the data memory's page table (`F0`–`FF`) at start-up, as the FPGA
  build does at configuration; the built chip has no such loading. The gate-level test bench loads
  the same 16 entries, and all other storage starts at 0. With that, the gate-level run matched
  the design code on all 222 cycles, ending at the documented fault (PC `0D`, address `40`,
  R3 `5A`), which also confirms the ROM holds this program.
- Step 3 follows `tools/export_fixture_c.tcl`: filler and tap cells get zero power so the grid
  writer works. Tie-cell outputs without a net are skipped. The VDD grid has 255,045 nodes and
  4,360 supply connections.
- Step 4. Signals arrive up to 8.6 ns after an edge, so windows are 10 ns as designed. Pins on
  the reset path have no timing (it is a false path) and keep their zero-delay time; the reset
  release itself (1,703 events, 10 ns after its edge) falls outside its window and is left out.
- Accepted-model curves at any in-range slew and load come from a new read-only function with
  the same interpolation as the acceptance code; at the 336 held-out points it reproduces the
  saved predictions' accumulated charge within 5.1e-14 relative. Each event's current is integrated
  exactly onto the 1 ps steps. The solver gained a per-step load hook and a streaming run; one
  factorization serves all windows, which are solved on parallel threads.
- Rough pulses for cells with two outputs (the CPU's 35 half adders) first put both outputs'
  charge into one triangle as narrow as the faster output's, which made a false 12.7 mA spike and
  a 31.9 mV dip. Each changing output now gets its own triangle (its charge and its transition);
  single-output cells are unchanged, and so are step 1's results. The 61 affected edges were
  solved again; the other 383 edges' events are byte-for-byte the same.
- Leakage (picoamperes per cell) is left out.
- Not built: the design's rule that changes the model forbids (two inputs at once, events too close
  together) use the triangle. Every event is used as recorded; 1.1% of model events (0.9% of model
  charge) have another event on the same grid node within 2 ns.
- Liberty expressions follow its precedence (inversion, XOR, AND, OR); no function in the CPU's 146
  cell types mixes XOR and AND, so the generated models did not change.
- The supply is ideal at the grid's 4,360 top-metal connection points; drop above them (straps,
  pads, package) is not included.
- Every edge's worst droop turned out to be the same clock-network peak, so "the 20 worst edges"
  would be 20 copies of one pattern. The map and the capacitance sensitivity runs instead use the
  10 rising edges with the most charge (the busiest program activity) and 2 falling edges. The
  map is the largest droop per grid node over those 12 edges; a batch of solved edges keeps only
  its combined per-node maxima, so the map comes from this separate run.

## Checks

- Unit tests with synthetic data for each new piece: library tables, pulse charge, model
  generation, event classification, node summing. Default tests never launch ngspice, Docker,
  Icarus runs on the real CPU, or OpenROAD.
- The gate-level versus design-code check in step 2, and the settling check in step 4.
- Every run records its inputs' fingerprints, so the estimate can be repeated exactly.
- One independent code review before merging, as usual.

## What the result will and will not show

It will show an end-to-end droop estimate for this CPU running this program, which cells and
places drive it, and how much of it rests on validated cell currents. It will not be a
validated droop number: about two thirds of the cells use rough currents, there are no glitches,
the grid capacitance is a stand-in, and only VPWR is modelled. Step 6 is the check against a
trusted simulator.

## Simple Explanation

We run your CPU's built-in demo program in a detailed simulation that records every part that
switches. We measure its wiring and power grid with the layout tool, give each switch a current
pulse (exact for our five modelled parts, rough for the rest), and let Droop work out the voltage
dip. The answer is a first estimate that shows where the dip is worst and which parts to model
carefully next.
