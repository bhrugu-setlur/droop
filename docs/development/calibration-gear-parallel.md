# Parallel Gear-2 calibration with a longer child limit

This provisional experiment returns calibration to attempt 28's Gear-2 numerical
settings and adds two changes the user approved on September 16, 2026: the
existing two-worker collection of every numerical failure, and a 120-second
per-child wall limit. It requires an actual independent final review, a clean
identified build, a fresh exact version-2 binding and checked native admission.
No held-out or accuracy result is implied.

## Evidence

[Attempt 28](../benchmarks/results/2026-09-13-cell-current-native-calibration-r2-28/result.md)
(Gear-2, serial) validated 317 conditions and stopped at its first invalid one.
Attempts 29–31 changed the integration method: backward Euler, trapezoidal and
damped trapezoidal (XMU 0.495).

[Attempt 31](../benchmarks/results/2026-09-14-cell-current-native-calibration-r2-31/result.md)
validated 248 conditions, marked 86 invalid and did not run 422; see its
[correction](../benchmarks/results/2026-09-14-cell-current-native-calibration-r2-31-result-correction.md).
Offline review of its retained raw traces (`target/attempt31-analysis/`, a
read-only Python replica of the primary cluster detector) found wide clusters in
all 76 non-isolated cluster failures. In 46 conditions at least one wide cluster
starts within 10 fs of an input PWL time; in 30 every wide cluster lies away from
input corners, at sharp internal current changes. In both groups the current
alternates sign on most consecutive steps inside the cluster (median 0.95 across
the 46 corner conditions and 0.91 across the others; individual conditions
0.65–1.00; one internal cluster is too short to measure). At the INV minimum-slew, minimum-load finest-level input
corner (9.9916666–9.991672 ns, excluding the first two steps of the current step),
the largest step change is 2.37 µA in attempt 30 and 2.40 µA in attempt 31, with
alternation on 96% of steps; XMU 0.495 does not reduce it. The same window
alternates on 3% of steps under Gear-2 (attempt 28) and none under backward
Euler (attempt 29), with no wide cluster.

On the 318 conditions run by both attempts 28 and 31, Gear-2 validated 317 and
damped trapezoidal 241. Of attempt 31's 86 invalid conditions, 76 validated under
Gear-2 and nine were not run by attempt 28. Every non-isolated cluster condition
that attempt 28 ran, at corners or elsewhere, validated there. The only condition failing under both
is CLKBUF16 falling, minimum slew and maximum load. Its finest level samples a
small internal current rise over a 1.53 fs interval, beyond the unchanged 1 fs
jump support, while the coarser levels resolve it as a jump. This amendment does
not address that condition; it will fail again unless separately amended.
Attempt 28 did not run 438 conditions, including every flip-flop event, so their
Gear-2 behavior is unmeasured.

Attempt 31's two finest-level flip-flop calls reached 10.66 ns and 10.24 ns of the
18 ns transient at the 30-second limit, progressing steadily, which projects to
about 51–53 seconds. Gear-2 flip-flop timing is unmeasured. The 120-second value
was chosen before any Gear-2 flip-flop run and was not searched against errors.

## Exact scope

Profile `reference-profile-r2-calibration-discontinuous-parallel-gear-timeout-provisional.json`
has SHA `3247a2b96f706812b7c4f9b7ed5b7527ca888266fcd4f7ef316874ac1c77448e` and
4,151,485 bytes. Removing `calibration_child_timeout_s: 120` and the
`calibration_execution` object (two workers, collect all conditions) yields
attempt 28's profile JSON. All 6,804 rendered decks and emitted inputs are
byte-identical to attempt 28's profile: `method=gear`, no `maxord` or `xmu`
option, maximum steps [0.25, 0.125, 0.0625] ps, RELTOL 1e-5, ABSTOL 1e-12 A,
CHGTOL [5e-22, 5e-22, 2.5e-22] C, VNTOL [1e-6, 5e-7, 2.5e-7] V, TRTOL 1 and
ITL4 100. Revision-10 comparisons, 1 fs support, 100 fs timing, 1 µA current
limits, 1e-19 C residual charge, binary raw decoding and all control and model
checks are unchanged.

Only this exact profile accepts the timeout field, and only as 120. For it, the
calibration run replaces the manifest's per-child limit before creating the
attempt budget. The manifest bytes, 204,120-second total limit, remaining-time
capping, grace, reaping, byte, sample and call caps, storage reservations,
readiness limits and held-out acceptance limits are unchanged. A child exceeding
120 seconds remains a hard process failure. Numerical failures are collected;
process, provenance, resource, identity and cleanup failures remain hard stops.
Per-call process-failure records are retained as in attempt 31. No retry,
sample removal, per-condition setting or reference reuse is added.

## Verification

Synthetic tests check that the profile equals attempt 28's after removing the two
fields; all 6,804 decks, emitted inputs and precision tolerances match attempt
28's profile; damping and maximum order are absent; numerical budgets and every
representation and comparison selector match; the run limits change only the
calibration child limit; zero or above-total limits are refused; missing, 30 or
121 timeouts, missing execution, added order or damping, and a timeout on attempt
28's profile are refused; and admission rejects a review bound to another profile.
Default tests never launch ngspice, Docker or acceptance.
