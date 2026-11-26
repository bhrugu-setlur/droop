# Calibration charge-tolerance refinement

[Attempt 3](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-3/result.md)
stopped in its first native child at the input ramp start. Ngspice reported a
1.25e-24 s timestep, below a usable resolution. The previous numerical precision
settings were too aggressive for this execution. Its build, profile and partial
output remain immutable; it provided no validated reference or model.

Under the user's continuing authorization, this next exact provisional profile
uses a less aggressive calculation schedule while retaining the same numerical
pass limits. These settings remain calibration choices before held-out freezing.
They do not change the cells, physical stimulus, models, signature grids, time
windows, method, maximum timesteps or execution/storage bounds.

| Level | Maximum timestep | RELTOL | ABSTOL (A) | CHGTOL (C) | VNTOL (V) | TRTOL |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 1 ps | 1e-6 | 1e-12 | 1e-19 | 1e-6 | 1 |
| 1 | 0.5 ps | 5e-7 | 5e-13 | 5e-20 | 5e-7 | 1 |
| 2 | 0.25 ps | 2.5e-7 | 2.5e-13 | 2.5e-20 | 2.5e-7 | 1 |

The charge allowance is chosen dimensionally as the unchanged 1 microamp
reference budget times each maximum timestep, divided by ten. This is a
numerical starting point, not a guarantee on reference error: all existing
raw-waveform, energy, timing, control and resampling checks still decide the
result. Relative tolerance is tighter than the original calibration settings;
current and voltage tolerances start at their original values and halve with
each level. The charge floor is at least 100,000 times below the original
reported default. This avoids the preceding attempt's far tighter Newton and
charge settings while still requesting better transient precision.

Profile: [reference-profile-r2-calibration-charge-provisional.json](../../fixtures/cell-current/reference-profile-r2-calibration-charge-provisional.json),
SHA-256 `e764c2d3388b1b18aeeba87e079a504c4759e283fcff1f29ce52c66c8ff88b03`,
4,151,140 bytes. It differs from the precision profile only in RELTOL/ABSTOL.
The exact-profile selector supplies the listed CHGTOL/VNTOL/TRTOL values to
both deck rendering and observed-option validation. The existing strict
charge-based diagnostic check, corner guards, immutable proof streams and
version-2 identity binding remain active. Earlier exact profiles keep their
settings and admission semantics.

A new clean build, focused behavior checks, full checks and one actual independent
review precede a fresh uniquely labelled attempt under standing authorization.
A failure consumes the label and preserves the refusal. No held-out references,
Task 10, Docker, source provisioning or final-4 are authorized by this amendment.
