# Calibration final-state observation window

This scoped correction uses the user's standing authority to fix calibration
blockers. An actual independent review and a fresh exact profile/build binding
remain required before measurement. Earlier profiles, results and approval bytes
keep their meanings.

[Attempt 7](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-7/result.md)
completed its twelfth event trace, but the maximum-load inverter fall was still
settling during the +4–5 ns final-state check. Its retained last nanosecond meets
the existing stability limits. This is a provisional calibration observation
window correction, not a change to any error tolerance or acceptance freeze.

Move only the shared `final_control_recipe.settling_window` from event-relative
[+4 ns, +5 ns] to [+7 ns, +8 ns], the last nanosecond of the existing analysis
window. Apply it uniformly to all 756 events and their controls. Preserve 1
microamp current spread/drift, 1 mV voltage spread/drift, logic thresholds and
all raw comparison, reconstruction, endpoint agreement and model limits.
Keep the input waveforms, native duration, options, sources, grids, inventories
and resource caps unchanged. All 6,804 rendered native decks must be identical
to the preceding profile. The exact profile binds the new observation window;
old profiles retain their original checks. Revision-2 local-slope comparison and
model version 2 remain unchanged. Original failed results remain failed.

Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-settling-provisional.json`.
SHA-256: `14909a6b48ee79b5bd816d93d351d9c374f80457f7617390437214e16279b711` (4,151,180 bytes).
Only this new hash gains admission and selects the same numerical options and
representation as its predecessor. Unknown or altered marked profiles fail.
No claim is made that every unmeasured condition will settle in this window.
No held-out, Task 10, R3, Docker, provisioning or final-4 work is included.

Development verification: the saved failed trace is rejected by the original
profile and passes the new production parser, reference validation and measurement
checks. A read-only audit of all 100 retained attempt-7 traces finds their current
and voltage spread/drift within the unchanged limits in the later window. That
audit is diagnostic evidence, not a new native proof or convergence result.
