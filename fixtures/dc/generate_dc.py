#!/usr/bin/env python3
"""Derive DC (constant-current limit) netlists from the frozen gate fixtures.

The frozen fixtures are transient. Day 2 solves only the DC operating point, so
this rewrites each PULSE source to its peak current and swaps .tran for .op.

These derived files are a development cross-check, NOT gate evidence. The gate
is defined solely by the frozen fixtures. Regenerate rather than hand-edit.
"""
import re, subprocess, sys, pathlib

HERE = pathlib.Path(__file__).resolve().parent
FIX = HERE.parent

def derive(src_name, out_name):
    src = (FIX / src_name).read_text()
    out, nodes = [], []
    for line in src.splitlines():
        s = line.strip()
        if s.startswith(".options"):
            out.append(s); continue
        if s.startswith((".tran", ".control", "run", "meas", ".endc", ".end")):
            continue
        # The frozen fixtures carry comments describing the *transient*
        # measurement (peak droop, its time, the full waveform not being
        # dumped). None of that means anything above a `.op` DC run, so
        # drop those comment lines rather than copy stale prose through.
        if s.startswith("*") and ("peak droop" in s.lower() or "waveform" in s.lower()):
            continue
        m = re.match(r"^(I\S*)\s+(\S+)\s+(\S+)\s+PULSE\(([^)]*)\)", s, re.I)
        if m:
            peak = m.group(4).split()[1]          # i_peak is the 2nd PULSE arg
            out.append(f"{m.group(1)} {m.group(2)} {m.group(3)} DC {peak}")
            continue
        out.append(line)
        m = re.match(r"^[RCV]\S*\s+(\S+)\s+(\S+)\s", s, re.I)
        if m:
            nodes += [n for n in m.groups() if n != "0"]
    seen = sorted(set(nodes))
    out += [".op", ".control", "set numdgt=12", "op"]
    out += [f"print v({n})" for n in seen]
    out += [".endc", ".end", ""]
    (HERE / out_name).write_text("\n".join(out))
    return seen

def reference(cir, seen):
    result = subprocess.run(["ngspice", "-b", str(HERE / cir)],
                            capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"ngspice failed with code {result.returncode} on {cir}:\n{result.stderr}")
    txt = result.stdout
    vals = {}
    for m in re.finditer(r"^v\((\S+)\)\s*=\s*([-\d.eE+]+)", txt, re.M):
        vals[m.group(1)] = float(m.group(2))

    if not vals:
        sys.exit(f"ngspice produced no operating point for {cir}")

    expected_count = len(seen)
    if len(vals) != expected_count:
        missing = set(seen) - set(vals.keys())
        sys.exit(f"ngspice incomplete for {cir}: expected {expected_count} nodes, got {len(vals)}. Missing: {missing}")

    return vals

rows = ["# PowerScope DC (constant-current limit) reference values",
        "# Derived from the frozen fixtures by generate_dc.py. NOT gate evidence.",
        "# Columns: fixture  node  voltage_volts", "#"]
for tag, src, out in [("A", "a_single_node.cir", "a_single_node_dc.cir"),
                      ("B", "b_mesh10x10.cir", "b_mesh10x10_dc.cir")]:
    seen = derive(src, out)
    vals = reference(out, seen)
    for n in sorted(vals):
        rows.append(f"{tag} {n:<8} {vals[n]:.12e}")
(HERE / "dc-reference.txt").write_text("\n".join(rows) + "\n")
print(f"wrote dc-reference.txt: {len(rows)-4} node voltages")
