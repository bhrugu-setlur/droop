# Calibration comparison revision 3: retain a passing raw comparison

This explicit scoped amendment is developed under the user's standing authority
to fix calibration blockers. It requires an independent affected-contract review
and a fresh exact build/profile binding before measurement. No earlier profile,
failed result or approval artifact changes meaning.

[Attempt 8](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-8/result.md)
passed all inverter cases but rejected a quiet NAND2 event because its coarser
trace had one detected jump while its finer traces had none. Native sampling split
a small current change into subthreshold increments. The unmodified raw traces
already agree within the original full-window 1 microamp limit (maxima 0.478151
and 0.440294 microamps). Classification topology alone caused this refusal.

For each adjacent refinement pair, revision 3 first computes the existing exact
piecewise-linear full-window raw current maximum, without time mapping or
reconstruction. If it is at most 1 microamp, use that original raw criterion.
Otherwise require the complete revision-2 one-sided comparison, including topology,
direction, time, smooth current, limit and amplitude checks at their existing
bounds. This is an explicit alternative current-comparison route, not a claim
that a raw pass proves every one-sided diagnostic. Reports label the chosen basis
`raw_full_window` or `one_sided`; unperformed jump comparisons are absent.

Every pair still must pass raw integrated-current/energy, endpoint, activity,
physical timing and control checks. Every event level's signature independently
retains the existing reconstruction and resampling gates, including all residual
charge. Model construction and interpolation are unchanged. A topology mismatch
above the raw current limit remains a failure. No comparison accepts a larger
raw maximum unless it passes the already reviewed one-sided route. The separate
held-out acceptance entry remains guarded.

Only the new profile marker `current_representation: "discontinuous-v3"` changes
from the preceding final-state-window profile. Native inputs/decks/options,
analysis/stability windows, grids, numerical bounds and resource caps are identical.
Jump classification remains revision 2 and the stored model format remains 2.
Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-raw-first-provisional.json`.
SHA-256 `26e3234c82f39634f9476ef19aed19c2c41274e916792c45b00f9a81834f333a` (4,151,180 bytes). Only these exact bytes gain the new route.
All earlier profiles retain their prior mandatory one-sided comparison semantics.
No held-out references, Task 10, R3, Docker, provisioning or final-4 are included.
