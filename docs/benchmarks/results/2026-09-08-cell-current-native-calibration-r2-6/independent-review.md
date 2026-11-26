# Independent affected-delta review: restored R2 solving tolerances

Reviewer role: independent; delegated final-review agent.
Reviewed implementation commit: `0657880e385176dd73e4654c75d530ec388e114f`.
Compared parent: `826d13da45189c44b03129d9dac5458639264f73`.
Verdict: **approved** for the exact new calibration profile and affected implementation delta.

This is my actual independent review conclusion. No blocking findings were identified. This affected-code review follows the prior complete discontinuity-contract review; it does not repeat or replace that review, claim a passing simulator result, or independently supply operator run authority.

## Inspection and verification

Reviewed the new exact-profile dispatch in inputs.rs, process.rs and types.rs; the extended native-deck/observed-option tests; calibration-newton-tolerances.md and the readiness-review link; and the retained attempt-5 result and failed finest invocation's deck. Confirmed clean HEAD and the stated parent. Independently verified all 1,205 handoff selected-identities entries against the reviewed snapshot.

Confirmed the new profile is 4,151,180 bytes, SHA-256 `ddf3c44fe0ff22c07bac892ceb89fd6c5038873de352c7ee1e53c2e568bb0d72`. Compared parsed profiles directly: only the three levels' RELTOL/ABSTOL fields change from the preceding discontinuous profile. Every new level has RELTOL 1e-5 and ABSTOL 1e-12 A, exactly equal to the original R2 calibration profile's values. All remaining profile content is identical. The entire discontinuity comparator, metrics, model and deck implementation files are unchanged from the previously reviewed commit.

Inspected full-check logs `full-aqpvlnn9`: 938 Rust tests passed, four ignored, 18 Python tests passed, formatting/whitespace logs clean. Source inspection confirms the new focused test traverses all 6,804 calibration/control/level decks, preserves non-option rendering, checks the extra charge/voltage/TRTOL settings and exact admission, and rejects altered representation-profile bytes. Observed-option coverage includes the new profile at all three levels. Read-only diff whitespace verification passed. No duplicated heavy suite, simulator, Docker, held-out generation or source mutation was performed by this review.

## Assessment

Restoring these originally approved solving tolerances is a scoped numerical hypothesis after a native integration failure, not a change to comparison pass limits. The preceding run's timestep failure and partial raw file do not establish a Newton-only cause; the new documentation correctly preserves that uncertainty. The new references must still pass the reviewed smooth/jump timing/amplitude, reconstruction-charge, raw integrated-current/energy, endpoint and other retained checks. No failed scientific limit is raised by this delta.

Both reviewed discontinuous profiles remain explicitly recognized and separately hash-bound. The new profile receives the same breakpoint rendering, charge/voltage/TRTOL schedule, one-sided representation and version-2 model behavior. Unknown or altered profiles with the marker still fail parsing/admission. Existing R2 manifests, source/tool identities, old profile/approval bytes, held-out boundary, resource caps, original maximum diagnostics and guarded R3 entry points are unchanged.

The previous clean build and consumed attempt-5 evidence must remain immutable. A fresh calibration requires this newly reviewed implementation, a newly built executable and a version-2 record bound to that executable and exact profile, plus the standing runtime/issue/readiness prerequisites. Success remains uncertain; another numerical failure must be reported honestly rather than converted into acceptance. No held-out/Task 10, provisioning, Docker or final-4 action is approved here.
