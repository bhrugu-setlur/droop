# Independent affected-contract review: raw-first comparison

Reviewer role: independent; delegated final-review agent.
Reviewed implementation: `364d8db867d953c6da37854dccb8dcd6b50ec29f`.
Compared parent: `3ea10107b0b8accd5f991f933ae1320a96187666`.
Verdict: **approved** for the exact revision-3 calibration comparison and affected implementation.

This is my actual independent conclusion following source, contract and verification-evidence inspection. No blocking findings were identified. This review continues the prior reviewed implementation and does not claim calibration completion, full one-sided convergence for raw-route pairs, or independent operator execution authority.

## Reviewed evidence

Reviewed the raw-first amendment, attempt-8 result, metrics.rs route selection and result serialization, profile admission/representation selectors, native-deck tests and observed-option test extension. Inspected the complete surrounding refinement flow to confirm required checks still run. Confirmed clean HEAD and the stated parent, and verified all 1,781 selected-identities entries against the snapshot.

Independently compared parsed profiles: the sole change is `current_representation` from `discontinuous-v2` to `discontinuous-v3`. The new profile is 4,151,180 bytes, SHA-256 `26e3234c82f39634f9476ef19aed19c2c41274e916792c45b00f9a81834f333a`. Confirmed discontinuity/classification, trace parsing, model and deck implementation files are unchanged. Native parameters, observation/analysis windows, grids and bounds retain their preceding values.

Inspected successful full-check logs `full-u7qs_1zz`: 945 Rust tests passed, four ignored; 18 Python tests passed; formatting and whitespace logs clean. The implementing agent disclosed an earlier unchanged R3 fake-process assertion failure followed by focused/full success without source edits; the successful retry is not presented as an uninterrupted initial pass. I did not duplicate the full suite. Read-only diff whitespace verification passed.

The regression directly demonstrates that subdivision of an identical linear raw segment can change the classifier's topology while leaving the exact raw comparison zero. It covers inclusive 1 microamp raw acceptance, above-bound topology rejection, and mandatory one-sided timing pass/refusal when raw comparison fails. Exact-profile/deck tests preserve all 6,804 deck bytes against the preceding profile, retain old route selectors, and reject altered marked-profile bytes. Observed options cover the new profile at all three levels.

Inspected the saved nine-trace production replay: both adjacent pairs report `current_comparison_basis: raw_full_window`, retain their actual raw maxima (approximately 0.478151 and 0.440294 microamps), and omit unperformed `discontinuous` comparison fields. The independent reconstruction/signature records remain present. This is development replay of an immutable failed attempt, not a relabeled native pass.

## Scientific-contract and implementation assessment

The amendment defines an explicit alternative current-comparison contract. A full-window raw maximum at or below the original 1 microamp bound is directly sufficient for its raw branch. Above that bound, the complete previously reviewed one-sided branch is still mandatory. This is a defensible way to retain the original current criterion when it already succeeds without treating sample-density-dependent feature counts as an additional universal physical claim. It is not equivalent to demonstrating every one-sided timing/amplitude/topology check, and the document and result schema correctly avoid that implication.

The raw maximum is computed from the unchanged raw piecewise-linear curves on their union of knots before branch selection. The selected route cannot silently admit a larger raw error: its comparison must either satisfy that original inclusive bound or successfully complete the existing reconstructed comparison. Original maxima remain in every pair's result. New evidence labels the selected basis and omits checks that were not performed, instead of manufacturing successful jump diagnostics.

The branch does not skip the remainder of refinement. Every level's signature reconstruction/resampling still runs independently before pair comparisons, so raw-route acceptance cannot bypass reconstruction residual-charge or signature error/cap checks. Raw integrated-current/energy, endpoint, activity relation/timing and static-control checks remain mandatory. All raw samples remain available to the original comparisons; no smoothing, exclusion region or new numeric allowance was introduced.

Only the new exact profile selects raw-first behavior. Earlier discontinuous profiles retain their mandatory one-sided pair comparison; continuous legacy profiles retain their original raw route. Local-slope classification remains revision 2, the stored representation/model remains version 2 and its profile binding distinguishes the comparison contract. Bilinear prediction and the separate acceptance guard remain unchanged. Existing R2 admission, tool/source identities, resource caps and guarded R3 entry points are preserved.

## Remaining limits

Revision-3 calibration can pass pairs that lack matching detected jump topology; such pairs must be described as passing the raw criterion, not all one-sided diagnostics. The eventual acceptance contract must explicitly preserve the chosen comparison meaning and reporting, subject to its separate authorization. No held-out or silicon accuracy is established here, and the still-unmeasured conditions may fail other required checks.

A fresh native run requires this exact finalized commit, a rebuilt executable, the exact profile, a newly bound version-2 record, a fresh label and all standing readiness/source/issue/resource prerequisites and user authority. Existing attempt-8 evidence and its consumed build remain immutable. No simulator, held-out reference, Task 10 acceptance, R3 execution, Docker, source provisioning or final-4 action was performed or independently authorized by this review.
