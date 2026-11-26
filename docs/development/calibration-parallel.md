# Bounded calibration execution and numerical-failure collection

The user authorized parallel calibration and collection of numerical failures
on September 14, 2026. This amendment applies only to the new exact calibration
profile below. Legacy calibration remains sequential and stops at its first
failure. Readiness and held-out acceptance are unchanged.

## Execution and meaning of a pass

Two condition records are processed at a time. Their nine canonical requests
(event, initial control and final control at three levels) are interleaved in
pairs. At most two checked native children run concurrently. Each pair joins
before another pair starts; only two conditions' temporary traces are held.
Native directories use the original inventory ordinal, not completion order.
Every requested key is consumed once, and published inventories remain in
canonical order. There is no resume, retry within an attempt, or reuse of a
condition from another attempt.

Numerical failures do not stop later conditions. Completed-waveform settling
failures retain the checked child/raw/deck/settings identities and the strict
trace-failure record. Cleanup of the exact staged source tree must succeed
before such a failure permits further dispatch. Available three-trace control
checks are evaluated at every level. Once all control prerequisites pass,
independent event and control refinement pairs are evaluated even when another
pair fails. Each condition records its numerical failures and their check or
level. A check whose prerequisite failed is not evaluated; no substituted value,
placeholder reference or passing result is created for it. Each named check
retains its original first failing predicate and limits.

Structural raw decoding, input provenance, alignment, coverage, observed step
caps, process completion, output identity, reviewed code identity, cleanup and
resource failures remain hard stops. No new pair starts after a hard failure.
An OS thread-creation refusal also retains the unstarted reservations, cancels
any started peer and produces a blocked report. The shared cancellation flag
stops an active peer through the existing bounded
process-group cleanup. Both workers join before terminal publication. A worker
panic also cancels its peer; an owned unreaped child retains its process-group
anchor for bounded cleanup during unwinding. A failed cleanup is still blocked,
never a successful numerical reference.

A model is constructed only when all 756 conditions from this one attempt are
validated and there is no terminal failure. The original model construction
checks still have to pass. A completed blocked attempt can contain many numerical
failures and no model. It is not a calibration pass or held-out accuracy result.

## Shared limits and evidence

Before dispatch, the coordinator reserves the full worst-case outputs and source
staging for both calls against the single existing attempt budget. Each worker
receives exactly one call's credit and the same absolute attempt deadline.
Workers cannot create their own attempt or publication allowance. Joining adds
actual launch counts and retained bytes, and releases only the staging bytes
whose exact cleanup succeeded. Failed staging stays charged. The invocation cap
is still 6,804, child timeout 30 seconds, total timeout 204,120 seconds, raw cap
16 MiB and attempt cap 144 GiB. No tolerance, timestep, waveform, comparison,
reconstruction, model or scientific limit changes for parallel execution.

The second concurrent source staging reservation adds 64 MiB to the previous
peak-storage preflight: 150,894,280,960 native bytes plus the unchanged 8 GiB
archive-metadata reserve, or 159,484,215,552 bytes free (about 148.53 GiB).
The peak remains inside the existing 144 GiB native attempt cap. Archives retain
independent APFS copies, never hard links or an unreserved full-copy fallback.

Each numerical reference failure's full provenance is published in a bounded
`numerical/call-NNNN.json` artifact bound by the summary hash map. Its summary row
points to that artifact. This avoids overflowing the unchanged 8 MiB summary
cap when many references fail. Failed references are distinct from returned
validated native proofs. All produced raw files and diagnostic streams are
retained, including incomplete hard-failure output. Archive sealing must verify
both successful and numerical-failure raw/deck identities against the original
terminal summary. Old evidence and approval bytes remain unchanged.

## Exact profile and verification boundary

`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-parallel-backward-euler-provisional.json`
SHA-256: `39646389aa5e1f7b9bcad6f5d3a71494dd02646146e913f6fee7bff1fa0724dc`.
It adds only
`"calibration_execution":{"workers":2,"numerical_failures":"collect_all_conditions"}`
to the serial backward-Euler profile; all 6,804 rendered decks and inputs remain
identical to that profile. Its uniform `method=trap, maxord=1` experiment is
specified separately in [the backward-Euler amendment](calibration-backward-euler.md).
Neither the new integration method nor parallel execution is evidence of a
full native pass until a fresh run completes successfully.

Default software tests use synthetic traces and fake processes, never ngspice.
Tests cover overlap and the two-worker bound, canonical output order, multiple
numerical failures, all 6,804 calls failing without summary overflow, complete
success, hard-stop cancellation and joining, first/second worker-creation
refusals, panic cleanup, shared deadline and
storage accounting, exact profile admission and mutation refusals, unchanged
decks, strict raw parsing and observed method/order refusals. Run the full
regression checks before preparing a clean identified build. One actual final
independent review must cover this amendment, the integration experiment, code,
clean executable and operator/archive helpers before fresh version-2 admission
and native launch. No held-out run is authorized by this amendment.

The subsequent [second-order trapezoidal experiment](calibration-trapezoidal.md)
also inherits this two-worker protocol under its own exact profile binding.
It records which failed worker initiated cancellation so a peer's later error
cannot mask the triggering failure. Earlier evidence is unchanged.

The [pooled execution amendment](calibration-pooled-execution.md) replaces this
pair protocol only for its own exact profile: four queued workers, windows of
eight conditions and in-attempt reuse of byte-identical decks.
