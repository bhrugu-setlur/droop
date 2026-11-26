# Multiplexer charge-tolerance calibration revision

**Rejected as a standalone fix:** the wider screen failed 27/2/4 on the unchanged
smooth-current budget (1.028254 microamps > 1 microamp). Do not use this candidate
for an official restart. The software review established implementation correctness,
not numerical sufficiency. The combined candidate is documented in
[the isolated-crossing revision](calibration-isolated-crossing-timing.md).

This calibration-only candidate addresses run 44 failures at event 13 / slew 0 / load 4
and event 27 / slew 2 / load 0. The user requested implementation alongside separate
runtime improvements; the next official run is deferred until both are ready.
No held-out references are generated and no pass limit is changed.

The original multiplexer setting (CHGTOL 4e-22 C) produced a levels1/2 smooth-current
difference of 1.768056 microamps at 13/0/4 and a levels0/1 difference of 1.017800
microamps at27/2/0, exceeding the existing 1 microamp budget. Adaptive numerical
sampling changes the represented current shape. A timing-alignment prototype was
explored but is not included: changing the numerical setting alone passed both
original cases under the unchanged comparator.

Both 2e-22 C and 8e-22 C passed the initial two-condition pilots, with 18 native
calls each. The wider 2e-22 C screen then failed 13/0/0 on its one-sided jump-current
comparison. That candidate was rejected and its screen stopped after 84 calls
and 9 complete conditions (8 passed, 1 failed). Partial work and rejected evidence
are retained. The 8e-22 C candidate passed 13/0/0 in a separate 9-call probe.

The candidate fixture is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-mux-charge8-provisional.json`,
SHA-256 `7dd4f144af628b32bdedb7acf58da5462409b8da4e3773bc8af95216bcd44b0b`.
Its policy is `nand_klu_charge4e20_mux_charge8_edf_charge2_v4`. Only multiplexer
CHGTOL changes, from 4e-22 C to 8e-22 C at all three refinement levels. NAND remains
KLU/4e-20 C, the flip-flop SPARSE/2e-22 C, and other cells SPARSE/4e-22 C. This is a
fixed cell policy, not a retry or an outcome-dependent setting. An increased
simulator charge tolerance is not a relaxed comparison threshold; the resulting
traces must still pass every original convergence check.

Physical inputs, waveforms, auxiliary knots, integration method, timesteps,
current/voltage tolerances, iteration limits, resource bounds, discontinuity
handling and all numerical/acceptance limits are unchanged. Existing profiles
retain their exact behavior. A previous profile's review cannot authorize this
new hash.

Synthetic tests compare 882 decks: all 84 event classes at the center plus the
full load rows at 13/slew0 and 27/slew2, each with three roles and three levels.
Only the multiplexer CHGTOL token may differ from the prior NAND4e-20 profile.
Tests also check exact bytes, unchanged limits, per-cell runtime observations and
review binding. Default tests launch no simulator. The full software check passed:
1,104 Rust tests and 30 Python tests (13 Rust tests ignored, 3 Python tests skipped),
plus formatting and whitespace checks.

Validation is in progress: the three passing probe conditions are complemented
by an 80-condition/720-call screen covering the previously screened multiplexer
coordinates and both affected load rows. Saved traces will be checked against
the exact candidate profile with diagnostic overrides disabled. A successful
screen establishes sampled calibration convergence, not full-grid success or
held-out model accuracy.

Before official use, combine the separately implemented runtime changes, check
the final source and exact profile, prepare the required clean build and independent
measurement review, and pass actual resource/readiness admission. Do not reuse
run 44's consumed label or its old profile approval. Final held-out acceptance
still requires its separately frozen contract and explicit user approval.
