# First whole-CPU droop estimate (November 10–11, 2026)

An estimate, not a validated number. Design and every change made while building it:
[cpu-droop-design.md](../../../development/cpu-droop-design.md). A first version of this folder
(commit `08bf91322`) reported 11.4 mV; independent review r1 showed that came from rough pulses
far too narrow for lightly loaded cells, and this version replaces it.

## Result

The 8-bit CPU running its built-in virtual-memory demo (222 cycles at 10 MHz, 444 clock edges)
dips its VDD grid by at most **6.9 mV**. Every rising clock edge reaches 6.87 mV at the same
place: (96.1, 424.3) µm, 0.83 ns after the edge, the supply pin of `clkbuf_6_8_0_clk`, a
`clkbuf_16` clock buffer whose current comes from the accepted cell-current model. Every falling
edge reaches 5.93 mV at `clkload2`, a clock-balancing inverter (`clkinv_16`) that uses a rough
pulse. Rough-modelled clock cells reach 5.4 to 5.9 mV, 14 to 21% below the worst. On `clkbuf_16`,
the nearest modelled cell, the rough triangles give 0.55 to 1.11 times the model's peak, so those
spots may be low, and a rough clock cell could still turn out to be the worst place once step 5
models them. The clock network repeats every cycle, so the worst dip does not change with what the
program does. Program activity changes each rising edge's charge (91 to 131 pC) but stays below
the clock peaks. `droop-map.svg` shows the largest dip per 8.5 µm square: many spots of a few mV
at clock cells across the die, on a background of tenths of a millivolt.

## How much rests on validated currents

- 67% of the charge comes from the accepted model (`34d48aab`): `clkbuf_16` clock buffers (54%)
  and `edfxtp_1` flip-flops (13%). 33% comes from rough triangles built from the library's power
  tables, mostly the other flip-flop type `dfrtp_1` (22%), `bufinv_16` clock-balancing inverters
  (3.5%) and `buf_4` buffers (1.8%).
- Rough triangles, measured on the five modelled cells (`step1-rough-vs-model.json`, in-sample for
  the width rule):
  - when the output switches, charge is off by a median 23% (90% within 58%), the peak is a median
    1.10 times the model's (90% within 1.47, worst 2.06) and lands a median 170 ps away;
  - when no output switches (most of them flip-flop clock toggles), charge is off by a median
    112% (90% within 346%) while the peak is a median 0.72 times the model's (90% within 4.3,
    worst 10.6).
- Review r1 measured flip-flop clock toggles at this CPU's own slews and loads: rough charge is
  2.3 to 2.8 times the model's. The charge split and the 1.65 mA average current (about 3 mW) are
  therefore biased high on the rough side; with `dfrtp_1` corrected by that factor the model share
  would be nearer 77% and the average nearer 1.4 mA.

## Checks behind it

- The gate-level simulation matched the design code on all 222 cycles and ended at the
  documented fault (`step2-gate-level-check.json`).
- Grid capacitance is a stand-in (each node gets its cells' pin capacitance, 101 pF in all).
  Halving or doubling it moves the worst dip by under 0.15% (6.86997 and 6.86992 mV, against
  6.86996 mV), because the dip is set by grid resistance.
- Every 10 ns window ends within 0.06 µV of where it started, so no current is cut off.
- Accepted-model curves were used at any in-range point; at the 336 held-out points they reproduce
  the saved predictions' accumulated charge within 5.1e-14 relative.
- Fixed while building: half adders' two outputs first shared one too-narrow triangle (a false
  31.9 mV dip), and output triangles twice the output transition wide made unloaded clock cells
  set a false 11.4 mV worst dip. Both are described in the design note.

## Limits

- Most cell types (141 of 146), about two thirds of the cells and a third of the charge use rough
  currents.
- The supply is ideal at the grid's 4,360 top-metal connection points; drop above them (straps,
  pads, package) is not included. Only VDD is modelled: no ground bounce, no inductance.
- Switching comes from a zero-delay simulation timed by static timing; replaying a cell's inputs
  in arrival order creates some glitches at that cell, but glitches are not passed on to other
  cells. Every recorded event is used, including the 1.1% of model events that have another
  event on the same node within 2 ns.
- The grid capacitance is a stand-in, and leakage is left out. The page table is loaded at
  start-up as the FPGA build does; the built chip cannot do that.
- Nothing here is compared with a transistor-level reference; that is step 6. Step 5 is to model
  `dfrtp_1` and the clock-balancing inverters (`bufinv_16`, `clkinv_16`) carefully.

## Files

`summary.json` (numbers above), `edges.csv` (every edge), `droop-map.svg`, `events-summary.json`
(2,255,042 switching events, 1,233,818 with model curves and 1,021,224 rough, which become
1,021,466 rough pulses because 242 half-adder events have two), `step1-rough-vs-model.json`,
`step2-gate-level-check.json` and `run-record.json` (fingerprints of every input and of the large
intermediate files kept outside git).

## Simple Explanation

On every clock tick the chip's supply dips by about 6 to 7 mV, worst at one clock buffer, with
other clock cells close behind. The clock network causes the dip, not the program. That buffer's current comes from our checked cell
model, but a third of all current still uses rough estimates, and nothing here has been compared
with a full transistor-level simulation yet, so this remains a first estimate.
