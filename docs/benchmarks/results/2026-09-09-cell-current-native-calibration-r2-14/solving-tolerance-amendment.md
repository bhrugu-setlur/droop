# Restore the original R2 solving tolerances

The standing user authorization covers this numerical fix and a fresh reviewed
calibration attempt. The [discontinuous-current contract](calibration-discontinuities.md)
and every pass limit remain unchanged.

[Attempt 5](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-5/result.md)
validated all nine inverter-rise conditions, then ngspice stopped at the first
falling input corner in the finest event trace. It reduced the timestep to
3.125e-25 s and reported `v_in_a#branch`. This failure precedes the comparison;
the partial raw file is not a reference. The retained record does not by itself
prove whether nonlinear iteration or truncation caused the reduction.

The previous precision work tightened RELTOL and ABSTOL across levels to address
the old pointwise maximum around jumps. That motivation has changed under the
explicitly reviewed one-sided representation. This next profile restores the
original approved R2 calculation values at every level: **RELTOL 1e-5, ABSTOL
1e-12 A**. The original R2 schedule used these values with timestep refinement.
It does not select a new permissive pass ceiling from the observed failure.

Ngspice uses these options in nonlinear voltage/current convergence, as described
in sections 1.4 and 11.1.2 of its [version 47 manual](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf).
Restoring them is a targeted numerical hypothesis, not a claimed diagnosis or a
promise of success. The resulting references must still pass all comparisons.

Gear, maximum timesteps (1, 0.5, 0.25 ps), charge/voltage/TRTOL schedules, physical
stimulus, grids, source/tool identities, windows and resource caps are unchanged.
The exact new profile is
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-newton-provisional.json`,
SHA-256 `ddf3c44fe0ff22c07bac892ceb89fd6c5038873de352c7ee1e53c2e568bb0d72`
(4,151,180 bytes). Its representation is still `discontinuous-v1` and model
format 2. Unknown or altered identities fail admission. Previous profile and
approval bytes remain unchanged. The next measurement needs the finalized
reviewed clean build and a newly bound version-2 record; consumed attempt 5 and
its build must never be edited or reused.
