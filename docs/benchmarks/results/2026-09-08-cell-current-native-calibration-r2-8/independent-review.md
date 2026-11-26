# Independent affected-contract review: final settling observation

Reviewer role: independent; delegated final-review agent.
Reviewed implementation: `3ea10107b0b8accd5f991f933ae1320a96187666`.
Compared parent: `839f03a745b2f16c533d667463d04e07c21369e6`.
Verdict: **approved** for the exact final-settling calibration amendment and affected implementation.

This is my actual independent conclusion. No blocking findings were identified. This affected-contract review continues the prior reviewed calibration implementation; it does not claim completion of calibration or supply operator run authority by itself.

## Scope and verification

Reviewed the exact-profile selectors in inputs.rs, process.rs and types.rs, native-deck and option tests, calibration-final-settling.md and the retained attempt-7 result. Inspected the unchanged production trace parser/reference-control validation where the final settling recipe is used. Confirmed a clean checkout at the stated commit and parent. Verified all 1,287 entries in the current selected-identities map against the reviewed snapshot.

Independently compared parsed profile contents: the sole change from the preceding slopes profile is `final_control_recipe.settling_window`, from [+4 ns, +5 ns] to [+7 ns, +8 ns]. The exact new profile is 4,151,180 bytes with SHA-256 `14909a6b48ee79b5bd816d93d351d9c374f80457f7617390437214e16279b711`. All numerical options, stimulus data, grids, limits and other recipes are identical. Confirmed trace, deck, discontinuity, metrics and model source files are unchanged.

Inspected full-check `full-p5zvwcyb`: 943 Rust tests passed, four ignored; 18 Python tests passed; formatting/whitespace logs clean. The new regression compares all 6,804 rendered decks byte-for-byte with the preceding profile, checks the exact window/revision identity and rejects changed marked-profile bytes. Observed-option tests include all three new-profile levels. Read-only diff whitespace verification passed.

Inspected the saved failing trace's production replay result: old window rejected, new parser/reference/measurement route passed. The separate diagnostic audit contains 100 saved traces, all within unchanged current/voltage spread and drift bounds in the later window; the original window fails only call-0099. Its nominal-time diagnostic limitation is correctly stated, and the failed trace has a separate production replay using its measured origin. These results are software/development evidence, not new native proofs or complete refinement validation. No native or duplicate full-suite execution was performed by this reviewer.

## Scientific and boundary assessment

The amended observation samples the final nanosecond of the already simulated and analyzed window, using an unchanged one-nanosecond duration and the same stability/logic/endpoint-agreement limits. This is a uniform calibration choice with a concrete endpoint purpose, not a tolerance fitted to the observed spread. All events and corresponding final controls use the same recipe. The earlier +4–5 ns samples remain in the raw full-window waveform, charge/energy and applicable comparison calculations; moving the endpoint observation does not discard those samples.

Production code uses the selected recipe consistently for final input/state settling, endpoint current extraction, revalidation, and final event/control voltage agreement. This necessarily changes where final endpoint means are observed, as the amendment states, while preserving their comparison tolerances. Preparation and initial controls remain unchanged. Existing coverage and finite-window checks remain mandatory, including the end of the analysis window.

The exact new hash selects the same revision-2 classifier and native settings. Both earlier revision-1 profiles and the preceding revision-2 profile retain their old behavior. Unknown or altered profiles remain refused. The model remains version 2 with the new profile binding, and legacy acceptance remains guarded. R3, source/tool admission, run identities, inventories and resource caps are unchanged.

## Limits and next boundary

The saved traces do not prove every remaining condition will settle, and the replay does not establish the failed condition's complete three-level/control convergence. A fresh run can legitimately fail another settling, control, comparison or resource check. Existing failed labels and measured checkouts remain immutable; the old result is not relabeled as passing. This amendment must not be described as held-out or silicon accuracy validation.

A fresh calibration still requires this finalized clean commit, its rebuilt executable, the exact new profile, a new version-2 binding, a fresh label and all standing source/readiness/issue/resource prerequisites and operator authority. No held-out reference, Task 10 acceptance, R3 execution, Docker, source provisioning or final-4 run is approved by this review.
