# Independent final contract and code review: calibration revision 6

Date: September 10, 2026.
Reviewer: independent Codex reviewer, separate from the implementing agent.
Decision: **APPROVED for the exact provisional revision-6 calibration amendment and implementation identified below. No blocking findings.**

This is the actual final affected contract/code review, performed after the recorded deterministic checks passed. It supports preparation of a fresh version-2 review binding and the existing checked calibration route. It is not a calibration success, an accuracy result, a replacement for fresh admission/preflight, or authorization for held-out acceptance. The reviewer did not invoke a simulator or alter source or measurement evidence.

## Exact reviewed identities

- Implementation commit: `3392ec9c7ad930873904e2094488ec74193e359f`.
- Consumed parent: `7bb9abbc2d51a263cbe0774766e359b4e5555c5d`.
- Runner SHA-256: `00a912a6fa04ec5922f613e21d00693d63a01317a10d9be22cc6503473fbee49`; 2,605,152 bytes.
- Input manifest: `fixtures/cell-current/input-manifest-r2-calibration.json`; SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`; 62,607 bytes.
- Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-mixed-provisional.json`; SHA-256 `70b624bf189b2eba8ac2d2feaddaa579363c07cd7d2ae69523d29c0832c7650c`; 4,151,305 bytes.
- Amendment: `docs/development/calibration-mixed-comparison.md`; SHA-256 `fac1f8a30fb3c57545c1c6c4c386c2d6e6797940545aed99adb92fbea1f10d9d`.

The reviewer independently checked HEAD and its direct parent, confirmed empty Git porcelain status, hashed the runner/input/profile, and verified all 6,968 selected build identities against `selected-identities.json`. All matched. Changed source, profile and development-document bytes match the development tree whose checks were recorded. The profile differs from revision 5 only by replacing `discontinuous-v5` with `discontinuous-v6`.

## Contract and implementation findings

The implementation follows the previously assessed narrow alternative. The original raw-first comparison remains first. Equal detected jump counts retain the previous complete comparison and its failures. Unequal counts alone enable the mixed route, after both full revision-5 reconstructions succeed.

Matching considers time alone at the inclusive 100 fs bound. Multiple candidate partners fail, reversed pair order fails, and opposite directions fail. Current-error values do not select a pairing. Comparison curves are rebuilt from original raw curves, using only matched reconstruction bands. Unmatched knots remain present and gain no reconstruction band or time-map anchor. The full smooth maximum includes them under the existing monotone matched-jump time map. Both selected reconstructions recompute complete signed/absolute residuals; the existing absolute residual bound remains enforced.

Matched one-sided current, signed amplitude, timing, smooth-current, raw charge/energy and the other reference/control checks remain intact. Every independent signature still uses complete revision-5 reconstruction and adaptive resampling before refinement is accepted; comparison curves cannot replace stored signatures. The new optional diagnostics preserve older serialization and identify the mixed basis, matched times, unmatched times and pair residuals. Counts follow from array lengths.

The amendment correctly states that unmatched jump-amplitude and timing checks are not performed. Raw-segment agreement does not establish the same amplitude bound: opposite sub-1-microamp errors can imply nearly 2 microamps amplitude discrepancy. This limitation is an explicit alternative claim, consistent with the existing raw-first precedent, rather than an assertion of complete one-sided agreement. The September 8 scoped development authorization covers this amendment; it does not include changed stimulus, filtering, relaxed numerical limits or retrospective revision of old results.

Exact profile parsing and selectors enable revision 6 without changing old profile semantics. Native settings and rendered inventory equality are exercised across all 6,804 calibration children. Admission tests accept the exact fresh calibration profile/review combination and reject readiness use, an old review, an unknown marker and altered bytes. Model format 2 and prediction remain unchanged. The legacy held-out/Task 10 guard remains in place, and a future acceptance extension must explicitly implement and report the intended comparison definition. No R3, Docker, provisioning, final-4, cleanup ownership or public network boundary change is included.

## Verification examined

The reviewer examined retained logs rather than rerunning an already passing full suite:

- `full-0xltd7xe`: summed Rust result records show 968 passed, zero failed and four ignored; Python reports 18 passed. Formatting and whitespace logs are empty, consistent with the completed check wrapper. An independent affected-diff whitespace check also passed.
- `focused-e6g89p5z`: six tests passed. The source tests cover retained raw knots, an excessive unmatched feature, symmetric use, ambiguity in either direction, opposite directions, the inclusive timing bound, reversed order, equal-count failures, classification refusal, legacy serialization and native profile/inventory boundaries.
- `focused-b4_4yyan`: two offline production replay tests passed. The saved results for calls 1134 and 1224 report successful per-level controls, refinement and three independently checked signatures.
- Call 1224 uses the original raw criterion for coarse/middle (0.804543 microamps) and the explicitly mixed criterion for middle/finest (smooth maximum 0.868085 microamps). It retains the original failing middle/finest raw maximum of 1.554765 microamps and identifies the unmatched finest-trace feature. Call 1134 retains the existing one-sided comparison. These are development replays, not new native measurements.
- `release-smoke-checks.json` records the exact runner refusing incomplete commands with exit 2 before native execution.

The reviewed build adds the sealed attempt-20 archive; all 6,957 archive paths in its diff are additions under that attempt, with no changes to earlier archived paths. The selected-identity verification covers these additions. The separate preservation record reports 67,384 historical archive identities, original staging and consumed builds preserved; the reviewer inspected that record but did not repeat its entire historical audit. Attempt 20 remains BLOCKED.

## Remaining boundary

A fresh exact version-2 record, the actual readiness prerequisites and the normal checked input/resource admission must still precede any fresh, uniquely named calibration measurement. This review does not waive those checks. No model, general accuracy, held-out acceptance or final-4 claim follows from this approval.
