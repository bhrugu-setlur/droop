# Calibration time alignment and signature grid

The user authorized continuing calibration and implementing necessary fixes on
September 7, 2026, after the first calibration attempt stopped. This amendment
implements two specific corrections before another uniquely labelled run. It
preserves the consumed build, failed result, prior profiles and all evidence.

The parser aligns each event to its observed input 50% crossing. The opaque
parsed-raw proof now retains that exact origin. Later input-provenance checks
compare the emitted waveform on the same aligned axis, without replacing the
measured crossing with the nominal origin or relaxing any voltage/time limit.
A regression covers crossings one floating-point step above and below nominal.

The preceding provisional signature grid has only three points, which loses
current spikes. The R2 design permits choosing this grid from calibration and
control data before held-out references. A separate exact provisional profile
changes only `time_grid_s` for each of the 84 events. It retains every numerical
budget, settling window, stimulus, timestep, tolerance and manifest binding.
All rendered decks are unchanged. The manifest and its resource caps are unchanged.

New profile: [reference-profile-r2-calibration-grid-provisional.json](../../fixtures/cell-current/reference-profile-r2-calibration-grid-provisional.json)
SHA-256: `3e8e433ea0c42f1d473d0a374a7f506ec54a0c78cab57f7f1878947085edfb97`.
It is 3,062,378 bytes, within the existing 4 MiB profile ceiling. Admission
accepts only this exact new profile or the preceding calibration profile, with
a version-2 review bound to the selected bytes and implementation. The retained
sixth READY summary remains mandatory and readiness routes remain unchanged.
This explicitly extends the earlier calibration amendment's permitted profile
changes to the shared signature grid; it changes no accuracy criterion.

Grid selection uses a deterministic 8 ps background over the full window,
0.25 ps spacing within [-100,+300] ps, and the exact measurement ramp endpoints
for all three calibration slews. It adds largest-error raw knots until every
saved event trace is reconstructed within 0.25 microampere. The production
resampling ceiling stays 1 microampere. Selection uses 252 event traces from the
sixth readiness attempt and three from the first calibration attempt; no held-out
trace is used. Each event shares one grid across all nine calibration conditions.
The [selection audit](../benchmarks/results/2026-09-07-cell-current-calibration-grid-selection/grid-analysis.json)
retains all contributing raw identities, resulting grid sizes and measured
reconstruction errors; its adjacent script records the selection procedure.
These checks do not claim that the remaining unmeasured conditions will pass.

The next run still requires a finalized clean build, one independent review,
matching version-2 record, fresh issue/source/tool checks, sufficient resources
and a fresh label. The user's continuing calibration authorization permits that
run after those checks; each failed label remains consumed. Held-out acceptance,
Task 10, Docker and final-4 remain outside this work.

The [ramp-corner breakpoint amendment](calibration-breakpoints.md) addresses
the remaining native refinement failure with a further exact profile and
collinear source knots. That is the active profile for the next native attempt.
