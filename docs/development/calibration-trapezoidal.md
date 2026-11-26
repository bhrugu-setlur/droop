# Uniform second-order trapezoidal calibration experiment

This provisional experiment is within the standing calibration-fix and parallel
execution authorization. It requires actual independent final contract/code
review, a clean identified build, a fresh exact version-2 binding and checked
native admission. Old profiles, approvals and consumed evidence stay unchanged.

Attempt 29 introduced four early corner-classification failures and a MUX2
transient abort under backward Euler. It validated 86 conditions and collected
four numerical failures before the hard failure cancelled its peer. The sealed
[attempt-29 archive](../benchmarks/results/2026-09-14-cell-current-native-calibration-r2-29/result.md)
retains the original result. Unchanged production replay reproduces the four
failures at every refinement level: the detected group begins at the prescribed
input corner and ends approximately 0.983–0.997 fs later. It therefore protrudes
outside the unchanged corner-centered plus/minus 0.5 fs reconstruction band.
The replay does not prove the physical or numerical cause of the later MUX2
abort. S is a constant input despite its branch name in that error message.

## Method and unchanged gates

Uniformly set `method=trap, maxord=2` for every one of the 6,804 native
calculations. This replaces attempt 29's forced first-order setting. It permits
second-order trapezoidal integration with ngspice's existing first-order startup
and breakpoint handling; it does not force order two at every integration step.
The pinned ngspice-47 `nicomcof.c`, `niinteg.c` and `dctran.c` sources show the
separate first/second-order charge formulas and the order-promotion guard.
See also the [ngspice manual](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf).
The release-source archive SHA-256 remains
`894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`.

The hypothesis is that restoring second-order integration under the trapezoidal
method can improve consistency at sharp current changes without the forced
first-order behavior observed in attempt 29. This is a numerical-method
experiment, not a proven waveform fix. Trapezoidal integration can itself
produce numerical oscillations; the unchanged full-curve checks must detect any
such inconsistency. There is no per-condition method choice, in-attempt retry,
error-dependent setting search, smoothing, clipped sample or reused reference.

The only profile byte change from attempt 29 is `maximum_integration_order: 2`.
Preserve maximum steps [0.25, 0.125, 0.0625] ps, RELTOL 1e-5, ABSTOL 1e-12 A,
CHGTOL [5e-22, 5e-22, 2.5e-22] C, VNTOL [1e-6, 5e-7, 2.5e-7] V, TRTOL 1,
ITL4 100, source/device identities and every physical input. Preserve complete
revision-10 comparisons, 1 fs support, 100 fs timing, 1 microamp current limits,
1e-19 C residual charge, all control/model checks and binary raw decoding.
Two workers collect numerical failures; process, provenance, resource, identity
and cleanup failures remain hard stops. All storage, timeout and raw/sample
caps remain unchanged. A pass still requires all 756 conditions and model gates
from one fresh attempt. No held-out or accuracy result is implied.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-trapezoidal-provisional.json`.
SHA-256 `6f9df27fa524737022114d4cf0f007ef7c2bd2a006c3f9258b94c5c5a6666d89`,
4,151,502 bytes. Only this exact hash admits the new order plus inherited
parallel protocol. Verify the observed native method and maximum order before
accepting effective settings. Earlier profiles retain their exact semantics.

## Failure diagnostics

The worker that first sets shared cancellation now marks its failure as the
trigger. Canonical publication keeps this marker on the failed invocation and
selects its error for the local terminal diagnostic, regardless of whether the
cancelled peer appears earlier or later in the inventory. Prior numerical
failures remain in their case records. Independently detected identity failures
retain precedence. Hard-error text remains outside portable scientific records.

A contained unsuccessful child that never produced `trace.raw` now returns its
bounded stdout/stderr and exit/cancellation status for retention. An absent raw
hash cannot become a reference proof. Successful children still require raw
output, and any existing output still undergoes the original no-follow, type,
size and hash checks. No output, child-ownership or cleanup rule is relaxed.
Native errors, cancellation and publication still stop the attempt as before.

Software verification uses synthetic traces and fake children only. Cover all
6,804 deck/input comparisons, mutated-profile and wrong observed method/order
refusals, binary trace gates, both trigger/cancelled-peer publication orders,
earlier numerical-failure retention, worker creation/panic containment, missing
raw output on failure/cancellation, and refusal of missing output on success.
Run the relevant full regressions once before independent final review and
preparing the next native attempt. No ngspice runs in default tests.
