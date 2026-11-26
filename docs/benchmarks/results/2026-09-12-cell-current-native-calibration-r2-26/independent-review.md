# Independent final review: binary-output timestep experiment

Date: September 12, 2026.
Reviewer: independent Codex reviewer, separate from the implementing agent.
Decision: **APPROVED for the exact provisional experiment, implementation and identified operator helpers. No blocking findings.**

This is the actual final affected contract/code review, including focused review of the new binary deserialization boundary. It follows the recorded software checks. Approval supports a fresh version-2 binding and the existing checked native calibration route after its prerequisites. It does not establish native binary acquisition, convergence at the new timesteps, calibration completion or accuracy. The reviewer did not launch native tools, edit source/evidence, or package approval records.

## Exact identities

- Implementation commit: `d0bb822bc2bb0d9607d504ae0611643ee2f0cf6e`.
- Direct consumed parent: `4b0ed3eff143bf1aa287ca0ff88c96e5e48f082b`.
- Runner SHA-256: `114d49d233ca10eb2abe953198f08144e8f24b298e95d888dd207e53938559d7`; 2,665,712 bytes.
- Input manifest: `fixtures/cell-current/input-manifest-r2-calibration.json`; SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.
- Profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-binary-step-provisional.json`; SHA-256 `52461f46ed9b3d63422d7bab74ea7849218b9b0dec47a205bafea03f5e55e79e`; 4,151,352 bytes.

The reviewer independently checked clean HEAD/direct parent, runner/profile hashes, all 49 tracked source/test/Cargo files against the tested development tree, and all 13 helper hashes. The inspected operator verification reports all 2,994 selected identities matching; its full historical/archive hashing was not repeated. The parent remains clean and its runner retains SHA-256 `c6c143adae7cc93f0e185cb8b670f6d1201a1b058c0bf7d091a52cf99b6f3837`.

## Scientific contract and format amendment

Reviewed the affected source/profile diff, `docs/development/calibration-binary-step.md`, the readiness-review appendix, retained native-writer/ABI evidence, verification and adapted operators.

The profile restores attempt-24 CHGTOL [5e-22, 5e-22, 2.5e-22] C and uniformly halves maximum timesteps to [0.5, 0.25, 0.125] ps. Relative to attempt 24, only the level timestep fields and explicit raw-encoding declaration change. The existing `.tran` output-step rule follows the same refinement. There is no cell/condition override, adaptive search for a passing setting, new physical stimulus or relaxed acceptance rule. Smaller maximum steps remain an unproven numerical hypothesis for a feature whose adaptive intervals are already much smaller; unchanged numerical/resource failures remain failures.

The new exact profile explicitly amends the original recipe's ASCII output requirement. Earlier profiles, recipe bytes and approvals retain their original encoding semantics. Standing calibration-fix authority covers this scoped, lossless output-format and numerical experiment; the new profile/build and actual review must be separately bound rather than interpreting an older approval differently.

The reviewer inspected the retained ngspice-47 writer source, whose member SHA-256 matches `fa5d8625a5b4168d4f928af455f685a9a7edb0ef7999af2f18853e8bf5216840`. It emits the same ordered text header and, for real data, iterates samples then vectors while writing native doubles. The source record binds release archive SHA-256 `894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`; the inspected ABI record identifies the pinned executable as little-endian ARM64. These source/ABI records support the proposed layout. They are not a substitute for acquisition and validation of actual native output.

`discontinuity.rs` and `metrics.rs` were independently confirmed byte-identical to the consumed parent. Every revision-9 selector remains active for the new exact profile. No sample filtering, waveform smoothing, current-classification change, wider reconstruction band, model-format change or modified pass threshold is included. The 1 fs width/band refusal, 1 microamp current limits, 100 fs timing and 1e-19 C reconstruction-charge bound, raw/control/energy/voltage/model checks and existing resource caps remain fixed. Maximum-gap checking uses the newly selected, smaller maximum timestep as intended. Held-out/Task 10 remains guarded; R3, Docker, provisioning and final-4 are excluded.

## Binary deserialization review

No blocking security or correctness finding was identified at the new decoding boundary:

- Encoding is selected by the exact reviewed profile, with no auto-detection or ASCII/binary fallback. Unknown/altered encoding/profile combinations are refused. The deck writer and reader use the same selector.
- The decoder checks the complete raw-byte cap before processing and searches at most 16 KiB for the exact binary header terminator. Marker-derived slices remain within the located input. Header text is restricted to the original native ASCII character set.
- The shared header parser retains ordered fields, exact generator identity, real transient flags, expected vector names/types/indices/count, and the configured sample bound. Canonical event vectors are nonempty and fixed by the validated case, so malformed counts cannot create an empty column set or arbitrarily large vector dimension.
- Overflow-checked point/vector/eight-byte multiplication and exact payload-length equality precede column allocation. The payload cap therefore bounds accepted decoded sample storage. Truncation, trailing bytes, extra plots/header content and unsupported complex/unpadded flags are refused.
- Values are decoded with explicit `f64::from_le_bytes`, with no unsafe cast, alignment assumption or host-endian inference. Eight-byte chunk sizes are guaranteed by the earlier length checks. Nonfinite values fail; finite bit patterns, including signed zero and subnormals, are retained.
- The shared finalization rejects repeated/backward time, and the unchanged public trace route retains context, coverage, input alignment/breakpoints, current-sign conversion and observed maximum-gap checks. The shared-header extraction preserves the prior ASCII grammar and its separate newline/content checks.

The boundary review covered source logic and the supplied malformed-input tests; it is not a claim of exhaustive fuzzing or native-writer integration testing.

## Verification and limits

The reviewer inspected existing logs and records rather than duplicating the full suite or corpus conversion:

- `focused-6pqkgni1` and `focused-a1jj3773`: four tests pass across inventory, binary parsing and the public native trace route. They cover exact-profile admission/refusal, restoration of charge settings, all 6,804 deck differences, identical emitted inputs, finite bit patterns, encoding separation, malformed headers/counts, truncation/trailing/oversized data, nonfinite values, repeated/backward time, input alignment/current sign and tighter native maximum-gap enforcement.
- The inventory checks show that only both `.tran` step tokens and filetype differ from attempt 24; all other deck lines and every emitted input proof remain identical.
- `focused-6q475ep0`: the developer-only conversion/decoder test passes all 2,853 returned attempt-24 traces. The reviewer inspected its source and record, verified record SHA-256 `21ff94e4cdbe875b03c6bc5b059509d06214d4e44ab42861571bd60b37984f4c`, and confirmed that all records mark identical decoded bits, totaling 696,141,662 values. Original raw hashes were verified by that test. The largest converted trace is 3,714,072 bytes. These conversions test decoding only and are not new-setting references or evidence of actual native binary output.
- The initial default-concurrency full run failed the existing 500 ms escaped-writer reader-stop/join timing assertion. The affected cleanup code and limit are unchanged. Its standalone test passed in approximately 30 ms; the subsequent complete `RUST_TEST_THREADS=2 python3 tools/check full` passed in `full-snvcknvu`, with 986 Rust tests passed, four ignored and 18 Python tests passed. This is a passing full suite under two-thread scheduling, not a claim that the initial default run passed or that its scheduling explanation was independently proven.
- Formatting/whitespace checks passed, as did an independent affected-diff whitespace check. Existing compiler warnings remain. Recorded release smoke checks bind the exact runner and refuse incomplete commands before native execution.

No native run at the new timesteps/encoding has occurred. The 16 MiB raw, one-million-sample, 30-second native-child and existing attempt/resource limits may still reject finer calculations. Decoder correctness and smaller serialized traces do not establish convergence or guarantee that the full inventory fits those limits.

## Evidence and operator assessment

The attempt-25 narrative correction is separate tracked evidence. It identifies the already archived 5,179,102-byte partial raw file as unvalidated and leaves the original BLOCKED result and sealed archive unchanged. The adapted next-attempt archive includes this correction, the new amendment and the previous amendments. No partial trace is promoted to a returned reference.

The archive clone and completeness-validator primitives are byte-identical to the previously reviewed versions and operate on bytes without assuming ASCII. Exact hashes/lengths preserve binary files unchanged. Returned raw/deck requirements, archive-local byte-preserving Git attributes, validation after copying and independent completeness validation before sealing remain intact. Fresh clone support, source/tool/readiness, issue, storage and review-binding prerequisites still apply to `calibration-20260912-r2-26`.

The adapted helpers differ in intended build/profile/attempt routing and the explicitly reviewed amendment/correction inclusion. Snapshot preparation recorded its separate Git-space check before staging: 2,294,450,309 selected bytes, 13,178,835,210 required bytes and 208,220,356,608 free bytes. Native reservation plus 8 GiB archive metadata allowance remains unchanged. APFS copies preserve independent files and the consumed parent. No cleanup authority or ownership rule was broadened, and no evidence deletion is included. The inspected preservation record reports 120,852 historical identities preserved; the reviewer did not repeat that entire historical audit.

## Reviewed helper identities

All 13 entries in `helper-identities.json` were independently hashed and matched. Its SHA-256 is `b994a258582217ae5221f0f264a10ef8022498a7db837c48212ad2baac4d4d95`. Relevant individual identities follow:

- `archive_clone.py`: `b556d94e37e2469102c06fb88f6072274033b7c9f27c4eba2feb773eb00a6b57`.
- `archive_check.py`: `3af0bf8aa01ec926178f5b5a6967fe21d5045c047576000a7ce411e7e6a548ae`.
- `archive-preflight.py`: `217badc29b321e21ba0f6d52c3d54148c493e6a04b5227ad1591a100896d3460`.
- `archive-attempt.py`: `ce8f3c0ea6be16c9bf065378719100845b29a76d8ebac83b34e1957e6ad995d5`.
- `seal-archive.py`: `115a88327870f7ef3b9728eca0eb3280a3498174cab20ff9aaf9a8a875048046`.
- `preflight.py`: `16f98bfd66febeaf4da9e4db531f2b2df85c26e2a6fceea3427e640608ff176a`.
- `run-attempt.py`: `3d54f6ce32b995f75e877fa3347aa10d3ab04b6cfc459a556678ce4b303f8b08`.
- `prepare-build.py`: `e24d6074744843d15cee4779452fdde3591f7db04e7c7db3bfb339523178043f`.
- `package-reviewed-build.py`: `3e27a98fbc8a7e59c67ae1d4bddd5d02b69bc04b40beb4c34c03093a80dadd5b`.

## Remaining measurement boundary

Bind this actual review, exact clean commit, runner and profile in a fresh version-2 record. Require successful fresh archive-copy/source/tool/readiness/issue/storage preflight and checked admission before using the unconsumed next label. Validate actual binary traces under the strict new grammar and all unchanged scientific gates, and recompute every earlier condition. Preserve all failures and require archive completeness before sealing. Any eventual full calibration pass supports only the provisional calibration inventory; held-out acceptance remains separate, frozen and explicitly authorized.
