# Independent final affected scientific and code review

Reviewer role: independent. Verdict: **approved**.

Reviewed implementation commit: `b8ea11bb690a22c37e6a88fcfe5ddb9d3fad67c4`.
Compared with consumed parent: `f89c207090169feaf27fbc0580d58450806c37e5`.
Runner SHA-256: `95986681724bdb0f9b7276daf7891f615f0ebeef7254016b52cb14a40295f4a7`; length 2,562,384 bytes.
Profile SHA-256: `f7fa111fb0e2a5c5d0cc953574c1ce06ee3e3c0c338cea4cd5376c84fb66bef3`; length 4,151,252 bytes.
Input manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings and scientific scope

No blocking findings in the affected implementation or provisional experiment contract.

The sealed attempt-14 result reports 117 validated conditions and 1,062 returned native proofs, with the event-13 finest trace failing the existing isolated-jump classification rule. The diagnostic raw comparisons also exceed the unchanged current-error budget. The new change addresses numerical execution before any classification relaxation; it leaves the failed evidence failed. Tightening the absolute charge tolerance using the dimensional starting point 1 microamp times 1 fs divided by ten is defensible as a provisional calibration experiment, not an analytical current-error guarantee. The amendment correctly says relative tolerance may dominate and stricter charge settings may fail convergence or resource checks. It does not infer that the earlier combined precision failure was caused by only one setting.

The sole new profile field is charge_tolerances_c = [1e-22, 5e-23, 2.5e-23]. I independently compared parsed profiles after removing this field and found no other JSON change. The DTO fixes the array length at three and requires the exact reviewed profile hash/value combination. Altered marked profiles, inconsistent guard values and unknown charge schedules cannot enter the reviewed native route. The precision-settings helper selects the new schedule only for its exact profile bound to the calibration manifest. Its pre-existing schedules are unchanged; invalid refinement indices still return no settings.

The new profile inherits the same 1 ns preparation guard, original R2 RELTOL/ABSTOL, existing VNTOL/TRTOL, breakpoint construction and current-representation routes. No production deck, discontinuity, metric, trace, model, cleanup or measurement-coordinator code changes. Full-window comparisons, isolated-jump bounds, reconstruction limits, every numerical pass threshold, measured stimuli, grids, native duration, resource ceilings and source/tool identities remain unchanged. The historical sixth READY summary remains a prerequisite; the amendment explicitly states it did not measure these numerical settings and that fresh calibration must validate them. No held-out or accuracy claim is made.

## Verification inspected

- Exact HEAD and clean checkout were independently checked.
- All 6,107 entries in selected-identities.json were independently hashed against the finalized checkout; zero mismatches.
- Runner, profile and manifest identities above were independently hashed and measured.
- Complete non-evidence diff, exact profile difference, admission/settings selectors, observed-option test extension, full-inventory regression and scientific/readiness amendments were inspected.
- The full 6,804-call regression requires identical emitted-input proofs and identical deck text after replacing exactly one CHGTOL token. It also exercises new admission, readiness-route rejection, stale-review rejection and altered-profile rejection.
- Observed-option coverage exercises all three new levels and rejects charge, voltage or truncation mismatches and voltage-based truncation mode. The runtime continues to use the same settings helper for rendering and observation binding.
- Retained full-hlq1or40 logs show 954 Rust tests passed, four ignored, and 18 Python tests passed. Formatting and whitespace logs are empty success outputs. Focused-g5a8eru8 and focused-z_o0w9ro retain successful inventory and observed-option checks.
- Release build identity and three argument-only smoke records were inspected. Those commands returned the intended argument rejections without native execution.

No native run or extra test suite was launched for this review. No reviewed source, sealed evidence or staging was altered. This actual review artifact may be packaged into a version-2 record for the identified clean build and exact profile. Approval covers the implementation and provisional numerical experiment; only a fresh complete calibration can establish its result. Task 10 acceptance, held-out references, R3, Docker, source provisioning and final-4 remain outside this approval.
