# Independent final contract and code review: calibration revision 7

Date: September 10, 2026.
Reviewer: independent Codex reviewer, separate from the implementing agent.
Decision: **APPROVED for the exact provisional revision-7 amendment and implementation below. No blocking findings.**

This actual final affected contract/code review follows the recorded passing deterministic checks. It supports a fresh version-2 binding and use of the existing checked calibration route after its required admission/preflight. It does not establish calibration completion, accuracy, held-out acceptance, or a passing original-contract result. The reviewer did not launch a simulator, modify source, or alter measurement evidence.

## Exact identities

- Implementation commit: `c3abf6e4d380ce09b83284b4b096f901a3e2e5f9`.
- Direct consumed parent: `3392ec9c7ad930873904e2094488ec74193e359f`.
- Runner SHA-256: `35c4c14ded5f567b868343532cebd546aed0928c210605b32ddd469ca5b007fb`; 2,627,216 bytes.
- Input manifest: `fixtures/cell-current/input-manifest-r2-calibration.json`; SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`; 62,607 bytes.
- Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-aggregate-provisional.json`; SHA-256 `8729784c121f5a7ae8c5a506167cbadc9a26ca1fe6e6cac35a8e511a3a1d439c`; 4,151,305 bytes.

The reviewer independently confirmed clean Git status, HEAD/direct parent, runner/input/profile hashes, all 7,329 selected identities, and equality of changed code/profile/development-document bytes between the clean build and the tested development tree. The only profile byte change from revision 6 is the `discontinuous-v7` marker. Snapshot STATUS is intentionally a concise build checkpoint.

## Scope and findings

Reviewed the affected source diff, exact-profile selection/admission/refusal tests, `docs/development/calibration-aggregate-steps.md`, the readiness-review amendment, retained verification records, and the task-owned build-preparation/storage records. The sealed attempt-21 measurement archive is historical evidence, not a new passing result.

The added detector is a bounded moving-index scan of monotone current changes. It resets on nonzero direction reversal, limits candidate spans to the existing 1 fs width, selects a shortest qualifying suffix at each endpoint, and supplements only multi-interval changes strictly above the existing 1 microamp threshold. Both existing local-continuation checks apply. Nearby original candidate groups are left unchanged. Combined groups retain the 64-group cap and the original width, corner association, boundary, separation, estimation, unresolved-excursion and residual checks. No condition-specific coordinates, threshold relaxation or numerical-setting search appear in the implementation.

The exact new profile selects the same detector for independent signatures and pair comparison. Existing raw-first and mixed-comparison policies remain in force. Full signatures still undergo independent reconstruction and adaptive resampling; pair-comparison representations cannot replace the stored signatures. Unmatched raw features remain subject to the existing complete smooth-current check, with the revision-6 distinction between performed and unperformed jump checks retained.

For revision 7, independently prescribed input corners constrain the time map regardless of current-jump classification. Corner lists must be finite, ordered, interior, equal in length, and within the existing 100 fs bound. Combined corner/jump/end-point landmarks must be strictly order preserving; inconsistent or crossed anchors fail. Mapping now inserts missing current knots at map breakpoints, which is required for exact composition of piecewise-linear curves. Existing duplicate-time jump sides remain intact under the stable time ordering. Older profiles supply only landmarks already present as jump/end-point knots, so their mapping policy and serialization remain unchanged.

The new optional corner-pair diagnostics accurately expose the additional constraints. All current, residual-charge, raw charge/energy, voltage, endpoint, timing, control, resampling, model-size and resource limits remain fixed. Model format 2 and bilinear prediction are unchanged; held-out/Task 10 remains guarded. The amendment is consistent with the existing scoped discontinuity-development authorization and continued calibration-fix authority. It does not include R3, Docker, provisioning, final-4, filtered current or a changed physical stimulus.

## Verification examined

The reviewer inspected the existing logs instead of repeating the passing full suite:

- `full-xset5ncc`: summed Rust results show 974 passed, zero failed and four ignored; Python reports 18 passed. Formatting and whitespace logs are empty in the completed wrapper run. An independent affected-diff whitespace check also passed.
- `focused-dmk2gejg`: six passed, including native inventory/profile checks and the relevant detector/mapping cases. Tests exercise both transition directions, 2/3/100/10,000 subdivisions, unchanged existing candidates, smooth data, exact threshold, reversals, excessive gaps, width/boundary/count/current failures, signature size limits, unsampled mapping breakpoints, retained jump sides, invalid corner counts/timing, crossed anchors and old serialization.
- `focused-ummjqdz_`: 145 offline replay tests passed. The reviewer also read all 145 saved condition reports: all report successful per-level controls and refinement, covering 1,305 trace checks and 435 independent event signatures, with no reported error.
- Previously passing condition 136 now retains its raw coarse/middle pass and passes the anchored middle/finest one-sided comparison at 0.344483 microamps. The former stopping condition 144 passes with smooth maxima 0.134936 and 0.186855 microamps. Its original raw maxima, 1.741863 and 3.006480 microamps, remain reported as exceeding the original bound. These are development replays, not new native measurements or retrospective upgrades of attempt 21.
- Native inventory tests compare all 6,804 rendered calculations and emitted-input proofs with revision 6. Exact new calibration admission is accepted; readiness use, an old review, an unknown marker and altered bytes are refused. Recorded release smoke checks refuse incomplete commands with exit 2 before any native child.

The prescribed-corner correction addresses the discovered prototype regression through the independently defined source waveform, rather than selecting an alignment that minimizes measured current error. Passing every saved condition provides concrete regression evidence for the available corpus, not a guarantee that all unrun conditions will converge. The earlier failed prototype remains distinct evidence.

## Build and preservation assessment

The task-owned `prepare-build.py` creates a fresh isolated worktree from the checked clean parent, copies tracked files with APFS `clonefile` into independent file identities, overlays named task paths, and builds the release executable offline. It uses no hard links to mutable parent source/evidence. The reviewer checked the parent remains clean and its runner retains SHA-256 `00a912a6fa04ec5922f613e21d00693d63a01317a10d9be22cc6503473fbee49`; a sampled copied source file has a distinct inode. The stored preparation record reports 71,132 cloned files and explicitly preserves ordinary resource admission.

The debug cleanup record describes only rebuildable `target/debug/deps/*.rcgu.o` objects, with logs, native builds, source, test records and raw evidence excluded. No implementation change broadens the existing native cleanup or Docker ownership rules. Historical archive/staging preservation remains covered by the separate operator audit; this review does not claim to have repeated that full historical audit.

## Remaining boundary

Freeze this exact reviewed build/profile in a fresh version-2 record, then satisfy the unchanged readiness, input/tool identity and resource prerequisites before using a new, unconsumed calibration attempt label. No scientific limit or approval check may be bypassed. Only a completed native calibration can establish the result for its full frozen calibration inventory; held-out acceptance remains separate and guarded.
