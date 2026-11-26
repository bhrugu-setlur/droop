# PowerScope week-1 gate contract

**Status: FROZEN 2026-08-20, before any solver code was written.**

This document is the pre-committed kill criterion described in
[`AGENTS.md`](../../../AGENTS.md). It exists to stop the project from spending a
semester on a solver whose foundation was never validated.

Nothing in this file may be changed after PowerScope produces its first result.
Not the thresholds, not the fixtures, not the compared nodes, not the metric.
Loosening a threshold after seeing a number is the exact failure this document
was written to prevent. If the gate fails on day 5, the project stops and the
work moves to TraceWeaver, per `docs/provenance/converged.md`.

Any change to this file before day 5 must be recorded in the Amendments section
with its date and reason, and any change at all after the first result invalidates
the gate.

---

## 1. Supported circuit elements

PowerScope v1 solves networks built from exactly these:

| Element | Form |
|---|---|
| Resistor | Two-terminal, constant, positive |
| Capacitor | Node to ground only |
| Independent current source | Grounded, time-varying, drawn from a node |
| Independent voltage source | Ideal, constant, the supply |

**Explicitly not supported.** Encountering any of these is an error, not a
silent approximation:

- Inductance of any kind. The network is resistive-capacitive.
- Floating or coupled capacitors — capacitance is node-to-ground only.
- Controlled sources of any kind.
- Any nonlinear element. Transistors are represented by their current
  waveform, never solved as devices.
- Time-varying resistance.

## 2. Current stimulus model

A single shape: the **trapezoidal pulse**, matching ngspice's `PULSE` source.

    PULSE(i_initial i_peak delay rise fall width period)

Every parameter is declared per source in the fixture. No other waveform is
supported in v1. Piecewise-linear stimuli derived from real switching activity
are v1 work *after* the gate; they are not gated here, because a stimulus model
cannot be validated by the same measurement that validates the solver.

**The stimulus is an input to this gate, not a subject of it.** The gate asks
one question: given identical networks and identical current waveforms, does
PowerScope compute the same voltages as ngspice? Whether those waveforms
resemble a real chip is a separate question this gate does not answer, and no
result from this gate may be presented as though it did.

## 3. Timestep policy

**Fixed timestep, h = 1 ps. No adaptive stepping in v1.**

The simulated window for both synthetic fixtures is 0 to 1.5 ns, giving 1500
steps. The step is uniform, so the system matrix is factored once and re-solved
at each step.

A fixed step also makes "time of peak within one timestep" a well-defined
1 ps window rather than a property of whatever the solver chose to do.

**Why 1 ps.** Backward Euler is first order: its error falls roughly in
proportion to the step. Measured on fixture A's RC with a 100 ps edge, the
converged peak droop is 38.17 mV. The error budget is 2% of that, about
0.76 mV. Estimated backward-Euler error is near 0.08 mV at h = 1 ps and near
0.8 mV at h = 10 ps. 10 ps would sit on top of the budget; 1 ps leaves roughly
a factor of ten of margin. The margin is deliberate, so that a gate failure
means the solver is wrong rather than the step being badly chosen.

## 4. Reference oracle

**ngspice 47** (Homebrew, native arm64, KLU) for fixtures A and B.
**OpenROAD PDNSim** `26Q3-528-g20d2d5c16e` via `tools/openroad` for fixture C.

The ngspice reference runs at its tightest practical tolerances with
trapezoidal integration:

    .options method=trap reltol=1e-7 abstol=1e-14 vntol=1e-11 trtol=1
    .tran 0.02p 1.5n

**The reference is deliberately not configured to imitate backward Euler.**
ngspice supports first-order Gear integration, which would let both tools make
the same discretization error and agree for the wrong reason. The reference is
instead run fine enough to have converged to the true answer, and PowerScope
must match *that*. This makes the gate harder to pass and is the point.

## 5. Error metric

Sections 5.1 to 5.3 define the metric for the **transient fixtures A and B**,
where ngspice gives full double-precision references at every node. Fixture C is
static, has a single gated quantity, and uses the separate rule in section 5.4.

## 5.1 Per-node quantities (fixtures A and B)

For each compared node, over the whole simulated window:

- **peak droop** = `v_supply - min(v_node(t))`, in volts.
- **time of peak** = the time at which that minimum occurs.

A node **passes** when both hold:

    |droop_powerscope - droop_reference|  <=  max(0.02 * droop_reference, 50e-6 V)
    |t_peak_powerscope - t_peak_reference| <=  1 timestep (1 ps)

The tolerance is **2% of the reference droop**, not 2% of the supply voltage.
On a 38 mV droop that is 0.76 mV. Measured against the 1.8 V supply it would be
36 mV, which a solver 70% wrong would still pass; that reading is rejected.

The **50 µV floor** exists only to stop rounding noise from failing a node that
barely moves. It is far below 2% of any gated droop in fixtures A and B, so on a
gated node the floor never binds. It does **not** apply to fixture C, where 2% of
the gated value is 24 µV — there the floor would *loosen* the tolerance by more
than twofold rather than suppress noise. See section 5.4.

## 5.2 Which nodes are gated (fixtures A and B)

An absolute floor alone is not enough. In fixture B the nodes beside the supply
straps droop about 20 µV, so a floor large enough to suppress noise would sit
above their entire signal and pass them automatically — the failure mode this
contract is built to avoid, reappearing inside the metric itself.

So the gated set is defined **relative to each fixture's own peak**:

> A node is gated when its reference droop is at least **10% of the largest
> reference droop in that fixture**.

Nodes below the threshold are still computed, still compared, and still written
to the report — they are simply not permitted to decide the gate. The report
must state how many nodes were gated and how many were not.

For fixture B this gates **49 of 100** nodes.

## 5.3 The gate criterion

The gate passes only if **every gated node in fixtures A and B passes both
conditions, and fixture C passes section 5.4.** The metric is the maximum error
across gated nodes, not the mean. One bad node fails the gate. There is no
averaging away a local error, because a local voltage collapse is precisely what
this tool exists to find.

## 5.4 Fixture C (static)

Fixture C gates one quantity, the worst-case IR drop, against PDNSim:

    |drop_powerscope - drop_pdnsim|  <=  0.02 * drop_pdnsim        (= 24 µV)

**No absolute floor and no timing condition.** No floor, because PDNSim reports
this value to three significant figures — about 0.1% quantization — so there is
no rounding noise to protect against, and a 50 µV floor would more than double
the allowed error. No timing condition, because PDNSim is a static solver and
there is no reference time of peak to compare against.

---

## 6. The fixtures

All three are frozen. The netlists in `fixtures/` are evidence and must not be
edited. Reference values are in [`fixtures/gate-reference.txt`](../../../fixtures/gate-reference.txt).

### Fixture A — single RC node

[`fixtures/a_single_node.cir`](../../../fixtures/a_single_node.cir)

One 1.8 V supply, 0.5 Ω series resistance, 500 pF node capacitance, one 100 mA
pulse (200 ps delay, 100 ps rise, 100 ps fall, 300 ps width). A closed-form
answer exists. Its purpose is diagnostic: if this fails, nothing downstream is
worth debugging.

| | Reference |
|---|---|
| Peak droop | 38.170 mV |
| Time of peak | 623.670 ps |
| Gated nodes | 1 of 1 |

### Fixture B — 10×10 PDN mesh

[`fixtures/b_mesh10x10.cir`](../../../fixtures/b_mesh10x10.cir), generated by
[`fixtures/generate_mesh.py`](../../../fixtures/generate_mesh.py)

100 nodes. 1 Ω per mesh segment, 180 mesh resistors, 200 pF per node. Ideal
supply along the top edge through 0.2 Ω straps, mirroring the met5 straps in
fixture C. Five 20 mA pulsed loads at interior nodes (7,3), (7,4), (8,4),
(8,5), (9,4), all sharing fixture A's pulse timing.

This is the fixture that actually tests the matrix assembly: multiple sources,
a real topology, and droop that varies across the grid.

| | Reference |
|---|---|
| Peak droop | 17.520 mV at node n8_4 |
| Time of peak | 627.350 ps |
| Droop range across the mesh | 0.020 mV to 17.520 mV |
| Gate threshold (10% of peak) | 1.752 mV |
| Gated nodes | 49 of 100 |

The generator exists for provenance. The **netlist** is the frozen artifact;
regenerating must reproduce it byte for byte.

### Fixture C — cpu_top, whole chip, static

[`fixtures/c_cpu/analyze.tcl`](../../../fixtures/c_cpu/analyze.tcl)

The complete sky130hd flow of the user's 8-bit CPU: 158,036 instances, 13,699
signal nets, 1094.22 µm square die, VDD and VSS special nets spanning met1
through met5. Read from
`~/dev/cpu-design/openroad/work/results/sky130hd/cpu8/base/6_final.def`.

This is a **static** comparison — the constant-current limit. PDNSim performs
no transient analysis, so nothing about time is gated here.

**Declared synthetic operating point.** The cpu-design SDC clocks this core at
10 MHz, where it draws 17.6 mW and the grid sags 72 µV. PDNSim's node voltage
file carries 1 µV resolution, so at that scale a 2% tolerance is 1.4 µV and the
comparison would be measuring the file's own quantization. Fixture C therefore
declares a 1 GHz clock and 0.5 global activity, which raises worst-case droop
to 1.20 mV.

**This is not a claim that cpu_top closes timing at 1 GHz. It does not.** The
PDN is a linear resistive network: scaling the load scales every node voltage
by the same factor, so the PowerScope-vs-PDNSim comparison is unchanged. The
frequency sets current magnitude and nothing else. Measured linearity, which is
what justifies this:

| Clock | Total power | Worst-case IR drop |
|---|---|---|
| 100 MHz | 53.6 mW | 120 µV |
| 500 MHz | 268 mW | 598 µV |
| 1 GHz | 536 mW | 1.20 mV |

**Layer and via resistance come from the platform's `setRC.tcl`,** not from the
tech LEF, which carries no via resistance at all — without it PDNSim aborts with
`[ERROR PSM-0021] Resistance map contains invalid values`. PowerScope's own
extractor must consume the same numbers, or the two tools are not solving the
same network and the comparison is meaningless.

**What is gated:** the **worst-case IR drop** only, within 2%. PDNSim reports it
to three significant figures, about 0.1% quantization, which is comfortably
inside the budget.

**What is reported but not gated:** the per-node voltages from PDNSim's CSV, all
158,036 of them. At 1 µV resolution against a 1.20 mV peak, 2% is 24 µV and
quantization is 1 µV — about 4% of the tolerance budget. That is fine for the
single worst-case number but too coarse to gate 158,036 individual nodes
honestly. The per-node distribution is recorded as diagnostic evidence, and any
report must state that it was not gated and why.

| | Reference |
|---|---|
| Total power | 5.36e-01 W |
| Worst-case IR drop | 1.20e-03 V |
| PDN connectivity | `check_power_grid`: all shapes on VDD connected |
| Gated quantity | worst-case IR drop, 1 value |

---

## 7. How the gate is run and decided

On day 5, from a **clean checkout**, with no uncommitted changes:

1. Regenerate all three reference sets from the frozen fixtures.
2. Run PowerScope against each fixture.
3. Emit one report per fixture: per-node reference droop, PowerScope droop,
   absolute error, percentage error, peak times, whether the node was gated,
   and pass/fail.
4. Publish **every** mismatch, including the ones that pass. A gate report that
   shows only failures hides how close the passes were.
5. Decide mechanically, per section 5.3. Every gated node in A and B passes and
   C passes section 5.4, or the project stops.

The harness is code with tests, not a script that prints numbers. No file may be
edited while it is producing evidence.

## 8. What this gate does not establish

Stating these plainly, because a passed gate will be tempting to over-claim:

- **Not** that the current stimulus resembles a real chip. Section 2.
- **Not** that PowerScope is accurate on any design other than these three.
- **Not** that it is fast, or that it scales. No runtime requirement is gated.
- **Not** signoff quality. There is no commercial reference to establish that.
- **Not** anything about transient behaviour on a real design — fixture C is
  static only.

A passed gate establishes exactly one thing: on these three networks, with these
stimuli, PowerScope's voltages match established tools within 2%.

## 9. Departures from AGENTS.md, and why

`AGENTS.md` requires that conflicts between the guide and fresh measurement be
documented rather than silently resolved. Two departures:

**The guide says day 4 uses a "tiny extracted design" and warns "do not attempt
a 545k-line DEF in week 1." Fixture C is the whole chip.** Two measurements
drove this. First, cost: the full DEF reads in 4 s, `check_power_grid` takes
2.6 s, and the full static solve takes 9.3 s, all under `linux/amd64` emulation
— 13 s end to end, not the multi-minute risk the guide anticipated. Second, and
more important, correctness: synthesis flattened the netlist, so DEF instance
names carry no hierarchy and no block can be cut out by name. A "small block"
could only be a geometric window of the die, whose cut edges would need
invented voltage sources standing in for the supply feed that used to be there.
A gate failure caused by an invented boundary condition would say nothing about
the solver. Using the whole chip removes that failure mode at a cost of nine
seconds.

**The guide's day-4 line is "map a synthetic activity pulse onto instances."
Fixture C is static only.** The gate criterion for the OpenROAD design is the
constant-current limit against PDNSim, and PDNSim cannot do transient analysis
— there is no oracle for a transient run on a real design. Transient work on
cpu_top remains day-4 exploration; it is simply not gated, and this contract
does not pretend otherwise.

## 10. Evidence behind the frozen numbers

Every number above was measured on 2026-08-20 before the contract was frozen,
not chosen by intuition:

- Emulated OpenROAD timings: DEF read 4 s, `check_power_grid` 2.6 s,
  `analyze_power_grid` 9.3 s.
- cpu_top at its real 10 MHz clock: 17.6 mW, 72 µV worst-case droop — the
  measurement that showed the design has almost no droop to measure, and forced
  the declared operating point in fixture C.
- Global activity is a weak lever: 0.1 to 0.5 activity moved worst-case droop
  only from 11.5 µV to 12.0 µV. Clock frequency is the effective one.
- Linearity across 100 MHz / 500 MHz / 1 GHz, tabulated in section 6.
- ngspice convergence on fixture A's RC, establishing the 38.17 mV reference and
  the 1 ps step.
- Fixture B droop distribution, establishing that 49 of 100 nodes clear the 10%
  gating threshold.

## Amendments

None. Any entry here must record its date and reason, and no entry may be added
after PowerScope produces its first result against these fixtures.
