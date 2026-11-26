# Calibration numerical precision

The user's continuing authorization covers necessary calibration fixes and new
uniquely labelled attempts after checked builds and independent review. This
amendment tightens numerical execution before held-out freezing, as allowed by
section 6 of the R2 design. It does not increase any allowed model/reference
error, change the stimulus, reuse a consumed label, or authorize held-out work.

[Attempt 2](../benchmarks/results/2026-09-07-cell-current-native-calibration-r2-2/result.md)
passes measured-origin validation but still fails resampling. Saved raw traces
also have successive native-current differences of 2.71361 and 6.48366 microamps,
above the unchanged 1 microamp ceiling. Refining the signature grid alone would
not solve native convergence. The retained option output shows charge tolerance
1e-14 C, voltage tolerance 1e-6 V and charge truncation factor 7.

The [ngspice 47 manual](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
describes CHGTOL as absolute charge tolerance, VNTOL as voltage tolerance, and
TRTOL as the transient error factor. These govern the simulator's calculation;
they are separate from Droop's unchanged pass limits. The new execution
uses stricter settings uniformly for all calibration and control conditions:

| Level | Maximum timestep | RELTOL | ABSTOL (A) | CHGTOL (C) | VNTOL (V) | TRTOL |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 1 ps | 1e-7 | 1e-15 | 1e-22 | 1e-9 | 1 |
| 1 | 0.5 ps | 5e-8 | 5e-16 | 5e-23 | 5e-10 | 1 |
| 2 | 0.25 ps | 2.5e-8 | 2.5e-16 | 2.5e-23 | 2.5e-10 | 1 |

The much smaller absolute charge floor lets adaptive error control resolve
small cell-charge changes. This is a numerical refinement hypothesis to test,
not proof of convergence. Gear integration, the source waveform and its fixed
corner guards, supply, slew, load, temperature, windows and all resource caps
are unchanged. Each level halves the maximum timestep and tightens tolerances.
Additional adaptive samples may consume more of the existing raw/time budget;
the runner still stops at the first error or limit.

The exact new [precision profile](../../fixtures/cell-current/reference-profile-r2-calibration-precision-provisional.json)
has SHA-256 `6bd1ca9e0ab85d38ce768854e2926fd5b1410ee7c11e2e12cdc6fac7ddabd3e9`
and length 4,151,140 bytes. It changes only RELTOL/ABSTOL and adds first-event
signature knots selected from the three saved attempt-2 event traces until their
resampling error is at most 0.25 microamp. Other grids and every pass budget
remain unchanged. No held-out data was used. Selection details are retained in
`target/calibration-precision-fix/grid-selection.json` pending the next archive.

CHGTOL/VNTOL/TRTOL are fixed execution constants selected by this exact profile
hash. Rendering and diagnostic validation use the same binding. The strict
option parser retains the observed values and charge-versus-voltage truncation
mode, and refuses mismatches before issuing effective-settings evidence. The
complete native option text and its hash remain in the existing retained proof
streams. A matching version-2 review binds this implementation, profile and
runner. Earlier profile rendering and admission remain unchanged.

The next new build needs focused behavior checks, one full check, an actual
independent review and fresh checked admission. Standing user authorization
covers a new calibration attempt after those prerequisites; no repeated
execution approval is required. Calibration still makes no accuracy claim.
Held-out references, Task 10, Docker and final-4 remain excluded.
