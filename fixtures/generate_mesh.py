#!/usr/bin/env python3
"""Generate fixture B: a 10x10 resistive mesh with per-node decoupling
capacitance, ideal supply straps along the top edge, and pulsed current loads.

This mirrors the structure of a real on-chip power delivery network: a regular
grid of metal segments fed from straps on one edge, with switching cells pulling
transient current from interior nodes.

The emitted netlist is the frozen fixture. This script exists for provenance;
regenerating it must reproduce fixtures/b_mesh10x10.cir byte for byte.
"""

N = 10                 # nodes per side
R_SEG = 1.0            # ohm, per mesh segment
R_STRAP = 0.2          # ohm, top-edge strap to the ideal supply
C_NODE = 200e-12       # farad, decoupling capacitance per node
VDD = 1.8              # volt
I_PEAK = 20e-3         # ampere, per switching load
LOADS = [(7, 3), (7, 4), (8, 4), (8, 5), (9, 4)]   # (row, col), row 0 = strap edge
TD, TR, TF, PW, PER = "200p", "100p", "100p", "300p", "2n"
TSTOP = "1.5n"

def node(r, c):
    return f"n{r}_{c}"

lines = [
    "* PowerScope fixture B - 10x10 PDN mesh, transient droop",
    "* FROZEN 2026-08-20. Do not edit: this file is gate evidence.",
    f"* {N}x{N} mesh, R_seg={R_SEG} ohm, C_node={C_NODE*1e12:.0f} pF,"
    f" straps on row 0 via {R_STRAP} ohm, {len(LOADS)} loads x {I_PEAK*1e3:.0f} mA",
    "",
    f"Vdd vdd 0 DC {VDD}",
]

lines.append("")
lines.append("* Supply straps along the top edge (row 0)")
for c in range(N):
    lines.append(f"Rstrap{c} vdd {node(0, c)} {R_STRAP}")

lines.append("")
lines.append("* Horizontal mesh segments")
for r in range(N):
    for c in range(N - 1):
        lines.append(f"Rh{r}_{c} {node(r, c)} {node(r, c+1)} {R_SEG}")

lines.append("")
lines.append("* Vertical mesh segments")
for r in range(N - 1):
    for c in range(N):
        lines.append(f"Rv{r}_{c} {node(r, c)} {node(r+1, c)} {R_SEG}")

lines.append("")
lines.append("* Per-node decoupling capacitance")
for r in range(N):
    for c in range(N):
        lines.append(f"C{r}_{c} {node(r, c)} 0 {C_NODE*1e12:.0f}p")

lines.append("")
lines.append("* Pulsed switching loads")
for i, (r, c) in enumerate(LOADS):
    lines.append(
        f"Il{i} {node(r, c)} 0 PULSE(0 {I_PEAK} {TD} {TR} {TF} {PW} {PER})"
    )

lines.append("")
lines.append("* Converged reference: tightest tolerances, trapezoidal integration.")
lines.append("* The reference is NOT configured to imitate backward Euler --")
lines.append("* PowerScope must match the true solution, not a matching error.")
lines.append(".options method=trap reltol=1e-7 abstol=1e-14 vntol=1e-11 trtol=1")
lines.append(f".tran 0.02p {TSTOP}")
lines.append(".control")
lines.append("run")
lines.append("* Peak droop and its time at every mesh node. The full waveform is")
lines.append("* not dumped: it is hundreds of megabytes and the metric needs only")
lines.append("* these two numbers per node.")
for r in range(N):
    for c in range(N):
        # MIN reports the time of the minimum in its "at=" field, so a
        # separate WHEN measurement is unnecessary -- and WHEN is unreliable
        # on nodes that barely move, where there is no clean crossing.
        lines.append(f"meas tran vmin_{r}_{c} MIN v({node(r, c)}) from=0 to={TSTOP}")
lines.append(".endc")
lines.append(".end")

with open("b_mesh10x10.cir", "w") as f:
    f.write("\n".join(lines) + "\n")
print(f"wrote b_mesh10x10.cir: {N*N} nodes, "
      f"{N*(N-1)*2} mesh resistors, {N} straps, {len(LOADS)} loads")
