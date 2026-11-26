# Independent final affected scientific and code review

Reviewer role: independent. Verdict: **approved**.

Implementation commit: `0996d479d003c70d75b4f33159c2fe8cbea4ada6`.
Compared with consumed parent: `b8ea11bb690a22c37e6a88fcfe5ddb9d3fad67c4`.
Runner SHA-256: `ac006b04b5124ea418d2ce5fa509bf448577e30f3a9d03b83da519c76f03cc72`; length 2,560,336 bytes.
Profile SHA-256: `4be593f462b212f37b246471398f87cc130972d5c6c46cb4040e1e0fe8b91bf4`; length 4,151,289 bytes.
Manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings

No blocking findings in the affected implementation or provisional scientific contract.

The proposed ITL4 increase is a bounded numerical-execution experiment, not a relaxed convergence or scientific acceptance criterion. Attempt 15 retains its timestep-too-small failure. Its diagnostic does not establish whether nonlinear iteration exhaustion or truncation rejection caused the failure, and the amendment accurately retains this uncertainty. Allowing 100 transient iterations may help only the former mechanism; the documentation does not promise a cure. The existing child timeout and aggregate resource bounds still limit execution. Tighter charge settings are retained rather than weakened.

I independently verified that the new profile differs from the fine-charge profile only by transient_iteration_limit = 100. The closed DTO accepts the reviewed integer only under the exact new profile identity. The execution helper checks both calibration manifest and profile identity before selecting the limit. Old profiles retain their prior behavior. Admission remains on the checked calibration route with an exactly bound version-2 review; unknown or modified marked profiles, stale records and readiness misuse remain rejected.

Rendering adds precisely one .option itl4=100 line. The observed-options parser already required the ITL4 diagnostic line; it now retains its parsed integer. Binding checks the actual value equals 100 only for this new exact profile. Missing diagnostics remain parse failures, and mismatched values fail binding. Earlier profiles continue their old behavior of parsing but not binding ITL4. The retained diagnostic is private typed state, so this does not introduce an unrelated serialized evidence-schema change.

The new identity inherits fine-charge CHGTOL, VNTOL/TRTOL, original R2 RELTOL/ABSTOL, preparation guard, breakpoint and representation behavior. No current/charge/energy/timing pass threshold, full comparison window, classifier, model, trace processing, stimulus, maximum timestep, simulation duration, source/tool identity, cleanup or resource policy is changed. Historical READY evidence is explicitly a prerequisite rather than a measurement of this new setup; every reference must be acquired and validated anew. Held-out references and Task 10 acceptance remain outside this approval.

## Verification inspected

- Independently checked the exact HEAD and clean worktree.
- Independently hashed all 3,101 selected-identities.json entries against the reviewed checkout: zero mismatches.
- Independently hashed/measured runner, profile and manifest identities above and compared the exact profile JSON addition.
- Inspected affected code, actual changed-path inventory, rendering and runtime option parser/binding paths, admission/refusal tests and the scientific/readiness amendments.
- The complete 6,804-call regression requires identical emitted input proofs and identical deck bytes after removing exactly one new ITL4 line. It checks unchanged charge settings and retained preparation guard, admission and stale/altered-profile refusal.
- Observed-setting tests accept 100, reject 0/10/99/101/200 and a missing line, and preserve legacy unbound-ITL4 behavior. Other numerical-option and truncation-mode refusals remain covered.
- Retained full-4nyrgga8 logs show 955 Rust tests passed, four ignored, and 18 Python tests passed. Formatting and whitespace logs are empty success outputs. Focused-0pquc4m4 and focused-lcisyysc retain successful complete-inventory and observed-option checks.
- Release-build and three argument-only smoke records were inspected; smoke commands returned the intended argument rejection without native execution.

No native execution, repeated full test suite, source edit or evidence mutation was performed for this review. The relocated shared Git metadata does not change this reviewed clean source identity. This actual artifact may be packaged into the version-2 record for the identified build and profile. Approval covers the implementation and bounded provisional experiment, not a passed calibration, scientific accuracy result or final acceptance.
