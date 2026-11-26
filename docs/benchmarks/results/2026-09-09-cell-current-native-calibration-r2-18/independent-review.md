# Independent final affected scientific and code review

Reviewer role: independent. Verdict: **approved**.

Implementation commit: `96c5420bb96d1cb815250855a03ebd06fd280c9f`.
Compared with consumed parent: `3c67620a8f04f5424957bd3fee983c5ce362629c`.
Runner SHA-256: `f0160cfe420c04c9c0ef9eef5b0238c1d761e6d1f5bac1c33b759c30300f4901`; length 2,560,224 bytes.
Profile SHA-256: `2b6d50d1d0511764f0f333c4a9b83339b04535d4c33b8e6b1c2ae33a7e592c80`; length 4,151,305 bytes.
Manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings

No blocking findings in the affected implementation or provisional scientific contract.

Attempt 17's retained result supports a targeted investigation of the coarse calculation: the coarse/middle jump-limit comparison fails while the middle/finest comparison passes. That is evidence of disagreement between resolutions, not proof of a specific solver mechanism or of which waveform is physically correct. The amendment correctly retains that distinction. Tightening only coarse CHGTOL is a defensible provisional numerical experiment; it neither relaxes the 1 microamp criterion nor modifies classification to excuse the original failure. Matching coarse and middle CHGTOL still leaves successively halved maximum timesteps and tighter VNTOL, preserves both required comparisons, and does not collapse the resolutions into identical calculations. The later event-13 condition remains untested and no cure is promised.

The exact profile changes only charge_tolerances_c[0], from 1e-21 to 5e-22 C. Independent parsed JSON comparison confirmed both finer values and every other field remain equal. The finest decimal spelling remains unchanged. The exact-profile validator and execution helper agree on [5e-22, 5e-22, 2.5e-22]; previous profiles retain their previous schedules. The new hash is consistently included in the checked calibration, breakpoint, preparation-guard, ITL4 and representation selectors. Unknown or modified marked profiles remain inadmissible; matching fresh version-2 identity and calibration-only admission remain required.

The production change consists only of the exact identity/schedule selectors and validation branches. Rendering and observed-option binding use their existing shared settings helper. The full-inventory regression proves exactly 2,268 coarse CHGTOL substitutions, 4,536 byte-identical finer decks and identical emitted input proofs throughout. ITL4 remains 100 and observed binding remains enforced. No source waveform, window, timestep, other solver setting, resource ceiling, scientific pass limit, classifier, reconstruction, model, trace processor or cleanup implementation changes.

The documentation preserves attempt 17 as BLOCKED, requires fresh reference acquisition and validation, and treats the sixth READY summary as historical prerequisite evidence. It makes no model accuracy claim and does not extend authority into held-out references or Task 10 acceptance.

## Verification inspected

- Independently checked the exact HEAD and clean finalized checkout.
- Independently hashed all 5,704 selected-identities.json entries against the reviewed tree: zero mismatches.
- Independently hashed/measured the runner, profile and manifest identities above and verified the sole profile-array-element change.
- Inspected the affected diff, actual changed-path inventory, exact selectors and validation, complete-inventory/admission/refusal test, observed-option coverage and scientific amendment.
- Complete-inventory coverage checks changed coarse versus identical finer deck counts, exact CHGTOL substitution, unchanged waveforms, retained guard/ITL4 and stale/modified-profile refusals.
- Existing observed-option coverage includes every new level and retains charge/voltage/truncation/ITL4 mismatch and missing-value rejection.
- Retained full-1hhtdvjq logs show 957 Rust tests passed, four ignored, and 18 Python tests passed; formatting and whitespace logs are empty success outputs. The new inventory test passes in that full check. The earlier focused-dxfgyui2 and focused-xldafprc checks passed with a redundant-match warning; the reviewed source removes that redundant arm and the final full log has no unreachable-pattern warning.
- Release-build identity and three argument-only smoke records were inspected; the smoke commands returned intended argument rejection without native execution.

No native run, additional test suite, source edit or evidence mutation was performed for this review. This actual artifact may be packaged in a version-2 record for the identified clean implementation, runner and exact profile. Approval covers the provisional experiment and implementation, not a calibration pass, scientific accuracy result or final acceptance authorization.
