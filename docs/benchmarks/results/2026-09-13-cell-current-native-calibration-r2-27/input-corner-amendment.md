# Current reconstruction revision 4: prescribed input corners

This explicit scoped amendment is developed under the user's authorized
[discontinuity revision](calibration-discontinuity-proposal.md) and standing
calibration-fix authority. An actual independent affected contract/code review
and fresh version-2 build/profile binding are required before new measurement.
Earlier profiles, failed results, raw traces and approval bytes retain their meaning.

[Attempt 18](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-18/result.md)
failed a 1.011628 microamp reconstructed limit comparison. Its sample-derived
cluster centers differ by 0.165910 fs on a curved recovery. This makes the
extrapolation evaluate different physical instants. A same-corner diagnostic
motivates correcting this estimation choice, without changing a numerical bound
or claiming the failed run passed.

For revision 4, derive stationary-to-ramp and ramp-to-stationary corners from the
validated emitted input waveform proof, subtracting the parsed trace's measured
alignment origin. A corner has exactly one adjacent constant-voltage segment;
interior ramp samples and the existing collinear breakpoint guards are not corners.
Require a finite measured origin; keep only interior analysis-window corners,
sort them, and merge identical times from simultaneous inputs. No current value
is used to choose or fit these source times.

Candidate selection remains revision 2's duration, increment and two local-slope
continuation tests. Grouping, the 64-jump cap and the 1 fs maximum cluster span
are unchanged. For each group [a,b], consider source-corner bands [c-h/2,c+h/2],
where h is the existing 1 fs estimator width. If no band intersects the group,
retain its original midpoint. If exactly one band intersects and contains the
entire group, use c as the reconstruction time. Multiple intersecting bands or
a group protruding from its associated band fail explicitly. Never widen a band,
create a candidate from a source corner alone, or clip a group's samples.

At the selected time use the unchanged linear extrapolation from samples at
plus/minus h/2 and h. Preserve all raw data outside the fixed plus/minus h/2
reconstruction interval. Account for the complete signed and absolute residual,
including overshoot, and enforce the unchanged 1e-19 C absolute residual limit.
These are bounded numerical estimates, not proof of exact instantaneous device
current or intrinsic discontinuities. Boundary and estimator-separation checks
remain mandatory.

Both refinement comparison and every independently reconstructed model signature
use this same definition. Revision 3's original full-window raw-first route
remains: above 1 microamp, require the complete one-sided comparison. Retain
1 microamp smooth, one-sided, amplitude and resampling limits; 100 fs jump-time
limit; all original raw integrated-current, charge, energy, voltage, timing,
endpoint and control checks; and all model size/resource caps. The model format
stays version 2 because it already stores explicit jump times and limits. Bilinear
prediction is unchanged; held-out acceptance remains guarded pending its separate
reviewed contract and authorization.

The exact profile is
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-corners-provisional.json`,
SHA-256 `0248aead6e10243fa352edd6c627d55adb4a892e6ce42c1374c94967650955d2`
(4,151,305 bytes). Its sole byte change from the coarse-charge profile is
`current_representation: "discontinuous-v4"`. Only this exact hash enables
source-corner anchoring. All 6,804 native decks, emitted waveforms and numerical
settings are unchanged. No held-out, Task 10, R3, Docker, source provisioning or
final-4 work is included.
