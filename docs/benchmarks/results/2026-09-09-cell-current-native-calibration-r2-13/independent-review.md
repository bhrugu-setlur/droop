# Independent affected-code review: unlinked temporary-file observations

Reviewer role: independent; delegated final-review agent.
Reviewed implementation: `d9281f275e311b9446c064ed8c79751e7a4688d2`.
Compared consumed parent: `1b14199e5d1d41dda477c3c0ddd02447973813a9`.
Verdict: **approved** for the narrow regular-file link-count correction using the unchanged calibration profile.

This is my actual independent conclusion. No blocking findings were identified in the affected change. The review does not establish the unrecorded link count from attempt 12, claim calibration success, or independently supply operator execution authority.

## Inspection and verification

Reviewed the complete process.rs delta, its no-follow metadata/type-checking caller, byte accounting and new deterministic test. Read the documentation, immutable attempt-12 result and separate synthetic path lookup/unlink reproduction. Confirmed clean HEAD and parent and verified all 1,564 handoff selected-identities entries against the reviewed snapshot. Scientific/profile, trace/deck, model, metrics, discontinuity and coordinator source files are unchanged.

Inspected final full-check `full-bqo993w5`: 951 Rust tests passed, four ignored; 18 Python tests passed; formatting and whitespace logs clean. Read-only diff whitespace verification passed. The implementer disclosed an earlier unchanged fake-Docker reader-cleanup assertion failure, then focused and full retry success without unrelated source/test edits; the retry is not described as an uninterrupted initial pass. No real Docker, simulator or repeated full suite was run by this reviewer.

The new deterministic open/unlink regression obtains real metadata with link counts one, two and zero. It verifies ordinary and zero-link files both charge their size, two-link files fail with the observed count, and zero-link observations still fail byte-cap and arithmetic-overflow checks. The existing transient-entry, missing-root, dangling-symlink, hard-link, depth/entry and fake-child overflow guard tests remain in the passing suite.

## Assessment

A zero-link regular-file metadata observation denotes an unlinked inode, not an additional hard link. The separate synthetic path lookup reproduction demonstrates that this can be observed during concurrent unlink on the current system. The failed native attempt did not retain its count, so this remains a concrete correction to an overbroad guard rather than proof of that attempt's exact cause.

The helper is called only after the unchanged no-follow lookup and regular-file classification. On Unix it rejects counts greater than one and includes the numeric count in the private diagnostic. Counts zero and one proceed through the same checked byte addition and cap check, so accepting an unlinked observation does not excuse its observed size. Non-Unix behavior retains the existing regular-file accounting path. No directory, symlink or special-file handling is moved into or bypassed by the helper.

Root absence, descendant lookup errors other than the previously reviewed NotFound cases, entry/depth bounds, unknown-output refusal and process-group cleanup remain unchanged. The monitor is still a polling observation, not a filesystem quota or atomic tree snapshot. The new logic does not claim control over mutations between observations and does not introduce a retry or cleanup exemption.

The exact scientific profile remains `c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff`. Native settings, stimulus, source identities, observation windows, numerical comparisons and acceptance boundaries are unchanged. Old evidence remains failed and immutable; the synthetic reproduction is not presented as a native measurement.

## Remaining execution boundary

The next run may still reveal a true extra hard link or another process/scientific failure. Fresh calibration requires this finalized clean commit, rebuilt executable, unchanged exact profile, newly bound version-2 review record, fresh label and all standing readiness/source/issue/resource prerequisites and user authority.

No held-out reference, Task 10 acceptance, R3 execution, Docker, source provisioning or final-4 action was performed or independently authorized by this review.
