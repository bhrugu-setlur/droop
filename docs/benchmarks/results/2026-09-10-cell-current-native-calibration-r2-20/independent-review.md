# Independent final affected scientific and code review

Reviewer role: independent. Verdict: **approved**.

Implementation commit: `7bb9abbc2d51a263cbe0774766e359b4e5555c5d`.
Compared with consumed parent: `0d386cfb3a09c07ba454406da807cee899348da1`.
Runner SHA-256: `53face10c35da50173f94ce6dc5b80b0fcb06dbfb93c7cb1c17f1198d9f40bae`; length 2,579,872 bytes.
Profile SHA-256: `469246cc6c27c9f0fd7e889d95b57aae90b1490f7ad9dfd6d90c888123d74083`; length 4,151,305 bytes.
Manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings and contract assessment

No blocking findings in the affected implementation or explicitly revised provisional reconstruction contract.

Revision 5 changes the treatment of an unresolved candidate, rather than claiming the original rejection or earlier reconstruction interpretation was a pass. Retaining every raw knot is a defensible alternative to forcing a finite excursion with estimated net amplitude at or below 1 microamp into a resolved jump. This does not make the excursion invisible: it remains in the complete smooth-segment current comparison and independent adaptive signature representation. The amendment correctly acknowledges that the existing smooth comparison includes its piecewise time mapping. No additional anchor or excluded band is created for a retained excursion.

The new branch executes only after the existing classifier, grouping/cap, width, source-corner association, and stencil boundary/separation checks. It requires finite left and right estimates and the inclusive existing amplitude threshold. Nonfinite estimates retain rejection. Width and ambiguous-corner failures remain failures. A retained group is recorded but not appended to the reconstructed-jump list; the unchanged curve-building loop therefore retains its raw samples. Groups remain separated by the existing grouping rule, so this retention does not silently place a raw excursion inside a neighboring reconstructed band. Resolved groups follow the previous reconstruction logic and all residual accounting remains against the complete raw curve.

A matching narrow spike must still fit the original adaptive-resampling tolerance and point cap; an unmatched spike must still meet the original smooth-current comparison, which the synthetic regression demonstrates it cannot do when too large. Raw integrated current, energy, endpoint, activity/timing and control checks remain unchanged. The original 1 microamp smooth/jump/resampling limits, 100 fs timing bound and absolute reconstruction-charge ceiling remain enforced. Both comparison and independent signature generation use the shared profile-selected reconstruction path. Existing successful revision-4 reconstructions cannot enter this new branch, because that branch corresponds to an earlier terminal error; their reconstructed curves are unchanged. Model format 2 and bilinear prediction are unchanged, and acceptance remains guarded.

The optional raw_excursions diagnostic is emitted only for revision 5. Earlier reconstruction reports retain None with skip_serializing_if and omit the field, preserving their serialized structure. The new list is bounded by the existing candidate-group cap and remains subject to unchanged artifact/resource limits. Exact profile validation consistently selects revision 5 and its inherited corner/settings routes. Older semantics and exact identities remain supported; changed markers, arbitrary altered profiles and stale review records remain rejected.

The new profile changes only discontinuous-v4 to discontinuous-v5. All native decks, emitted source proofs, numerical settings, source/tool identities and inventories stay unchanged. Attempt 19 remains BLOCKED. The counterfactual replay is development evidence under the new definition and cannot substitute for a fresh native attempt or imply held-out accuracy.

## Verification inspected

- Independently checked the exact HEAD and clean finalized checkout.
- Independently hashed all 6,519 selected-identities.json entries against the reviewed build: zero mismatches.
- Independently hashed/measured runner, profile and manifest identities above and confirmed the sole profile-marker byte change.
- Inspected the production diff, reconstruction/retention and comparison paths, shared metric dispatcher, report serialization, exact selectors, complete-inventory/admission/refusal tests and scientific amendment.
- New synthetic coverage checks complete raw-spike preservation, unmatched-spike rejection, inclusive threshold behavior, adaptive-resampling size refusal, coexistence with resolved jumps, old report omission, excessive group width and ambiguous source-band rejection.
- Full inventory coverage checks all 6,804 identical native decks and emitted proofs, inherited settings, calibration admission, readiness misuse and stale/changed-profile refusal. The old revision-4 negative marker test was correctly updated to an unreviewed marker now that revision 5 is explicitly supported; its inventory assertions remain intact.
- Retained full-y2ctgwg6 logs show 964 Rust tests passed, four ignored, and 18 Python tests passed. Formatting and whitespace logs are empty success outputs. The earlier failed/intermediate checks are not treated as the final verification result.
- Inspected the failed-case counterfactual record and focused-v6aop123 passing log. All nine recorded reference validations/measurements, per-level controls and refinement checks pass under revision 5; smooth maxima are approximately 0.775145 and 0.824078 microamps. Original raw maxima remain explicitly reported above 1 microamp, and the one-sided route is correctly retained.
- Release build identity and three argument-only smoke records were inspected; they return intended argument rejections without native execution.
- Read-only inspection of the external operator script confirms its caffeinate helper uses only -i -w with the newly created runner PID, records the helper, and waits/releases it after runner exit. It does not change permanent power settings, the native recipe, child/resource limits or the reviewed source tree. The helper was not executed for this review.

No native run, repeated full suite, source edit or evidence mutation was performed during review. This actual artifact may be packaged into the version-2 record for the exact identified build, runner and profile. Approval covers the explicit provisional reconstruction revision and implementation, not a completed calibration, scientific accuracy claim or final acceptance. Held-out references, Task 10, R3, Docker, source provisioning and final-4 remain excluded.
