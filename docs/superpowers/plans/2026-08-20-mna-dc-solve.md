# MNA Stamping and DC Solve Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Parse the frozen gate fixtures and solve their DC operating point, matching ngspice to near machine precision.

**Architecture:** A SPICE-subset parser produces a `Netlist` of typed elements over an interned node table. An MNA builder stamps that netlist into a sparse matrix — node-voltage unknowns plus one current unknown per voltage source — and solves it with `faer`'s sparse LU. Capacitors are open circuits at DC and are skipped. This is day 2 of the week-1 gate; no transient stepping is built here.

**Tech Stack:** Rust 1.97.1, `faer` 0.24.4 (features `sparse`, `sparse-linalg`; pure Rust, no C toolchain), ngspice 47 as the reference oracle.

**Spec:** [`docs/superpowers/specs/2026-08-20-gate-contract.md`](../specs/2026-08-20-gate-contract.md)

## Global Constraints

- **The frozen fixtures are evidence. Never edit** `fixtures/a_single_node.cir`, `fixtures/b_mesh10x10.cir`, `fixtures/generate_mesh.py`, `fixtures/c_cpu/analyze.tcl`, or `fixtures/gate-reference.txt`. Derived files go in `fixtures/dc/`.
- **Supported elements only** (spec §1): resistors, grounded capacitors, independent current sources, independent voltage sources. Anything else is an **error**, never a silent approximation.
- **One stimulus shape** (spec §2): the trapezoidal `PULSE(i_initial i_peak delay rise fall width period)`.
- Ground is the node literally named `0`, and is always `NodeId(0)`.
- Branch names must never contain `codex`, `claude`, or `agent` in any case. Use `mna-dc-solve`.
- No unwrap-on-user-input. Parse failures return typed errors naming the offending line number.
- **This task builds no transient stepping, no heatmap, no UI, no thermal.** Spec §8.

### Why the DC tolerance here is far tighter than the gate's 2%

The gate allows 2% because backward Euler makes real discretization error over
time. **A DC solve has no timestep and no discretization error.** Both ngspice
and Droop solve the same linear system exactly, so they must agree to
roughly machine precision. The day-2 check is therefore **1e-9 V absolute**.
Passing at 2% here would prove nothing and would hide stamping sign errors.

---

### Task 1: Cargo scaffold and the DC reference data

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`
- Create: `fixtures/dc/generate_dc.py`
- Create (generated): `fixtures/dc/a_single_node_dc.cir`, `fixtures/dc/b_mesh10x10_dc.cir`, `fixtures/dc/dc-reference.txt`

**Interfaces:**
- Consumes: nothing.
- Produces: `fixtures/dc/dc-reference.txt`, whitespace-separated `fixture node voltage_volts`, consumed by Task 4.

- [ ] **Step 1: Create the crate**

```toml
# Cargo.toml
[package]
name = "droop"
version = "0.1.0"
edition = "2021"
rust-version = "1.97"

[dependencies]
faer = { version = "0.24.4", default-features = false, features = ["std", "linalg", "sparse", "sparse-linalg"] }
```

```rust
// src/lib.rs
pub mod mna;
pub mod netlist;
pub mod parse;
```

Create empty `src/netlist.rs`, `src/parse.rs`, `src/mna.rs` so this compiles.

- [ ] **Step 2: Write the DC netlist generator**

It rewrites the frozen fixtures into DC form: every `PULSE(...)` becomes its
peak current, and the transient analysis becomes an operating point. It reads
the frozen files and never writes to them.

```python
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
    out += [".op", ".control", "op"]
    out += [f"print v({n})" for n in seen]
    out += [".endc", ".end", ""]
    (HERE / out_name).write_text("\n".join(out))
    return seen

def reference(cir):
    txt = subprocess.run(["ngspice", "-b", str(HERE / cir)],
                         capture_output=True, text=True).stdout
    vals = {}
    for m in re.finditer(r"^v\((\S+)\)\s*=\s*([-\d.eE+]+)", txt, re.M):
        vals[m.group(1)] = float(m.group(2))
    return vals

rows = ["# PowerScope DC (constant-current limit) reference values",
        "# Derived from the frozen fixtures by generate_dc.py. NOT gate evidence.",
        "# Columns: fixture  node  voltage_volts", "#"]
for tag, src, out in [("A", "a_single_node.cir", "a_single_node_dc.cir"),
                      ("B", "b_mesh10x10.cir", "b_mesh10x10_dc.cir")]:
    derive(src, out)
    vals = reference(out)
    if not vals:
        sys.exit(f"ngspice produced no operating point for {out}")
    for n in sorted(vals):
        rows.append(f"{tag} {n:<8} {vals[n]:.12e}")
(HERE / "dc-reference.txt").write_text("\n".join(rows) + "\n")
print(f"wrote dc-reference.txt: {len(rows)-4} node voltages")
```

- [ ] **Step 3: Generate and hand-check fixture A**

Run: `cd fixtures/dc && python3 generate_dc.py`

Fixture A must be exactly checkable: 0.1 A through 0.5 Ω is a 50 mV drop, so
`v(n1)` must be 1.75 V and `v(vdd)` must be 1.8 V.

Run: `grep '^A ' fixtures/dc/dc-reference.txt`
Expected: `v(vdd)` = 1.8, `v(n1)` = 1.75 to at least 9 decimal places.

**If n1 is not 1.75, stop.** The derivation is wrong; do not continue.

- [ ] **Step 4: Confirm the frozen fixtures were not touched**

Run: `git status --short fixtures/`
Expected: only `fixtures/dc/` appears. If any frozen file shows as modified,
restore it with `git checkout -- <file>` and find out why.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml src/ fixtures/dc/
git commit -m "Add crate scaffold and derive DC reference from frozen fixtures"
```

---

### Task 2: Netlist types and the SPICE-subset parser

**Files:**
- Modify: `src/netlist.rs`, `src/parse.rs`
- Test: inline `#[cfg(test)]` modules in both

**Interfaces:**
- Consumes: nothing from Task 1 but the crate layout.
- Produces:
  - `netlist::NodeId` = `usize`, ground is `0`
  - `netlist::Pulse { i_initial, i_peak, delay, rise, fall, width, period: f64 }` with `fn at(&self, t: f64) -> f64`
  - `netlist::Element` enum: `Resistor { name: String, a: NodeId, b: NodeId, ohms: f64 }`, `Capacitor { name, a, b, farads }`, `CurrentSource { name, pos, neg, pulse: Pulse }`, `VoltageSource { name, pos, neg, volts }`
  - `netlist::Netlist { elements: Vec<Element>, node_names: Vec<String> }` with `fn node_count(&self) -> usize` and `fn node_id(&self, name: &str) -> Option<NodeId>`
  - `parse::parse(src: &str) -> Result<Netlist, ParseError>`

- [ ] **Step 1: Write the failing tests for `Pulse::at`**

```rust
// in src/netlist.rs
#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_a_pulse() -> Pulse {
        // PULSE(0 0.1 200p 100p 100p 300p 2n)
        Pulse { i_initial: 0.0, i_peak: 0.1, delay: 200e-12, rise: 100e-12,
                fall: 100e-12, width: 300e-12, period: 2e-9 }
    }

    #[test]
    fn pulse_is_flat_before_the_delay() {
        assert_eq!(fixture_a_pulse().at(0.0), 0.0);
        assert_eq!(fixture_a_pulse().at(199e-12), 0.0);
    }

    #[test]
    fn pulse_ramps_linearly_then_holds_then_falls() {
        let p = fixture_a_pulse();
        assert!((p.at(250e-12) - 0.05).abs() < 1e-15, "mid-rise");
        assert!((p.at(400e-12) - 0.10).abs() < 1e-15, "plateau");
        assert!((p.at(650e-12) - 0.05).abs() < 1e-15, "mid-fall");
        assert!((p.at(800e-12) - 0.00).abs() < 1e-15, "returned to rest");
    }

    #[test]
    fn pulse_repeats_each_period() {
        let p = fixture_a_pulse();
        assert!((p.at(400e-12 + 2e-9) - 0.10).abs() < 1e-15);
    }
}
```

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --lib pulse`
Expected: FAIL — `Pulse` does not exist.

- [ ] **Step 3: Implement the types**

```rust
// src/netlist.rs
pub type NodeId = usize;
pub const GROUND: NodeId = 0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    pub i_initial: f64,
    pub i_peak: f64,
    pub delay: f64,
    pub rise: f64,
    pub fall: f64,
    pub width: f64,
    pub period: f64,
}

impl Pulse {
    /// Current at time `t`, following ngspice PULSE semantics: hold at
    /// `i_initial` until `delay`, ramp over `rise`, hold `i_peak` for `width`,
    /// ramp down over `fall`, then rest until the period repeats.
    pub fn at(&self, t: f64) -> f64 {
        let t = if self.period > 0.0 && t >= self.delay {
            self.delay + (t - self.delay) % self.period
        } else {
            t
        };
        let rise_end = self.delay + self.rise;
        let flat_end = rise_end + self.width;
        let fall_end = flat_end + self.fall;
        if t < self.delay {
            self.i_initial
        } else if t < rise_end {
            let f = (t - self.delay) / self.rise;
            self.i_initial + f * (self.i_peak - self.i_initial)
        } else if t < flat_end {
            self.i_peak
        } else if t < fall_end {
            let f = (t - flat_end) / self.fall;
            self.i_peak + f * (self.i_initial - self.i_peak)
        } else {
            self.i_initial
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Resistor { name: String, a: NodeId, b: NodeId, ohms: f64 },
    Capacitor { name: String, a: NodeId, b: NodeId, farads: f64 },
    CurrentSource { name: String, pos: NodeId, neg: NodeId, pulse: Pulse },
    VoltageSource { name: String, pos: NodeId, neg: NodeId, volts: f64 },
}

#[derive(Debug, Clone, Default)]
pub struct Netlist {
    pub elements: Vec<Element>,
    pub node_names: Vec<String>,
}

impl Netlist {
    pub fn node_count(&self) -> usize { self.node_names.len() }
    pub fn node_id(&self, name: &str) -> Option<NodeId> {
        self.node_names.iter().position(|n| n == name)
    }
}
```

Guard against a zero `rise` or `fall` producing a division by zero: if
`self.rise == 0.0` the `t < rise_end` branch cannot be entered, because
`rise_end == self.delay` and the first branch already returned. The same holds
for `fall`. No extra check is needed, but do not reorder these branches.

- [ ] **Step 4: Run to verify it passes**

Run: `cargo test --lib pulse`
Expected: 3 tests PASS.

- [ ] **Step 5: Write the failing parser tests**

The `run` case is the one that matters most: it sits inside `.control` and
starts with `r`, so a parser that dispatches on the first letter without
tracking control blocks will read it as a malformed resistor.

```rust
// in src/parse.rs
#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist::Element;

    #[test]
    fn parses_each_supported_element() {
        let net = parse("Vdd vdd 0 DC 1.8\nRs  vdd n1 0.5\nCn  n1  0  500p\n\
                         Il  n1  0  PULSE(0 0.1 200p 100p 100p 300p 2n)\n").unwrap();
        assert_eq!(net.elements.len(), 4);
        assert!(matches!(net.elements[1], Element::Resistor { ohms, .. } if ohms == 0.5));
        assert!(matches!(net.elements[2], Element::Capacitor { farads, .. } if farads == 500e-12));
    }

    #[test]
    fn ground_is_node_zero() {
        let net = parse("Rs a 0 1.0\n").unwrap();
        assert_eq!(net.node_id("0"), Some(0));
    }

    #[test]
    fn skips_control_blocks_so_run_is_not_read_as_a_resistor() {
        let net = parse("Rs a 0 1.0\n.control\nrun\nmeas tran vmin MIN v(a)\n.endc\n.end\n").unwrap();
        assert_eq!(net.elements.len(), 1, "only the resistor is an element");
    }

    #[test]
    fn understands_engineering_suffixes() {
        assert_eq!(value("500p").unwrap(), 500e-12);
        assert_eq!(value("2n").unwrap(), 2e-9);
        assert_eq!(value("1.5").unwrap(), 1.5);
        assert_eq!(value("2meg").unwrap(), 2e6);
        assert_eq!(value("1e-7").unwrap(), 1e-7);
    }

    #[test]
    fn rejects_unsupported_elements_rather_than_ignoring_them() {
        let err = parse("L1 a 0 1n\n").unwrap_err();
        assert!(format!("{err}").contains("line 1"), "error names the line: {err}");
    }

    #[test]
    fn parses_both_frozen_fixtures() {
        let a = parse(&std::fs::read_to_string("fixtures/a_single_node.cir").unwrap()).unwrap();
        assert_eq!(a.elements.len(), 4);
        let b = parse(&std::fs::read_to_string("fixtures/b_mesh10x10.cir").unwrap()).unwrap();
        // 1 supply + 10 straps + 180 mesh resistors + 100 caps + 5 loads
        assert_eq!(b.elements.len(), 296);
        assert_eq!(b.node_count(), 102, "100 mesh nodes + vdd + ground");
    }
}
```

- [ ] **Step 6: Run to verify they fail**

Run: `cargo test --lib parse`
Expected: FAIL — `parse` and `value` do not exist.

- [ ] **Step 7: Implement the parser**

```rust
// src/parse.rs
use crate::netlist::{Element, Netlist, Pulse};
use std::fmt;

#[derive(Debug)]
pub struct ParseError { pub line: usize, pub message: String }

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}
impl std::error::Error for ParseError {}

/// Parse an engineering-notation value: `500p`, `2n`, `2meg`, `1.5`, `1e-7`.
pub fn value(s: &str) -> Result<f64, String> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(head) = s.strip_suffix("meg") {
        return head.parse::<f64>().map(|v| v * 1e6).map_err(|e| e.to_string());
    }
    let mult = match s.chars().last() {
        Some('t') => 1e12, Some('g') => 1e9,  Some('k') => 1e3,
        Some('m') => 1e-3, Some('u') => 1e-6, Some('n') => 1e-9,
        Some('p') => 1e-12, Some('f') => 1e-15,
        _ => 1.0,
    };
    let head = if mult == 1.0 { &s[..] } else { &s[..s.len() - 1] };
    head.parse::<f64>().map(|v| v * mult).map_err(|e| e.to_string())
}

pub fn parse(src: &str) -> Result<Netlist, ParseError> {
    let mut net = Netlist::default();
    net.node_names.push("0".to_string());          // ground is always NodeId 0
    let mut in_control = false;

    for (i, raw) in src.lines().enumerate() {
        let lineno = i + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('*') { continue; }
        let lower = line.to_ascii_lowercase();

        if lower.starts_with(".control") { in_control = true; continue; }
        if lower.starts_with(".endc") { in_control = false; continue; }
        // Everything inside .control is interactive commands, not elements.
        // Without this, `run` would be dispatched as a resistor.
        if in_control || line.starts_with('.') { continue; }

        let tok: Vec<&str> = line.split_whitespace().collect();
        let err = |m: String| ParseError { line: lineno, message: m };
        if tok.len() < 4 {
            return Err(err(format!("expected at least 4 fields, got {}", tok.len())));
        }
        let name = tok[0].to_string();
        let kind = name.chars().next().unwrap().to_ascii_uppercase();

        let mut id = |net: &mut Netlist, n: &str| -> usize {
            match net.node_names.iter().position(|x| x == n) {
                Some(k) => k,
                None => { net.node_names.push(n.to_string()); net.node_names.len() - 1 }
            }
        };
        let a = id(&mut net, tok[1]);
        let b = id(&mut net, tok[2]);

        let element = match kind {
            'R' => Element::Resistor { name, a, b, ohms: value(tok[3]).map_err(&err)? },
            'C' => Element::Capacitor { name, a, b, farads: value(tok[3]).map_err(&err)? },
            'V' => {
                // `Vdd vdd 0 DC 1.8` or `Vdd vdd 0 1.8`
                let v = if tok[3].eq_ignore_ascii_case("dc") {
                    tok.get(4).ok_or_else(|| err("DC with no value".into()))?
                } else { tok[3] };
                Element::VoltageSource { name, pos: a, neg: b, volts: value(v).map_err(&err)? }
            }
            'I' => {
                let rest = tok[3..].join(" ");
                let inner = rest.trim().strip_prefix("PULSE(").or_else(|| rest.trim().strip_prefix("pulse("))
                    .and_then(|r| r.strip_suffix(')'))
                    .ok_or_else(|| err(format!("only PULSE sources are supported, got `{rest}`")))?;
                let p: Vec<f64> = inner.split([' ', ',']).filter(|s| !s.is_empty())
                    .map(|s| value(s).map_err(&err)).collect::<Result<_, _>>()?;
                if p.len() != 7 {
                    return Err(err(format!("PULSE needs 7 parameters, got {}", p.len())));
                }
                Element::CurrentSource { name, pos: a, neg: b, pulse: Pulse {
                    i_initial: p[0], i_peak: p[1], delay: p[2],
                    rise: p[3], fall: p[4], width: p[5], period: p[6] } }
            }
            other => return Err(err(format!(
                "unsupported element `{other}` -- spec section 1 allows only R, C, I, V"))),
        };
        net.elements.push(element);
    }
    Ok(net)
}
```

- [ ] **Step 8: Run to verify they pass**

Run: `cargo test --lib`
Expected: all parser and pulse tests PASS. The `parses_both_frozen_fixtures`
test reads real files, so run it from the repository root.

- [ ] **Step 9: Commit**

```bash
git add src/netlist.rs src/parse.rs
git commit -m "Add netlist types and SPICE-subset parser for the gate fixtures"
```

---

### Task 3: MNA stamping and the DC solve

**Files:**
- Modify: `src/mna.rs`
- Test: inline `#[cfg(test)]` module

**Interfaces:**
- Consumes: `netlist::{Element, Netlist, NodeId}`, `parse::parse`.
- Produces: `mna::solve_dc_at(net: &Netlist, t: f64) -> Result<Vec<f64>, MnaError>`, returning node voltages indexed by `NodeId` with index 0 (ground) always exactly `0.0`.

- [ ] **Step 1: Write the failing tests**

Two circuits whose answers are computable by hand, then the real fixture A.

```rust
// in src/mna.rs
#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    #[test]
    fn resistive_divider_splits_the_supply() {
        // 1.8 V across two equal resistors: the midpoint sits at 0.9 V.
        let net = parse("V1 vdd 0 DC 1.8\nR1 vdd mid 1.0\nR2 mid 0 1.0\n").unwrap();
        let v = solve_dc_at(&net, 0.0).unwrap();
        let mid = net.node_id("mid").unwrap();
        assert!((v[mid] - 0.9).abs() < 1e-12, "got {}", v[mid]);
    }

    #[test]
    fn current_source_drops_voltage_across_the_series_resistance() {
        // 0.1 A drawn through 0.5 ohm is a 50 mV drop: 1.8 - 0.05 = 1.75 V.
        let net = parse("V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\n\
                         I1 n1 0 PULSE(0 0.1 0 1p 1p 1n 2n)\n").unwrap();
        let v = solve_dc_at(&net, 500e-12).unwrap();   // on the plateau
        let n1 = net.node_id("n1").unwrap();
        assert!((v[n1] - 1.75).abs() < 1e-12, "got {}", v[n1]);
    }

    #[test]
    fn capacitors_are_open_circuits_at_dc() {
        // Adding a capacitor must not change the DC answer at all.
        let base = parse("V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\n\
                          I1 n1 0 PULSE(0 0.1 0 1p 1p 1n 2n)\n").unwrap();
        let with_c = parse("V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\nC1 n1 0 500p\n\
                            I1 n1 0 PULSE(0 0.1 0 1p 1p 1n 2n)\n").unwrap();
        let a = solve_dc_at(&base, 500e-12).unwrap();
        let b = solve_dc_at(&with_c, 500e-12).unwrap();
        let n1a = base.node_id("n1").unwrap();
        let n1b = with_c.node_id("n1").unwrap();
        assert!((a[n1a] - b[n1b]).abs() < 1e-15);
    }

    #[test]
    fn ground_is_exactly_zero() {
        let net = parse("V1 vdd 0 DC 1.8\nR1 vdd 0 1.0\n").unwrap();
        assert_eq!(solve_dc_at(&net, 0.0).unwrap()[0], 0.0);
    }

    #[test]
    fn solves_frozen_fixture_a_at_its_plateau() {
        let src = std::fs::read_to_string("fixtures/a_single_node.cir").unwrap();
        let net = parse(&src).unwrap();
        let v = solve_dc_at(&net, 400e-12).unwrap();      // plateau: 300ps..600ps
        let n1 = net.node_id("n1").unwrap();
        assert!((v[n1] - 1.75).abs() < 1e-12, "got {}", v[n1]);
    }
}
```

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test --lib mna`
Expected: FAIL — `solve_dc_at` does not exist.

- [ ] **Step 3: Implement the stamping and solve**

Sign conventions, stated once because sign errors here are the most likely bug
and the hardest to spot: the system is `G v = i`, where `i` is current
**injected into** a node. A SPICE current source `I name pos neg value` drives
current from `pos` through the source to `neg`, so it **removes** current from
`pos` and adds it to `neg`.

```rust
// src/mna.rs
use crate::netlist::{Element, Netlist};
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::Mat;

#[derive(Debug)]
pub enum MnaError {
    Singular(String),
    Build(String),
    ZeroResistance(String),
}

impl std::fmt::Display for MnaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MnaError::Singular(m) => write!(f, "matrix is singular: {m}"),
            MnaError::Build(m) => write!(f, "could not build matrix: {m}"),
            MnaError::ZeroResistance(n) => write!(f, "resistor {n} has zero resistance"),
        }
    }
}
impl std::error::Error for MnaError {}

/// Solve the DC operating point with every current source evaluated at `t`.
///
/// Capacitors are open circuits at DC and contribute nothing. Unknowns are the
/// non-ground node voltages followed by one branch current per voltage source.
pub fn solve_dc_at(net: &Netlist, t: f64) -> Result<Vec<f64>, MnaError> {
    let n_nodes = net.node_count();
    let n_v = net.elements.iter()
        .filter(|e| matches!(e, Element::VoltageSource { .. })).count();
    let n_unknown = n_nodes - 1;            // ground is not an unknown
    let dim = n_unknown + n_v;
    if dim == 0 { return Ok(vec![0.0; n_nodes]); }

    let mut trip: Vec<Triplet<usize, usize, f64>> = Vec::new();
    let mut rhs = vec![0.0f64; dim];
    // Matrix row/col for a node: ground has none, others shift down by one.
    let idx = |k: usize| k - 1;
    let mut v_seen = 0usize;

    for e in &net.elements {
        match e {
            Element::Capacitor { .. } => {}     // open circuit at DC
            Element::Resistor { name, a, b, ohms } => {
                if *ohms == 0.0 { return Err(MnaError::ZeroResistance(name.clone())); }
                let g = 1.0 / ohms;
                // faer sums duplicate triplets, which is exactly what stamping needs.
                if *a != 0 { trip.push(Triplet::new(idx(*a), idx(*a), g)); }
                if *b != 0 { trip.push(Triplet::new(idx(*b), idx(*b), g)); }
                if *a != 0 && *b != 0 {
                    trip.push(Triplet::new(idx(*a), idx(*b), -g));
                    trip.push(Triplet::new(idx(*b), idx(*a), -g));
                }
            }
            Element::CurrentSource { pos, neg, pulse, .. } => {
                let i = pulse.at(t);
                if *pos != 0 { rhs[idx(*pos)] -= i; }
                if *neg != 0 { rhs[idx(*neg)] += i; }
            }
            Element::VoltageSource { pos, neg, volts, .. } => {
                let k = n_unknown + v_seen;
                v_seen += 1;
                if *pos != 0 {
                    trip.push(Triplet::new(idx(*pos), k, 1.0));
                    trip.push(Triplet::new(k, idx(*pos), 1.0));
                }
                if *neg != 0 {
                    trip.push(Triplet::new(idx(*neg), k, -1.0));
                    trip.push(Triplet::new(k, idx(*neg), -1.0));
                }
                rhs[k] = *volts;
            }
        }
    }

    let a = SparseColMat::<usize, f64>::try_new_from_triplets(dim, dim, &trip)
        .map_err(|e| MnaError::Build(format!("{e:?}")))?;
    let b = Mat::from_fn(dim, 1, |r, _| rhs[r]);
    let lu = a.sp_lu().map_err(|e| MnaError::Singular(format!("{e:?}")))?;
    let x = lu.solve(&b);

    let mut v = vec![0.0; n_nodes];
    for k in 1..n_nodes { v[k] = x[(idx(k), 0)]; }
    Ok(v)
}
```

- [ ] **Step 4: Run to verify they pass**

Run: `cargo test --lib`
Expected: all tests PASS, including `solves_frozen_fixture_a_at_its_plateau`.

If the divider test returns 1.8 or 0.0 instead of 0.9, the voltage-source
stamp has a sign error. If the current-source test returns 1.85 instead of
1.75, the current-source sign is inverted — it is injecting rather than drawing.

- [ ] **Step 5: Commit**

```bash
git add src/mna.rs
git commit -m "Add MNA stamping and sparse DC solve"
```

---

### Task 4: Cross-check both fixtures against ngspice

**Files:**
- Create: `tests/dc_vs_ngspice.rs`

**Interfaces:**
- Consumes: `parse::parse`, `mna::solve_dc_at`, `fixtures/dc/dc-reference.txt`.
- Produces: the day-2 evidence artifact `docs/benchmarks/results/2026-08-20-dc-cross-check.txt`.

- [ ] **Step 1: Write the failing integration test**

```rust
// tests/dc_vs_ngspice.rs
use droop::{mna::solve_dc_at, parse::parse};
use std::collections::HashMap;

/// A DC solve has no timestep and so no discretization error: both tools solve
/// the same linear system exactly. The gate's 2% budget exists for backward
/// Euler and does not apply here. Anything looser than this would hide a
/// stamping sign error.
const TOL_VOLTS: f64 = 1e-9;

fn reference(tag: &str) -> HashMap<String, f64> {
    let txt = std::fs::read_to_string("fixtures/dc/dc-reference.txt")
        .expect("run fixtures/dc/generate_dc.py first");
    txt.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| { let f: Vec<&str> = l.split_whitespace().collect();
                          (f.len() == 3 && f[0] == tag).then(|| (f[1].to_string(), f[2].parse().unwrap())) })
        .collect()
}

fn check(tag: &str, path: &str, t: f64) -> (usize, f64, String) {
    let net = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let v = solve_dc_at(&net, t).unwrap();
    let refs = reference(tag);
    assert!(!refs.is_empty(), "no reference rows for fixture {tag}");
    let (mut worst, mut worst_node) = (0.0f64, String::new());
    let mut report = String::new();
    for (node, expected) in &refs {
        let id = net.node_id(node).unwrap_or_else(|| panic!("{node} missing from {path}"));
        let err = (v[id] - expected).abs();
        report += &format!("{tag} {node:<8} ref={expected:.12e} got={:.12e} err={err:.3e}\n", v[id]);
        if err > worst { worst = err; worst_node = node.clone(); }
    }
    (refs.len(), worst, report + &format!("{tag} worst {worst:.3e} V at {worst_node}\n"))
}

#[test]
fn dc_solve_matches_ngspice_on_both_synthetic_fixtures() {
    let (na, wa, ra) = check("A", "fixtures/a_single_node.cir", 400e-12);
    let (nb, wb, rb) = check("B", "fixtures/b_mesh10x10.cir", 400e-12);

    std::fs::create_dir_all("docs/benchmarks/results").unwrap();
    std::fs::write("docs/benchmarks/results/2026-08-20-dc-cross-check.txt",
        format!("# PowerScope DC cross-check against ngspice 47\n\
                 # Constant-current limit, sources evaluated on the pulse plateau (t=400 ps).\n\
                 # Tolerance {TOL_VOLTS:.0e} V absolute -- a DC solve has no discretization error.\n\
                 # fixture A: {na} nodes, fixture B: {nb} nodes\n#\n{ra}{rb}")).unwrap();

    assert!(wa < TOL_VOLTS, "fixture A worst error {wa:.3e} V exceeds {TOL_VOLTS:.0e}");
    assert!(wb < TOL_VOLTS, "fixture B worst error {wb:.3e} V exceeds {TOL_VOLTS:.0e}");
}
```

- [ ] **Step 2: Run to verify it fails**

Run: `cargo test --test dc_vs_ngspice`
Expected: FAIL — either the reference file is missing, or the errors exceed
tolerance. **A pass at this point would mean the test is not testing anything;
confirm you saw it fail.**

- [ ] **Step 3: Make it pass**

If Tasks 2 and 3 are correct this should already pass once
`fixtures/dc/generate_dc.py` has been run. If fixture B fails while fixture A
passes, the bug is in mesh topology handling, not in the element stamps —
fixture A exercises only one resistor. Check that duplicate triplets are being
summed rather than overwritten, since every interior mesh node receives a
diagonal contribution from four separate resistors.

- [ ] **Step 4: Run to verify it passes**

Run: `cargo test`
Expected: all unit and integration tests PASS.

Then read the evidence file and confirm the errors are near machine precision,
not merely under tolerance:

Run: `tail -3 docs/benchmarks/results/2026-08-20-dc-cross-check.txt`
Expected: worst-case errors around 1e-12 V or smaller for both fixtures.

- [ ] **Step 5: Strip absolute paths from the evidence and commit**

AGENTS.md requires that measurement artifacts carry no absolute paths or
session identifiers. Confirm, then commit:

```bash
grep -c '/Users/' docs/benchmarks/results/2026-08-20-dc-cross-check.txt   # expect 0
git add tests/dc_vs_ngspice.rs docs/benchmarks/results/
git commit -m "Cross-check DC solve against ngspice on both synthetic fixtures"
```

---

## After the plan

Day 2's definition of done, from AGENTS.md:

1. Independent review by an agent that did not write the code — Codex
   `gpt-5.6-sol` at high effort. This is substantive implementation, so review
   is **not** optional.
2. Address findings, re-run `cargo test`, and record the output.
3. Update `AGENTS.md`: mark day 2 done, and record the sparse-solver decision.
   The guide currently lists the solver crate as deliberately undecided,
   pending a benchmark. `faer` 0.24.4 is chosen **provisionally** for days 2–3
   on the grounds that it is pure Rust with no C toolchain on ARM macOS; the
   benchmark that settles it belongs at day-4 scale, on fixture C, where the
   matrix is roughly a thousand times larger. Record it as provisional, not settled.
4. Refresh the Graphify graph only after review closes — the post-commit hook
   handles code, so no manual step should be needed.

## Self-review notes

- **Spec coverage.** This plan implements spec §1 (element set, with unsupported
  elements erroring), §2 (`PULSE` only), and the DC half of §6 fixtures A and B.
  It deliberately does **not** touch §3 timestep, §4 transient reference, or §5
  droop metric — those are day 3 — nor fixture C, which is day 4. Spec §5.4 is
  untouched here.
- **Type consistency.** `solve_dc_at` is the single entry point used in Task 3's
  tests and Task 4's integration test; `Pulse::at` is used by both the parser
  tests and the solver; `node_id` returns `Option<NodeId>` everywhere.
- **Known gap, deliberate.** The DC reference generator relies on ngspice's
  `print` output format. If `generate_dc.py` produces an empty reference it
  exits with an error rather than writing an empty file, so Task 4 cannot
  silently pass against no data.
