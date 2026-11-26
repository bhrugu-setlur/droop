# Independent final affected scientific and code review

Reviewer role: independent. Verdict: **approved**.

Implementation commit: `3c67620a8f04f5424957bd3fee983c5ce362629c`.
Compared with consumed parent: `0996d479d003c70d75b4f33159c2fe8cbea4ada6`.
Runner SHA-256: `7bddb8bfa4c2713d94f435c7c7829d5c0d0d010d79288c936b3e1e319f88c672`; length 2,562,736 bytes.
Profile SHA-256: `9b29f1b8a6b92ddd9975434369d15b4dd0dce9fe9f234e7b1bcb59aa732cb0ff`; length 4,151,305 bytes.
Manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings

No blocking findings in the affected implementation or provisional scientific contract.

The amendment accurately distinguishes the proposed solver setting from every scientific pass criterion. Attempts 15 and 16 failed before the later MUX2 condition, and increasing ITL4 did not change the two compared trace Values sections. That observation does not prove the internal cause of timestep rejection. An intermediate charge schedule is a defensible provisional calibration experiment: it remains tighter than attempt 14 while relieving part of the stricter absolute charge allowance used by attempts 15/16. The dimensional 1 microamp times 1 fs rationale supplies a numerical starting point, not an analytical bound on current error or an assurance of success. All original measured-error and classification checks must pass anew; successful native execution alone is insufficient.

The exact new profile changes only the existing three charge_tolerances_c values to [1e-21, 5e-22, 2.5e-22]. I independently compared parsed profiles with that array removed and found no other JSON change. The finest value's longer decimal spelling maps to the intended f64; the existing Rust parse/array-comparison regression passed. No parser-wide change or approximate equality was introduced. The expected-charge validation selects the new schedule only for the exact new hash; older profiles retain their original arrays, and changed marked profiles fail before native admission.

The new hash is consistently added to the exact calibration admission, breakpoint, representation, preparation-guard and ITL4 selectors. The precision helper retains the old schedules and returns the new charge values with unchanged VNTOL/TRTOL. ITL4 remains 100 and is still verified against actual diagnostic output. Existing rendering and observed-option binding share these helpers. The full-inventory check demonstrates that only the CHGTOL token changes across all 6,804 decks and emitted input proofs remain identical.

No production deck, diagnostic parser, discontinuity, metric, trace, model or process-cleanup logic changes. All scientific pass limits, comparison windows, reconstruction/classification bounds, input/preparation waveforms, original R2 RELTOL/ABSTOL, solver integration and maximum timesteps, duration, source/tool identities and resource ceilings are retained. Historical sixth READY evidence remains a prerequisite rather than a measurement of the new settings. Previous failures remain immutable failures; every new reference must be acquired and validated. Held-out references and Task 10 acceptance remain excluded.

## Verification inspected

- Independently checked exact HEAD and clean checkout state.
- Independently hashed all 3,103 selected-identities.json entries against the finalized checkout: zero mismatches.
- Independently hashed/measured runner, profile and manifest identities above and checked the sole parsed profile-array difference.
- Inspected affected diff, actual changed-file inventory, selectors and exact-profile validation, full-inventory/admission/refusal regression, observed-option test coverage and scientific/readiness documentation.
- Complete-inventory coverage checks exactly one CHGTOL replacement, otherwise identical deck text, identical emitted waveforms, retained guard/ITL4, correct calibration admission and stale/mutated-profile refusals.
- Observed-option coverage includes this profile at every refinement level and retains charge/voltage/truncation/ITL4 mismatch and missing-setting rejection.
- Retained full-m1ztv31v logs show 956 Rust tests passed, four ignored, and 18 Python tests passed. Formatting and whitespace logs are empty success outputs. Focused-jr44_le3 and focused-ojy7oiai show successful inventory and observed-option checks.
- Release build identity and three argument-only smoke records were inspected; they show intended argument rejections without native execution.

No native execution, repeated test suite, source edit or evidence mutation was performed for this review. This actual artifact may be packaged in a version-2 review record for the exact identified build and profile. Approval covers the bounded provisional experiment and implementation, not a calibration pass, scientific accuracy result or acceptance authorization.
