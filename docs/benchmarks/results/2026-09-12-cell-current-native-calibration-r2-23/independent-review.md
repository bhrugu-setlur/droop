# Independent final contract and code review: calibration revision 8

Review completed September 12, 2026 UTC (September 11 local time).
Reviewer: independent Codex reviewer, separate from the implementing agent.
Decision: **APPROVED for the exact provisional revision-8 implementation and the identified operator helpers below. No unresolved blocking findings.**

This is the actual final affected contract/code review after the recorded deterministic checks. An archival completeness gap found during review was corrected and its affected tests reviewed before this decision. Approval supports a fresh version-2 binding and the existing checked calibration route after admission/preflight. It does not establish calibration completion, accuracy, held-out acceptance, or a passing original-contract result. The reviewer did not invoke a simulator or modify source or measurement evidence.

## Exact implementation identities

- Implementation commit: `fbf53f390d4b2e5690fbc03695c558ba35b3559d`.
- Direct consumed parent: `c3abf6e4d380ce09b83284b4b096f901a3e2e5f9`.
- Runner SHA-256: `fd5ff07e7f7a54cbfb6c7dcfd01005c4474c08908389976c606f1a07df23e012`; 2,646,688 bytes.
- Input manifest: `fixtures/cell-current/input-manifest-r2-calibration.json`; SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`; 62,607 bytes.
- Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursion-timing-provisional.json`; SHA-256 `c358e4ed7cc306ca6f94d1dff5617c07a025e5b95fc4a1bbc71f87e0fe50afdd`; 4,151,305 bytes.

The reviewer independently checked clean Git status, HEAD/direct parent, runner/input/profile hashes, all 13,406 selected build identities, and equality of changed production/profile/development-document bytes with the tested development tree. The sole profile change from revision 7 is the `discontinuous-v8` marker. The parent remains clean and its runner retains SHA-256 `35c4c14ded5f567b868343532cebd546aed0928c210605b32ddd469ca5b007fb`.

## Numerical contract and implementation

Reviewed the affected source diff, exact-profile selectors and admission/refusal tests, `docs/development/calibration-excursion-timing.md`, the readiness-review amendment and recorded checks. The sealed attempt-22 archive remains a historical failed measurement, not new passing evidence.

Revision 8 preserves classification and independent signature construction. The raw-first criterion still precedes the revised comparison. Raw-excursion pairing uses independently detected estimation times, the existing inclusive 100 fs bound and the existing mutually unique, ordered, same-direction matching rule. A nearby resolved jump prevents a competing raw-excursion pairing. Selection does not inspect waveform comparison errors or search for a favorable shift.

For overlapping raw intervals, the intersection midpoint supplies a common unshifted anchor; a corresponding prescribed input-corner pair takes precedence. Disjoint intervals retain their independently estimated pair. Both estimated and applied shifts are bounded and reported separately. The anchors join resolved-current jumps, prescribed corners and endpoints in the existing exact piecewise-linear mapping. Crossed or inconsistent anchors fail. Both equal-count and mixed comparisons apply the policy once, without a fallback mapping after failure.

Every original raw sample remains in the compared curve. There is no new reconstruction band or substituted jump for a raw excursion. The full mapped current maximum still checks those samples at the existing 1 microamp bound. Missing or different peaks and excessive unpaired shifts are not exempted. New diagnostics describe raw-feature timing; they do not assert reconstructed-jump amplitude or one-sided-limit agreement for raw excursions. Existing resolved-jump and mixed-comparison checks remain intact.

All independent reconstruction/resampling, raw charge/energy, voltage, endpoint, control, timing, model-size and resource gates remain fixed. The new exact marker leaves old profile semantics and serialization intact. Model format 2, prediction and the guarded held-out/Task 10 entry remain unchanged. The amendment falls within the standing scoped discontinuity-development and calibration-fix authority. It introduces no condition-specific coordinate, relaxed limit, filtered stimulus, R3, Docker, provisioning or final-4 work.

## Verification examined

The reviewer examined retained logs rather than repeating the already passing full suite:

- `full-g9duf0x3`: summed Rust results show 977 passed, zero failed and four ignored; Python reports 18 passed. Formatting and whitespace logs are empty in the completed check-wrapper run. An independent affected-diff whitespace check passed.
- `focused-d9yisrk6`: three passed. Relevant source tests cover timing alignment while preserving raw samples, changed/missing peaks, excessive shifts, overlap with a common anchor, prescribed-corner precedence, ambiguity, opposite directions, resolved-jump competition, unmatched reporting, crossing refusal, signature size limits and old serialization.
- `focused-3zabvosl`: 280 offline replay tests passed. The reviewer separately examined all 280 report outcomes, covering 2,520 trace checks and 840 independent event signatures, with successful controls/refinement and no reported errors.
- Previously passing condition 190 retains common unshifted anchors and passes with smooth maxima 0.418369 and 0.733782 microamps. Former stopping condition 279 passes with smooth maxima 0.367861 and 0.427528 microamps. Original raw failures remain reported. These are diagnostic replays of saved traces, not new native measurements or retrospective upgrades of attempt 22.
- Native tests compare all 6,804 rendered calculations, emitted-input proofs and solver tolerances with revision 7. Exact new calibration admission is accepted; readiness use, an old review, unknown marker and altered bytes are refused. Recorded release smoke checks refuse incomplete commands with exit 2 before native execution.

The first prototype regression and its correction remain distinct. The overlap rule is based on independently recorded intervals, not a condition-specific exception. Passing the complete available replay corpus supplies regression evidence for those conditions; it does not establish convergence for unrun conditions or general waveform accuracy.

## Archive storage and resolved review findings

Reviewed `docs/development/calibration-archive-storage.md` and the task-owned cloning, archive, sealing, preflight, run and build-preparation helpers. The native reservation remains 150,827,172,096 bytes, within its unchanged 144 GiB limit. The new operator allowance adds 8 GiB for archive metadata/bookkeeping, requiring 159,417,106,688 free bytes (about 148.47 GiB) instead of reserving a second complete data copy.

The archive copier uses `fclonefileat` with retained no-follow source-file and destination-directory descriptors, same-filesystem checking, exclusive destination creation, independent regular-file identities, byte-count checking and SHA-256 comparison. It has no full-copy fallback. Native sources remain intact on failure. Raw files are retained verbatim, with explicit identity encoding/path/length/hash records and archive-local Git ignore/attribute rules that preserve bytes. Copy support and private-write independence were exercised by the retained probe and descriptor tests; unsupported copying, occupied destinations, symlink and directory sources are refused.

The initial archive loop could silently skip missing returned files or directories, and its former seal indexed only files present. That was an actionable completeness gap. The final helper now requires returned native directories and both files before copying. `archive_check.py` derives every required returned call from the completed native summary, requires the archived summary bytes to match, verifies all summary artifacts, raw/deck SHA-256 identities, returned identity records and raw encoding/path/length. It runs after archival copying and again before `seal-archive.py` writes its completeness record and final SHA index. The validator tests accept a complete archive and reject ten missing, altered, symlink, summary, identity or length failures; the native source remains unchanged. This resolves the finding without changing numerical code or rebuilding the reviewed executable.

Git object storage is separate from APFS block sharing. The archive helper does not stage files. Future prepare/resume helpers now require separate snapshot headroom of twice the selected input bytes plus 8 GiB before `git add`. The current completed snapshot has an explicitly retrospective check of recorded pre-staging free space, rather than a false claim that the new gate ran earlier. This later Git allowance is not included in the run/archive reservation and must be checked separately when needed.

Build preparation uses independent APFS clones from the checked clean parent. The argument-limit failure occurred before staging; the reviewed resume checks the empty index and exact overlaid bytes, then stages named paths through a NUL-delimited pathspec. Parent source/evidence and runner remain unchanged. No cleanup rule, native evidence cap or ownership boundary was broadened. The separate operator preservation audit covers historical files/staging/builds; this review does not claim to repeat its entire 88,094-identity historical audit.

## Reviewed operator-helper hashes

These helpers are outside the clean implementation commit. Their reviewed SHA-256 identities are:

- `archive_clone.py`: `b556d94e37e2469102c06fb88f6072274033b7c9f27c4eba2feb773eb00a6b57`.
- `archive_check.py`: `3af0bf8aa01ec926178f5b5a6967fe21d5045c047576000a7ce411e7e6a548ae`.
- `archive-attempt.py`: `3d1aea6575c9392d16a8581f9eec7581ca5884238b398aac1c48f483b7956852`.
- `seal-archive.py`: `c2d98154806d07fae24a4896895b76ef4afec7f3468d9bbb2c66b66ee0f7ac36`.
- `preflight.py`: `095cbe937b30c0ed3949c6af3d1f1089f4dd5883a947453790502c4c1614b63f`.
- `run-attempt.py`: `80437890a86638e2539c0a8d3bb798fd99cae8a71b956acfb4932a81740e2cbf`.
- `prepare-build.py`: `995c5c3daf5169de79c0266d1a5dd9358ced4349299d064e36bd9d9d89b912c8`.
- `resume-build.py`: `136ac08f38af099e3ca84d9867ad9ac1fb3bca5cd211605ed3aea131e075e035`.

## Remaining measurement boundary

Bind the exact reviewed build/profile and actual review in a fresh version-2 record. Then satisfy the unchanged source/tool/readiness admission, successful same-filesystem clone prerequisite, fresh storage check and unique unconsumed attempt label. The archive must pass the new completeness validator before sealing. No approval or numerical bound may be bypassed. A future full calibration pass supports only that provisional calibration inventory; held-out acceptance remains separate, frozen and explicitly authorized.
