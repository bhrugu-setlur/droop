# Calibration preparation guard

This provisional correction uses standing user authority to address calibration
blockers. It requires one actual independent affected-contract/code review of
the finalized clean build and a fresh version-2 binding before measurement.
Legacy approvals, profiles, consumed builds and results remain unchanged.

[Attempt 13](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-13/result.md)
validated 99 conditions, then failed the MUX2 event-11 final-control comparison.
Preparation ended at physical 1.9 ns and analysis began at 2 ns. At 2.014677 ns,
refinement levels differed by 1.382102 and 1.499088 microamps, exceeding the
unchanged 1 microamp limit. All nine native traces completed and passed parsing,
reference, measurement and per-level control checks. Later subwindow diagnostics
support a preparation-tail explanation but do not replace full-window checks or
relabel the failed run.

## Exact new protocol

The new profile adds only `preparation_guard_s: 1e-9`. This separates the quiet
interval after the last preparation input transition from the existing
`preparation_settle_s` used for move spacing and preparation ramp width. For
every calibration event and both controls, finish preparation one nanosecond
before analysis begins. This uniformly translates preparation input transitions
0.9 ns earlier. Its six-move maximum sequence fits before physical 1 ns, with
the first transition beginning near 0.49 ns. It does not need negative times.

Keep the 100 ps preparation move spacing and 10 ps ramp widths, logical sequence,
measured input transitions, 10 ns event origin, physical 0–18 ns native duration,
relative [-8,+8] ns analysis window, signature grids, initial/final observation
windows, native solver settings, all resource caps and every numerical pass limit.
Retain full-window raw control refinement and the existing event comparison,
classification and model versions. Do not omit early samples or introduce
control time alignment. Floating-point rendering may change the last bits of
translated preparation-corner values; the same linear ramps are retained.

One nanosecond is a provisional preparation margin, ten times the existing move
spacing, not a demonstrated settling guarantee for all cells/loads. Every new
native trace must still pass all preparation/control/refinement checks. Future
failures remain failures. This change uses calibration evidence only; it supplies
no held-out accuracy result and does not authorize Task 10 acceptance.

## Identity and verification

Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-guard-provisional.json`.
SHA-256: `53fc943aeb22f9ea58834677ecbc23a1c89276a0ed0145877f03d4c47d226962`.
Size: 4,151,208 bytes. Only this exact new profile enables the guard; unknown,
altered or inconsistently marked profiles fail. The previous prepared profile
retains its original 100 ps guard and rendering.

Software verification renders all 6,804 calls, checks each preparation translation
and nonnegative timing, bounds the last preparation transition, preserves all
measured source points and non-source deck lines, and exercises admission and
altered-profile refusals. Prior deterministic checks and evidence remain intact.

The sixth READY summary remains the exact historical admission prerequisite.
It did not test this new preparation timing. The fresh calibration run must
validate the changed traces; old proofs must never substitute for them. Bind the
new profile, reviewed clean implementation and built runner in a fresh version-2
record and use a new label. R3, Docker, provisioning, held-out references, Task 10
and final-4 remain excluded.
