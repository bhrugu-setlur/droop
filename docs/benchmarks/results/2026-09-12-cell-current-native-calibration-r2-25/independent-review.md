# Independent final review: finest-level charge experiment

Date: September 12, 2026.
Reviewer: independent Codex reviewer, separate from the implementing agent.
Decision: **APPROVED for the exact provisional numerical experiment and identified implementation/helpers. No blocking findings.**

This actual final affected contract/code review follows the recorded passing software checks. It approves a controlled numerical hypothesis, not a demonstrated convergence fix. A fresh version-2 binding and successful checked admission/preflight remain required before native execution. No native evidence at the new setting exists yet. The reviewer did not launch native tools, package approval records, edit source, or change measurement evidence.

## Exact identities

- Implementation commit: `4b0ed3eff143bf1aa287ca0ff88c96e5e48f082b`.
- Direct consumed parent: `18bbb7981d277fb513819f38620dc0e719d5304f`.
- Runner SHA-256: `c6c143adae7cc93f0e185cb8b670f6d1201a1b058c0bf7d091a52cf99b6f3837`; 2,666,016 bytes.
- Input manifest: `fixtures/cell-current/input-manifest-r2-calibration.json`; SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`; 62,607 bytes.
- Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-finest-charge-provisional.json`; SHA-256 `5212ab4387e328a36cc34bac172b65b5e9e8d10d2563c8ffe5db0b0fdeb0109b`; 4,151,305 bytes.

The reviewer independently checked clean HEAD/direct parent, runner/input/profile hashes, all 49 tracked source/test/Cargo files against the tested development tree, and all 13 operator-helper hashes. The completed operator verification reports all 15,084 selected identities matching; that record was inspected rather than repeating its full archive hashing. The parent remains clean and its runner retains SHA-256 `0621e755490c08c5e6867a107f311c6c6349e4b6c6c510722dc31bfda056acfa`.

## Contract and code findings

Reviewed the limited source/profile diff, `docs/development/calibration-finest-charge.md`, the readiness-review amendment, inventory/admission and observed-option tests, validation records, and adapted operator helpers.

Only the finest-level CHGTOL changes, uniformly for every event and control, from 2.5e-22 C to 1.25e-22 C. Both coarser values remain 5e-22 C. VNTOL, TRTOL, iteration settings, maximum timesteps, physical input waveforms and resource limits remain unchanged. The exact profile retains `discontinuous-v9`. Its only changed JSON field is `charge_tolerances_c`, and the byte comparison confirms the single intended decimal replacement. Parser expectations and the native tolerance selector use the same schedule.

The reviewer independently confirmed that `src/cell_current/discontinuity.rs` and `src/cell_current/metrics.rs` are byte-identical to the consumed parent. The new profile selects every existing revision-9 behavior: cluster-edge estimation, aggregate detection, raw-excursion timing, mixed comparison, raw-excursion retention, source-corner anchoring and raw-first comparison. No classifier, estimator, band, smooth-current or other pass threshold was altered to accept the failed wide cluster. The existing 1 fs cluster-width refusal and reconstructed band, 1 microamp current bounds, 100 fs timing bound, 1e-19 C residual-charge bound and all raw charge/energy/voltage/control/endpoint/activity/model gates remain intact. Old profiles retain their exact bytes and selectors.

The amendment accurately limits the scientific claim. The wider finest cluster does not establish its internal numerical cause, and a smaller charge tolerance does not guarantee a narrower cluster or successful convergence. Earlier tighter experiments failed elsewhere; this proposal changes only the finest level by a factor of two, with no condition override or internal search. Any native nonconvergence, earlier-condition regression or resource refusal remains failure. This bounded numerical experiment is within standing calibration-fix authority, with the current contract preserved.

Saved traces at the old charge tolerance cannot establish convergence at the new setting and must not be relabeled as new references. A fresh full native run must repeat all earlier conditions. The historical readiness result remains an admission prerequisite, not validation of this new numerical setting. Held-out acceptance retains its separate freeze and authorization. No held-out, Task 10, R3, Docker, provisioning or final-4 execution is included.

## Verification examined

The reviewer inspected retained logs instead of repeating the passing full suite:

- `focused-88lz7zto`: the inventory test passes across all 6,804 invocations. Exactly 2,268 finest decks change only the CHGTOL token; the other 4,536 decks and every emitted-input proof remain identical. The test also checks exact-profile admission and rejects stale review/readiness use, changed tolerances and altered bytes.
- `focused-bqj4gwr_`: observed-option verification passes for the supported profiles and rejects incorrect charge, voltage, truncation and iteration settings. At the new finest level, its doubled-charge negative case is exactly the previous 2.5e-22 C setting, so an old-setting trace is refused.
- `full-2bnwdj7g`: summed Rust results show 982 passed, zero failed and four ignored; Python reports 18 passed. Formatting and whitespace logs are empty in the completed wrapper run. An independent affected-diff whitespace check also passed. Existing compiler warnings remain.
- The unchanged-representation record is bound by SHA-256 `c6379308c6c25299659174117e8aa3209d25f23ee28ea7dcebcc226cedc011e7`; the reviewer independently confirmed both recorded mathematical files against the parent.
- Recorded release smoke checks identify the exact runner and refuse incomplete commands with exit 2 before native execution.

These checks establish the intended software behavior and preserve existing mathematical regression coverage. They do not establish new-setting native convergence or freedom from native regressions. Attempt 24 remains BLOCKED and its sealed evidence retains that meaning.

## Operator and storage assessment

The archive clone and completeness-validator primitives are byte-identical to the previously reviewed versions. The adapted helpers route the same checked process to the new build, profile, output paths and `calibration-20260912-r2-25` label. The archive includes both the existing cluster-estimation amendment and the new finest-charge amendment, together with the fresh archive-copy prerequisite record. Returned native file requirements, hash checks and independent validation before sealing remain intact.

The fresh archive-copy, source/tool/readiness, issue and storage preflight still precede native use. The native storage reservation plus 8 GiB archive metadata allowance remains unchanged; Git snapshot storage is separately checked. The recorded snapshot check actually ran before staging: 18,417,445,384 selected bytes, 45,424,825,360 required bytes and 220,313,493,504 free bytes. APFS copies preserve independent file identities and the consumed parent; no evidence deletion or cleanup expansion is included.

The completed operator preservation audit reports 117,874 historical archive identities, original files/staging and consumed builds preserved. This review inspected that result but did not repeat the full historical audit. Inherited archive regression records remain inherited evidence; a fresh copy-support check is required for the new attempt.

## Reviewed helper identities

All 13 entries in `helper-identities.json` were independently checked. Its SHA-256 is `42a64c644b85b4842be9ecfb9299ec47c3072bee589a617293d754656c754848`. Relevant individual identities are:

- `archive_clone.py`: `b556d94e37e2469102c06fb88f6072274033b7c9f27c4eba2feb773eb00a6b57`.
- `archive_check.py`: `3af0bf8aa01ec926178f5b5a6967fe21d5045c047576000a7ce411e7e6a548ae`.
- `archive-preflight.py`: `c3dd7349d4b4be6d863afdf43c49e9aa2c47e5fb38f1528a95e0c0b5ccdf860d`.
- `archive-attempt.py`: `413816557301c2edf5123fc474c37ba7ba6bbba0cf9078ead69af087ab4875d6`.
- `seal-archive.py`: `52024c1193e0ec71a922ad8f141d0689dc4f17229bbf9c912646260cad48e373`.
- `preflight.py`: `eea6bdd0ac9312a72a8db75d0641ea37d9955704cc6c40f257d70b6b8c9c298b`.
- `run-attempt.py`: `31324ad888cf028bb6264d35d3eed8600f2648c7aa07e3d6b492c74dabc17fe7`.
- `prepare-build.py`: `c0e36b15dc595bf979f88d38873b26756bb4754a903bacaca8c1eb325522cbb2`.
- `package-reviewed-build.py`: `f4184d4a6bc3360ead133751bc173a70c02cf567185dcb8b4f4658d6e345905d`.

## Remaining measurement boundary

Bind this actual review to the exact clean commit, runner and profile in a fresh version-2 record. Then satisfy all fresh preflight and checked-admission prerequisites before using the unconsumed attempt label. Preserve every native failure and require completeness validation before sealing its archive. Do not substitute old traces, relax a limit, or skip earlier conditions to obtain a pass. Any eventual full calibration pass supports only the provisional calibration inventory; no accuracy or held-out acceptance claim follows from this review.
