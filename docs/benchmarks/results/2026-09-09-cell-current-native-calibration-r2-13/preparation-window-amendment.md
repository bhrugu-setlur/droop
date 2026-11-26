# Calibration preparation and initial-state observation window

This scoped correction uses standing user authority to fix calibration blockers.
It requires the actual independent affected-contract review and a fresh exact
profile/build binding before measurement. Previous profiles and results retain
their meanings; legacy approval bytes are unchanged.

[Attempt 9](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-9/result.md)
completed 29 conditions but rejected a maximum-load NAND2 final static control.
After preparation, its output still changed by 2.196691 mV in physical 5–6 ns,
exceeding the unchanged 1 mV spread limit. At 7–8 ns the retained spread is
0.006322 mV. A read-only audit finds all 268 saved traces satisfy current/voltage
spread and drift limits at that later time; this is not a new native result.

For every event grid, move `preparation_settling_window` from [-5 ns,-4 ns] to
[-3 ns,-2 ns]. Move the shared `initial_control_recipe.settling_window` to the
same interval, so preparation and initial-state validation consistently observe
the settled state. Apply both changes uniformly to all event conditions and
controls. The new interval remains within the existing analysis window and
strictly before the widest measured input ramp plus its required crossing margin.
Profile validation checks that separation for every event.

Keep 1 microamp current spread/drift, 1 mV voltage spread/drift, logic thresholds,
all numerical comparison/reconstruction/model bounds, the final observation
window, input preparation moves, stimulus, native duration/options, grids and
resource caps unchanged. All 6,804 native decks must be byte-identical to the
preceding profile. Comparison revision 3, classification revision 2 and model
format 2 remain unchanged. No simulation is lengthened and no extra native
condition is added. Unmeasured conditions may still fail their unchanged checks.

Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-prepared-provisional.json`.
SHA-256 `c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff` (4,151,180 bytes). Exactly the 84 preparation windows and
one shared initial-control window change. Only these exact bytes gain admission;
altered or unknown marked profiles fail. No held-out references, Task 10, R3,
Docker, provisioning or final-4 work is included.
