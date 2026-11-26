# Independent affected-delta review: local-slope jump classification

Reviewer role: independent; delegated final-review agent.
Final reviewed implementation: `839f03a745b2f16c533d667463d04e07c21369e6`.
Reviewed change base: `0657880e385176dd73e4654c75d530ec388e114f`.
Intermediate implementation reviewed: `e8cb02a84756ee91f11e0b8530ca3ef65fac4d6b`.
Verdict: **approved** for revision-2 classification and this exact calibration implementation/profile.

This is my actual independent conclusion after reviewing the affected delta and its corrective follow-up. One initial contract-correctness finding was fixed; no unresolved blocking findings remain. The finding is retained separately in `independent-review-initial-finding.md`. This review continues the earlier complete discontinuity-contract review; it does not claim a simulator pass or supply operator execution authority by itself.

## Review scope and verification

Inspected discontinuity.rs, reference/signature reconstruction selection in metrics.rs, exact-profile admission/representation selectors in inputs.rs, process.rs and types.rs, native-deck/option tests, the revision-2 amendment and the retained attempt-6 result. Verified the final checkout is clean, the correction's parent is the reviewed intermediate commit, and all handoff selected identities match the final snapshot.

Independently compared the profile to its predecessor: only the representation marker changes from `discontinuous-v1` to `discontinuous-v2`. The exact new profile is 4,151,180 bytes, SHA-256 `141c134c337acc9bf4d84cb3ca3f4525edd270bbda39597f8d0cf68556c261f7`. Native options, grids, resources, model implementation and deck implementation are unchanged.

Inspected full-check `full-156m4hyb`: 941 Rust tests passed, four ignored, and 18 Python tests passed, with clean formatting/whitespace logs. After the narrow correction, focused log `focused-q2aikbrp/01-cargo.log` shows all seven discontinuity tests passing, including the new boundary regression. The full suite was not unnecessarily repeated by the reviewer. Read-only diff whitespace verification passed. Inspected saved attempt-6 production replay: revised checks pass while original raw maximum failures remain explicitly false-budget diagnostics. This is development replay, not new measurement evidence.

## Scientific and implementation assessment

Revision 2 adds a necessary candidate test rather than enlarging a reconstruction exemption: the raw interval increment must disagree with both local one-sided slope predictions by more than the existing current bound. An explained steep recovery remains part of the raw smooth curve and stays subject to the smooth comparison and resampling checks. It is not filtered away. The existing grouped-feature width, estimation bands, jump count, current/amplitude/timing bounds, total absolute residual-charge bound and raw integrated-current/energy checks are unchanged. Overshoot in actual reconstructed bands remains measured by the same absolute residual gate; cancellation cannot remove its error.

The original profile hashes still select revision 1. Only the new exact profile and explicit revision marker select local-slope classification. Reference refinement and model signature construction use the same selector. Model format 2 remains valid because the stored one-sided representation has not changed; the profile hash distinguishes classification rules. Prediction interpolation and the legacy acceptance refusal remain unchanged.

Synthetic regressions establish that steep linear recovery is retained across sample spacings, a jump can remain separate from its steep recovery, and unclassified spikes/excess reconstruction charge still fail. Native tests exercise all 6,804 deck instances and altered-profile refusal; option tests cover the new profile's three levels.

## Finding resolved

The intermediate helper returned true when the interval's continuation stencil reached outside the window, incorrectly assuming the later midpoint-centered estimation band would reject it. Those are different bands. The final implementation now explicitly errors whenever either required stencil reaches or crosses the window boundary. The new regression tests both window sides and verifies that revision 1's midpoint band alone would have allowed those examples. The amendment now states the explicit refusal. The correction is narrow, fail-closed and preserves revision-1 behavior.

## Limits

This remains a numerical representation rule, not proof that classified transitions are intrinsic physical discontinuities or that residual charge has a validated network effect. Misclassification can still cause a legitimate later failure; the limits must not be raised merely to fit future failed runs. A new native attempt still requires a fresh label, this final clean commit, a rebuilt executable, the exact profile and a newly bound version-2 record with all standing readiness/issue/source/resource prerequisites. Earlier attempts remain immutable failures under their own contracts.

No simulator, Docker, source provisioning, held-out reference, Task 10 acceptance or final-4 execution was performed or independently authorized by this review.
