# Calibration transient iteration budget

Under standing authority to fix calibration blockers, one exact provisional
profile increases ITL4 from the observed default 10 to 100 at all three levels.
A finalized clean build needs one actual independent affected-contract/code
review, version-2 identity binding and a fresh calibration label before use.

[Attempt 15](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-15/result.md)
validated 51 conditions, then ngspice reported `Timestep too small` at the start
of a NAND2 input ramp (8.75 ns). The retained diagnostic reports ITL4=10 and
CHGTOL=5e-23 C. It does not distinguish nonlinear iteration failure from
truncation-error step rejection. The failed partial trace remains unvalidated.

The [ngspice 47 manual, section 11.1.4](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
defines ITL4 as the transient time-point iteration limit, default 10. Allowing
100 iterations is a bounded provisional attempt to avoid premature step cuts
if nonlinear convergence requires more iterations. The manual does not prescribe
100 for this circuit; this is not a diagnosis or guarantee. It may have no
benefit if truncation error causes the failure. The existing 30-second child
limit and all aggregate runtime/storage bounds remain enforced.

Keep CHGTOL 1e-22/5e-23/2.5e-23 C, VNTOL 1e-6/5e-7/2.5e-7 V, TRTOL 1,
RELTOL 1e-5, ABSTOL 1e-12, Gear integration, all maximum timesteps, sources,
preparation, windows, grids and every current/charge/energy/timing pass limit.
Classification, discontinuity comparison and model representation are unchanged.
Do not infer a converged reference from successful native execution alone.

The new profile is
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-iterations-provisional.json`,
SHA-256 `4be593f462b212f37b246471398f87cc130972d5c6c46cb4040e1e0fe8b91bf4`,
4,151,289 bytes. It adds only `transient_iteration_limit: 100` to the fine-charge
profile. Rendering adds only `.option itl4=100`; all 6,804 calls must otherwise
match the preceding decks and input proofs exactly. Parse and bind ngspice's
actual ITL4 diagnostic, rejecting missing or mismatched values for this profile.
Earlier profiles retain their existing semantics. Unknown/altered profiles,
stale review bindings and readiness use of this calibration profile fail.

All evidence and previous profile bytes stay unchanged. The sixth READY result
remains a historical prerequisite. Every calibration reference is acquired and
validated anew. No held-out, Task 10, R3, Docker, provisioning or final-4 work is
included. No accuracy result follows from this software change.
