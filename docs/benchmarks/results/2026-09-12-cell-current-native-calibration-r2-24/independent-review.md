# Independent final contract and code review: calibration revision 9

Date: September 12, 2026.
Reviewer: independent Codex reviewer, separate from the implementing agent.
Decision: **APPROVED for the exact provisional revision-9 implementation and identified operator helpers. No blocking findings.**

This actual final affected contract/code review follows the recorded passing deterministic checks. It supports a fresh version-2 binding and the existing checked calibration route after the required admission and preflight. It is not calibration completion, an accuracy result, held-out acceptance, or a passing original-contract result. The reviewer did not launch a simulator, package approval records, edit source, or alter measurement evidence.

## Exact implementation identities

- Implementation commit: `18bbb7981d277fb513819f38620dc0e719d5304f`.
- Direct consumed parent: `fbf53f390d4b2e5690fbc03695c558ba35b3559d`.
- Runner SHA-256: `0621e755490c08c5e6867a107f311c6c6349e4b6c6c510722dc31bfda056acfa`; 2,649,456 bytes.
- Input manifest: `fixtures/cell-current/input-manifest-r2-calibration.json`; SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`; 62,607 bytes.
- Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-cluster-estimation-provisional.json`; SHA-256 `df0cde7e1f28dc14f465507581a0acb32288279df4c2f8371661bdc5d1347ebb`; 4,151,305 bytes.

The reviewer independently verified clean Git status, HEAD/direct parent, runner/input/profile hashes, all 14,722 selected build identities, and equality of all 49 tracked source/test/Cargo files with the tested development tree. Changed production, profile and development-document bytes match as well. Snapshot STATUS is intentionally a concise build checkpoint. The sole profile byte change from revision 8 is the `discontinuous-v9` marker. The parent remains clean and its runner retains SHA-256 `fd5ff07e7f7a54cbfb6c7dcfd01005c4474c08908389976c606f1a07df23e012`.

## Contract and implementation findings

Reviewed the affected source diff, `docs/development/calibration-cluster-estimation.md`, the readiness-review amendment, profile selectors/admission/refusal tests, recorded validation and adapted operator helpers. The sealed attempt-23 archive remains historical evidence of its BLOCKED result.

The implementation matches the stated estimator. For independently detected cluster edges a and b, it samples the left continuation at a minus 0.5/1 fs and the right continuation at b plus 0.5/1 fs, then extrapolates those slopes to the unchanged selected jump time. Detection, grouping and prescribed-corner association remain unchanged. The new boundary checks reject outer probes reaching the analysis-window boundary. The original cluster-width and corner-fit conditions bound the farthest probe to 1.5 fs from the selected jump time. Existing group separation keeps these stencils away from another accepted cluster.

The reconstructed interval remains exactly the selected time plus or minus 0.5 fs. The curve builder retains the raw values at both boundaries and all raw knots outside that interval. Probes farther outside the interval do not create a larger reconstruction exemption. Complete signed and absolute reconstruction residuals are still computed against the raw curve, with the fixed total absolute-charge bound. Nonfinite estimates and existing width, ambiguity, separation and feature-count failures remain failures.

The new estimator is selected only by the exact revision-9 profile and is used for both pair comparisons and every independently constructed signature. There is no comparison-error-dependent selection, condition-specific coordinate, estimator sweep or fallback after failure. The StepPolicy refactor routes old profiles through their previous estimator. A new estimated net amplitude can change whether a candidate is resolved or retained raw; the amendment explicitly states this and preserves the existing threshold and the corresponding raw/mixed/timing policies.

All smooth, one-sided, signed-amplitude and resampling current limits remain 1 microamp; the 100 fs timing and 1e-19 C reconstruction-charge bounds remain fixed. Raw charge/energy, voltage, endpoint, activity, control, model-size and resource gates are unchanged. The raw-first, mixed-comparison and raw-excursion timing policies remain in force. Model format 2 and prediction are unchanged, with exact profile binding identifying the estimator. The held-out/Task 10 guard remains intact. Standing scoped discontinuity-development and calibration-fix authority covers this explicit amendment; no held-out, R3, Docker, provisioning or final-4 execution is included.

## Verification examined

The reviewer examined the retained verification instead of repeating an already passing full suite:

- `focused-403_892m`: four tests passed. The changed tests cover both current directions, a recovery-sensitive outer estimate, fixed reconstruction boundaries/raw knots, exact residual accounting, linear continuation to a prescribed time, old-estimator preservation, window/width/ambiguity/count/current refusals, signature size limits, retained raw excursions and unmatched/changed-shape/timing failures.
- The native profile test compares all 6,804 rendered calculations, emitted-input proofs and solver tolerances against revision 8. It accepts the exact new calibration admission and rejects readiness use, an old review, an unknown marker and altered bytes.
- `full-5bp0qoxn`: summed Rust results show 981 passed, zero failed and four ignored; Python reports 18 passed. Formatting and whitespace logs are empty in the completed wrapper run. An independent affected-diff whitespace check also passed. Existing compiler warnings remain.
- `focused-9eeghr3n`: 309 final production replay tests passed. The reviewer independently hashed all 309 reports against `replay-verification.json` and checked their successful control/refinement outcomes. They cover 2,781 reference/measurement checks, 927 independent signatures and 618 adjacent pairs. The separate prototype replay remains development evidence and is not substituted for these final checks.
- Former stopping condition 308 passes its original raw coarse/middle criterion at 0.866464 microamps. Middle/finest passes the revised comparison with a smooth maximum of 0.868918 microamps and a maximum one-sided difference of 0.023546 microamps; its original raw maximum remains reported above the original limit. The corpus verification reports a largest smooth difference of 0.973018 microamps and largest absolute reconstruction residual of approximately 3.09415e-21 C.
- Recorded release smoke checks identify the exact runner and refuse incomplete commands with exit 2 before native execution.

The validation record binds the final replay-verification SHA-256 `ac31782eb0633eb9839e7a5c72bad11459d1ae36e864409204bd5c4256014dcb`. These calibration-only counterfactual replays provide regression evidence for the returned corpus. They do not upgrade attempt 23, prove that unrun conditions converge, establish measured-cell accuracy, or replace a new native run of the full inventory.

## Operator and storage assessment

The archive cloning and completeness-validator primitives are byte-identical to the versions reviewed for revision 8. Their retained regression records are inherited evidence, not claims of new executions. The new archive-preflight helper requires authorization, checks same-filesystem placement, exercises an exclusive independent copy and a private destination write, verifies that the source remains unchanged, and records the actual primitive/validator identities. That fresh prerequisite must pass before launch.

The adapted archive helper uses the fresh attempt/output paths, preserves returned raw and deck requirements, hashes the copies, retains verbatim raw-file identities and invokes the unchanged completeness validator. Sealing independently invokes that validator again before writing the completeness record and final SHA index. The cluster-estimation amendment and fresh clone-preflight record are included in the archive. Copying has no full-copy fallback and does not remove native evidence.

Preflight/run helpers preserve the existing native reservation plus 8 GiB archive metadata allowance, exact build/input/tool/readiness checks and unique attempt labels. The run still uses the checked native entry point and the actual final-review binding. Git snapshot storage is separate: the preparation helper recorded its check before staging, with 18,095,986,149 selected bytes, 44,781,906,890 required bytes and 241,379,102,720 free bytes. APFS snapshot copying preserves independent file identities and the consumed parent. No evidence deletion or cleanup broadening is included.

The relevant preservation, progress and issue-refresh helpers differ from the preceding versions only in task/attempt routing. The separate operator preservation audit reports 102,803 historical archive identities, original files/staging and prior builds preserved; this reviewer did not repeat that entire historical audit. No legacy approval record is overwritten or represented as a new independent review.

## Reviewed helper identities

All 13 entries in `helper-identities.json` were independently hashed and matched. That manifest has SHA-256 `11e77d3e5cda7d15ccb43ef488e8dc0c7281dc0fa48d593f8627503a5543d3f9`. Relevant individual SHA-256 identities follow:

- `archive_clone.py`: `b556d94e37e2469102c06fb88f6072274033b7c9f27c4eba2feb773eb00a6b57`.
- `archive_check.py`: `3af0bf8aa01ec926178f5b5a6967fe21d5045c047576000a7ce411e7e6a548ae`.
- `archive-preflight.py`: `5c11479a4a1a7a62dcf5968b2dd3d4c1b4e93e3adf084a880060a8cba70401f7`.
- `archive-attempt.py`: `9f0be7c959ef057f36c23ea3a62c0008ce5679c831c7c7b4ad2b4f6c1ce13b84`.
- `seal-archive.py`: `b1101a6a3502c11d1f8d3ed18252facae500d4b9ea7b073f667441a57aaa84c3`.
- `preflight.py`: `39ef83115b4199c5b6e2f85e286743891d141deb40a41523a464d0b1df8ab9a5`.
- `run-attempt.py`: `4e2b3e2073aaf214ec216cb8e468383e179baf8bd0b4386a1c9dae16985ed347`.
- `prepare-build.py`: `9ce807fc569105ab84c1d40328ffb822c19bf30707afb15cfa222d2fd2a61940`.
- `package-reviewed-build.py`: `b6d159ceda251a9e6d81e20f6b8cd55485e0ddda8760af6925741ce2ed12b39e`.

## Remaining measurement boundary

Package the actual review with the exact clean commit, runner and profile in a fresh version-2 record. Require the fresh archive-copy prerequisite, current source/tool/readiness and storage preflight, checked admission and the unconsumed `calibration-20260912-r2-24` label before native use. Require archive completeness before sealing and separate space checks before future Git snapshots. No numerical limit or approval gate may be bypassed. Any eventual full calibration pass supports only the provisional calibration inventory; held-out acceptance remains separate, frozen and explicitly authorized.
