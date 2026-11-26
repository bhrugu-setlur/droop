# Droop

Droop works out how much a chip's power and ground wires sag and bounce each
time its clock ticks. It is a Rust solver built for the
[8-bit CPU](https://github.com/bhrugu-setlur/cpu-design) I laid out in SKY130,
and at the chip's worst spots it matches transistor-level simulation within
limits set in advance.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/edge-237-dark.svg">
  <img src="docs/images/readme/edge-237-light.svg" alt="Animation of clock edge 237 on the CPU's die, 0.6 to 2.4 ns after the edge. Switching cells flash across the die and the whole-chip ground current bursts to 290 mA when the clock reaches 3,824 flip-flops. Later, place2595 and its two neighbours switch, and the squeeze at place2595 peaks at 15.65 mV.">
</picture>

## Why chips droop

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/droop-dark.svg">
  <img src="docs/images/readme/droop-light.svg" alt="Animation of a cell between a power wire at 1.8 V and a ground wire at 0 V. A clock edge makes it switch; current flows from the power wire through the cell into the ground wire. The power wire dips, the ground wire bounces up, and the cell is squeezed by the sum.">
</picture>

Every cell sits between a power wire (VDD) and a ground wire (VSS). When a
clock edge makes thousands of cells switch at once, their current runs through
these thin, resistive wires: the power wire dips, the ground wire bounces, and
each cell is squeezed by the sum. A squeezed cell switches late.

## How Droop works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/flow-dark.svg">
  <img src="docs/images/readme/flow-light.svg" alt="Five steps: wires (two grids of 255,000 points from the layout), switching (who switches and when on each of 444 edges), currents (a pulse for every switch), solve (10,000 steps of 1 ps per edge and wire), worst spots (dip, bounce and squeeze for every cell).">
</picture>

Droop takes one clock edge at a time. The CPU's demo program gives 444 of them;
edge 237, replayed at the top, has the highest traced squeeze.

**1. Wires.** OpenROAD extracts both grids from the routed layout: about
255,000 points each, joined by resistors and fed from 4,360 points on the top
metal. Each point also gets a small capacitance.

**2. Switching.** A gate-level simulation of the CPU running its demo says which
cells switch on each edge, and static timing says when. On edge 237, 6,619
cells switch 7,295 times.

**3. Currents.** Each switch draws a short pulse of current from VDD and pushes
one into VSS. Its shape depends on the cell, which input changed, how fast, and
the load. Droop takes each pulse from the best source it has:

| Source | Share of the charge, VDD / VSS |
| --- | --- |
| A calibrated model of five common cells | 78% / none |
| Transistor-level tables for the other cells | 18% / 95% |
| Rough triangles from the cell library | 4% / 5% |

**4. Solve.** The grid obeys

$$C\frac{dv}{dt} + Gv = i(t)$$

where $G$ holds the wires' conductances, $C$ the capacitances and $i(t)$ the
summed pulses. Droop steps it forward with backward Euler:

$$\left(G + \frac{C}{\Delta t}\right) v_{n+1} = \frac{C}{\Delta t}\, v_n + i_{n+1}$$

The matrix on the left never changes, so Droop factors it once and reuses it for
all 10,000 steps of 1 ps. One edge on one wire takes about a minute on six
cores.

**5. Worst spots.** Every point keeps its largest dip or bounce over all edges.
A cell's squeeze is its dip plus its bounce at the same moment, so Droop traces
both over time for the 200 cells most at risk.

## Checked against transistor-level simulation

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/checks-dark.svg">
  <img src="docs/images/readme/checks-light.svg" alt="Left: five layers of checks, all passed: the grid solver on 3 test networks, the five-cell current model on 336 of 336 held-out points, currents fed into the grid on 42 of 42 nodes, the other cells' tables on 202 of 202 held-out points, and 57 plus 28 cells around the worst spots. Right: ngspice against Droop at the worst spots: dip 6.79 against 6.85 mV, bounce 16.22 against 15.40 mV, squeeze 16.40 against 15.65 mV, each inside the frozen 10% limit.">
</picture>

Each check froze its limits and inputs before it ran, and ran once. From the
current model on, Droop's predictions were saved before the reference
simulations were made.

## The answer for the CPU

| | Droop | Where |
| --- | ---: | --- |
| Power dip | 6.87 mV | a `clkbuf_16` clock buffer, every rising edge |
| Ground bounce | 15.40 mV | `place2595`, a `buf_12` driving a 400 fF net |
| Squeeze, highest traced | 15.65 mV | `place2595`, edge 237 |

Over all 444 edges, each cell's squeeze is capped by its worst dip plus its
worst bounce. That puts the chip's worst squeeze between 15.65 and 18.80 mV,
about 1% of the 1.8 V supply. The [final report](docs/FINAL_REPORT.md) has the
full answer and what each check supports.

## See it

The [chip viewer](docs/benchmarks/results/2026-11-26-cpu-droop-estimate-6/viewer.html)
is one offline page: download it and open it in a browser. It shows the whole
chip map, the worst spots and every traced cell's voltages over time.

## Try it

You need Rust 1.97 or newer, Python 3 and Git.

```sh
./tools/check focused parse::tests   # the parser tests
./tools/check full                   # formatting, every test, whitespace
```

The checks never launch ngspice, Docker or measurement runs. About 255 tests
read private SKY130 inputs that are not in git and skip themselves without them
([development checks](docs/development/checks.md)). A chip run also needs large
inputs kept outside git; the [chip design](docs/development/cpu-droop-design.md)
and its step notes describe the workflow.

## Limits

- Simulation, not silicon: every check compares with ngspice on the SKY130 models.
- One workload (the demo program, 222 cycles) and one corner (typical, 1.8 V, 25 °C).
- No package or bond wires; the supply points are ideal.
- About 4–5% of the charge still comes from rough triangles.
- The grid extraction was never checked independently; both sides of every check share it.

## Repository map

| Path | Contents |
| --- | --- |
| [`src/`](src/) | SPICE parser, DC and transient solvers, the cell-current model |
| [`tools/cpu_droop/`](tools/cpu_droop/) | The chip workflow: events, solves, squeeze, viewer |
| [`tools/cell_char/`](tools/cell_char/) | Transistor-level current tables |
| [`fixtures/`](fixtures/) | Test circuits and saved references |
| [`docs/`](docs/README.md) | Designs, results and the final report |
| [`tools/readme_figures.py`](tools/readme_figures.py) | Draws this page's figures from estimate 6 |

## Licence

Droop is under the [MIT licence](LICENSE). The SKY130 files that its
cell-current runs copied from SkyWater and OpenROAD are left out of the public
repository; [SKY130 files](docs/sky130-files.md) lists them and where to get them.
