# Uniform damped trapezoidal calibration experiment

This provisional experiment remains within the standing calibration-fix and
parallel-execution authorization. It requires an actual independent final
contract/code review, a clean identified build, a fresh exact version-2 binding
and checked native admission. Consumed profiles, approvals and evidence remain
unchanged. No held-out or accuracy result is implied.

## Evidence and method

[Attempt 30](../benchmarks/results/2026-09-14-cell-current-native-calibration-r2-30/result.md)
validated 111 conditions and marked 197 invalid before a native process failure
cancelled its peer; 448 conditions were not run. It recorded 1,061 settling-spread
failures across 177 conditions, 15 current-cluster failures and nine integrated
current refinement failures. Both failed-child streams were preserved, but the
exact completion status/flags were not. The process cause remains unknown.

The archived offline settling comparison uses original INV final-control raw
bytes from attempts 28, 29 and 30. Trapezoidal current alternates on every native
timestep at all three levels, with lag-one correlation -1 and 7.90–12.12 microamp
spread while input/output voltages remain steady. The period follows twice the
native timestep. Gear2 and backward Euler controls do not show this oscillation.
These observations support numerical trapezoidal ringing, not physical settling
variation or an exception to the one-microamp settling limit.

Uniformly set `method=trap, maxord=2, xmu=0.495` in all 6,804 native calculations.
The [ngspice-47 manual](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf),
section 11.1.4, documents XMU's default 0.5 and specifically suggests 0.495 for
trapezoidal ringing. This value is adopted directly, without searching values
against condition errors. The pinned `nicomcof.c` and `niinteg.c` formulas give
the previous-current multiplier `-xmu/(1-xmu)`: -1 at 0.5, about -0.9802 at 0.495.
The latter damps the alternating numerical mode. The source release archive SHA
is `894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`.
No tool installation or simulator source change is required.

Damping changes the numerical integration formula and may change waveform
accuracy, including physical oscillations. It is an experiment, not a proven
fix or an unconditional second-order accuracy claim. Startup/breakpoint order
handling stays with the pinned simulator. All numerical convergence, shape,
voltage, charge and model gates must still pass in one fresh attempt.

## Exact scope

The only profile byte addition to attempt 30 is `trapezoidal_damping: 0.495`.
Profile `reference-profile-r2-calibration-discontinuous-parallel-damped-trapezoidal-provisional.json`
has SHA `821cd5bcee9b47d39fef5d4676bbac08ffdbebce108d3611e2818410f951a4de`
and 4,151,534 bytes. Only this exact profile enables the damping option and its
observed XMU binding. The existing native `option` diagnostic already reports
XMU; wrong or missing observations cannot become effective-setting evidence.
Earlier profiles keep their original option and approval semantics.

Preserve maximum steps [0.25, 0.125, 0.0625] ps, RELTOL 1e-5, ABSTOL 1e-12 A,
CHGTOL [5e-22, 5e-22, 2.5e-22] C, VNTOL [1e-6, 5e-7, 2.5e-7] V, TRTOL 1,
ITL4 100, all source/device identities and physical inputs. Preserve revision-10
comparisons, 1 fs support, 100 fs timing, 1 microamp current limits, 1e-19 C
residual charge and all control/model checks. No sample removal, averaging,
per-condition method choice, in-attempt retry or error-dependent setting search.
Two workers continue collecting numerical failures. Process, provenance,
resource, identity and cleanup failures remain hard stops. Storage, timeout,
raw/sample caps, exact child ownership and no-follow anchors remain unchanged.

## Completion diagnostics and verification

Before returning a completed process failure, retain a bounded summary-bound
per-call process-failure JSON record with the canonical key, input/profile/deck
identities, optional raw identity, stream identities, started flag, exit code,
signal, timeout/interruption/SIGKILL flags and elapsed seconds. Controlled local
error text distinguishes the reason; no arbitrary child text enters this JSON.
The record consumes only the failed call's unused prepaid artifact credit, once,
with an 8 KiB cap and retained streams required. Poisoned timeout/cancellation
budgets retain this terminal record without enabling new launches, generic
artifacts or additional storage. A failed process never forms a reference proof,
even if an output file exists.
Successful calls produce no new failure artifact. Missing raw output on success
and unsafe existing outputs remain refused by the original process boundary.
This improves future diagnostics; it does not invent missing attempt-30 facts.

Synthetic verification covers all 6,804 deck and input comparisons, exact-profile
mutations, wrong/missing observed XMU, legacy behavior, binary trace gates and
completion records for nonzero exit, signal, timeout, interruption, forced kill,
unstarted and successful children. Relevant full regressions and one actual
independent final review precede the fresh native attempt. Default tests never
launch ngspice, Docker or acceptance.
