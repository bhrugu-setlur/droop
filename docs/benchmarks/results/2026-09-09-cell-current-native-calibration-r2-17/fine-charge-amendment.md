# Calibration charge resolution at the classification scale

This provisional numerical-execution correction uses standing user authority to
fix calibration blockers. It requires one actual independent affected-contract/
code review of the finalized clean build, a fresh version-2 profile/runner binding,
and a new calibration label before native measurement. No pass limit changes.

[Attempt 14](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-14/result.md)
validated 117 conditions. Its finest event-13 MUX2 trace has two adjacent local-
slope candidates spanning 1.249953 fs; the fixed isolated-jump bound is 1 fs.
The other levels do not classify that internal transition as a jump. Original
raw maxima fail the 1 microamp bound, including differences above 1 microamp
near the internal transition away from input corners. Loosening classification
alone would not demonstrate a converged reference. All saved evidence stays
BLOCKED and unchanged.

## Calculation change

The existing charge tolerance schedule was dimensioned from 1 microamp times
the maximum timestep (1 ps at level zero), divided by ten. The current
representation now tries to resolve transitions at a much finer fixed 1 fs
estimation scale. The next provisional schedule instead uses 1 microamp times
1 fs divided by ten at level zero, halving with each refinement level:

| Level | CHGTOL (C) | Unchanged VNTOL (V) | Unchanged TRTOL |
| --- | --- | --- | --- |
| 0 | 1e-22 | 1e-6 | 1 |
| 1 | 5e-23 | 5e-7 | 1 |
| 2 | 2.5e-23 | 2.5e-7 | 1 |

This is a dimensional numerical starting point, not an analytical guarantee on
pointwise current error or jump shape. The [ngspice 47 manual, section 11.1.4](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
defines CHGTOL as its charge-tolerance setting; lowering it requests tighter
charge accuracy. The manual does not prescribe these experiment-specific values
or establish that they will resolve this transition. Relative tolerance may still
dominate error, and a tighter charge setting may fail to converge or hit existing
resource caps. Such outcomes remain terminal failures.

Earlier precision attempts combined tight charge settings with much tighter
Newton tolerances and failed at input corners. This profile retains the restored
original R2 RELTOL 1e-5 and ABSTOL 1e-12 at every level. It does not repeat that
combined change or claim the previous failure was caused by only one setting.

Keep native source/preparation/measurement waveforms, 1 ns preparation guard,
0–18 ns duration, 1/0.5/0.25 ps maximum timesteps, Gear integration, all windows,
grids, control/event/refinement/reconstruction limits, comparison revision 3,
classification revision 2, model version 2 and every resource cap unchanged.
Do not crop input corners, widen jump bands, smooth raw data, or loosen any
failure check. Every reference must be acquired and validated anew.

## Exact profile and checks

Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-fine-charge-provisional.json`.
SHA-256 `f7fa111fb0e2a5c5d0cc953574c1ce06ee3e3c0c338cea4cd5376c84fb66bef3`.
Size: 4,151,252 bytes. The sole JSON addition to the previous guard profile is
`charge_tolerances_c: [1e-22, 5e-23, 2.5e-23]`. Exact-profile validation, rendering
and observed-option verification must agree. Unknown/altered profiles, stale
reviews, or observed settings that differ from this schedule fail.

Software checks cover the full 6,804 rendered inventory: only the CHGTOL token
may change, while emitted input proofs and every other deck byte remain equal.
Observed-option tests require matching charge, voltage and truncation values at
all levels and reject changed settings or voltage-based truncation mode. Earlier
profiles retain their exact settings and semantics.

The sixth READY summary remains a historical prerequisite, not a measurement
of these numerical settings. Fresh calibration tests their validity. No held-out
reference, Task 10 acceptance, R3, Docker, source provisioning or final-4 action
is included, and no accuracy result follows from this software correction.
