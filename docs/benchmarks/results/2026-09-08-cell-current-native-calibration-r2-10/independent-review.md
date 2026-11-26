# Independent affected-contract review: prepared-state observation

Reviewer role: independent; delegated final-review agent.
Reviewed implementation: `825cfb0257d878361a7b9f9ba4d6bb813383be55`.
Compared parent: `364d8db867d953c6da37854dccb8dcd6b50ec29f`.
Verdict: **approved** for the exact preparation/initial observation-window calibration amendment and affected implementation.

This is my actual independent conclusion after reviewing the affected change. No blocking findings were identified. The review continues the earlier approved implementation and does not claim calibration completion, held-out accuracy, or independent operator run authority.

## Inspection and verification

Reviewed the new profile selectors in inputs.rs, process.rs and types.rs, the all-deck regression and observed-option test extension, the preparation-window amendment, attempt-9 result, and the small fake-process test correction in inputs_tests.rs. Inspected the existing event-window separation validator and the production trace/control observation paths reviewed previously. Confirmed clean HEAD and parent and verified all 2,132 current handoff selected-identities entries against the snapshot.

Independently compared parsed profiles and verified exactly 85 changed windows: all 84 preparation windows and the shared initial-control window move from [-5 ns, -4 ns] to [-3 ns, -2 ns]. After restoring those fields, profile content is identical. The exact new profile is 4,151,180 bytes, SHA-256 `c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff`. Trace, deck, discontinuity, metrics and model source files are unchanged. Native options, stimulus, analysis/final windows, numerical bounds, representation revision and grids remain unchanged.

Inspected successful full-check `full-zpjvhspq`: 946 Rust tests passed, four ignored; 18 Python tests passed; formatting/whitespace logs clean. Read-only diff whitespace verification also passed. The new regression verifies the 85 profile changes, canonical native-calibration admission and non-readiness admission, altered-profile refusal, selected comparison/classification semantics, and all 6,804 byte-identical decks. Option coverage includes all three levels of the new profile.

Inspected the saved failed control's production replay: the original window is rejected and the new parser/reference/measurement route passes. The separate diagnostic audit contains 268 retained raw traces and all pass its unchanged later-window spread/drift checks. This is diagnostic/development evidence; neither replay nor audit manufactures a new native proof or establishes the complete condition's refinement/control convergence. No simulator or repeated full suite was run by the reviewer.

## Assessment

The correction delays observation of the prepared initial state while keeping a one-nanosecond observation interval and unchanged current/voltage stability limits. Moving the initial-control recipe together with every preparation window applies a consistent observation time to event and control states. Existing validation requires each preparation and initial window to remain within coverage and end strictly before that event's widest legal measured ramp plus its crossing margin. That check runs for every event, so the later observation cannot silently include the measured transition.

This changes where preparation stability and initial endpoint means are assessed, as stated in the amendment; it does not raise their allowable spread, drift, state or control-agreement limits. Raw samples from the original window remain in the existing analysis and comparison data. No stimulus transition is moved, no simulation is lengthened, and no native condition is added. Later-window stability in saved traces does not prove all future conditions will settle or agree with their controls.

The exact new profile receives the same raw-first comparison, local-slope classification, version-2 model and native-setting selectors. Old profiles retain their previous observation windows and comparison meanings. Unknown or altered marked profiles are rejected. The acceptance guard, guarded R3 entry points, source/tool identity requirements, retained readiness prerequisite and resource ceilings remain intact.

The separate fake-process regression correction is test-only: its synthetic invocation deadline increases from one to ten seconds so the TERM-resistant descendant can start under suite load. The minimum elapsed assertion increases by the same nine seconds; the two-second grace expectation, ready-file assertion, timed-out state and final whole-group absence check remain. No production timeout, termination or cleanup implementation changes. The earlier full failure is therefore not concealed as an uninterrupted initial pass; the reported successful full result follows this focused test correction.

## Limits and next boundary

Existing attempts and consumed builds remain immutable failures under their own profiles. This review approves the scoped observation change, not a new accuracy claim or any further tolerance relaxation. A fresh calibration still requires the exact finalized commit, a rebuilt executable, exact profile, newly bound version-2 review record, fresh label and standing source/readiness/issue/resource prerequisites and user authority.

The next calibration attempt number is unrelated to Task 10 acceptance. No held-out reference, Task 10 acceptance, R3 execution, Docker, source provisioning or final-4 action was performed or independently authorized by this review.
