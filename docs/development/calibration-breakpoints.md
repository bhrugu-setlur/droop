# Calibration ramp-corner breakpoints

This is a specific numerical-execution correction under the user's September 7,
2026 authorization to fix calibration blockers and continue with fresh attempts.
It does not relax current, energy, timing, settling or accuracy limits.

After the time-origin fix, replay of the first condition reaches a genuine
reference-comparison failure: the 0/1 and 1/2 level pairs differ by
42.3239137550 and 42.0073778898 microamperes near the start of the input ramp,
against the unchanged 1 microampere ceiling. A refined signature grid addresses
resampling, but does not resolve these differences between native references.
The original BLOCKED run remains immutable.

The [upstream transient implementation](https://raw.githubusercontent.com/ngspice/ngspice/master/src/spicelib/analysis/dctran.c)
reduces its post-breakpoint step using the previous step and distance to the
next breakpoint. This provides a mechanism for level-dependent sampling at a
sharp ramp corner. The source is diagnostic guidance, not an assertion that a
new execution has passed on the pinned version-47 binary.

For one exact calibration profile, the renderer adds collinear PWL points
5 femtoseconds before and after each interior source knot. Every original
source point, initial/final voltage and ramp remains present. The extra points
lie on the original piecewise-linear curve; all three refinement levels use
identical source waveforms. This provides fixed neighbouring breakpoints near
ramp corners without changing supply voltage, input slew, load, duration,
integration method, tolerances or maximum timestep. The existing strict raw
parser requires the added breakpoints to appear and retains every sample.
No samples are omitted or altered to pass comparison.

The new exact profile extends the refined signature grid with 0.125 fs spacing
within 6 fs of the six possible measurement-ramp corners. This preserves the
newly resolved corner samples in the candidate model. All other profile fields
and the calibration manifest are unchanged. The existing grid and original
profiles remain available with their earlier source rendering.

Profile: [reference-profile-r2-calibration-breakpoint-provisional.json](../../fixtures/cell-current/reference-profile-r2-calibration-breakpoint-provisional.json)
SHA-256: `f629ce6b10047890137a81b59cb12010b5e5e333859ad6b76e41b653303c26a3`.
Length: 4,150,850 bytes, within the existing 4 MiB input bound. Exact-hash
admission and the version-2 record bind this rendering to the reviewed build;
legacy and readiness rendering are unchanged. The whole 6,804-call calibration
inventory, 144 GiB storage cap, raw cap and child/attempt time limits remain fixed.

Regression checks compare all emitted waveform knots to the original curve,
verify identical waveforms across levels, and require every non-input deck line
to remain unchanged for all calibration/control conditions and levels. This
establishes software behavior; only a separately identified native attempt can
establish convergence for the new execution. The user's continuing authorization
covers that attempt after a clean build, independent review and fresh admission
checks. Held-out references, Task 10, Docker and final-4 are still excluded.
