# Independent final review: supplemental raw timing calibration experiment

Verdict: **approved** for the scoped provisional revision-10 amendment and the exact implementation identified below, subject to a fresh version-2 binding and successful existing native admission. No actionable blocking finding was identified. This is the actual independent affected contract/code review; it is not a calibration result or authorization for held-out acceptance.

## Exact reviewed identities

- Clean build: `.worktrees/native-calibration-supplemental-timing-build`.
- Implementation commit: `e006e7419bd8f72fb4b09f944775abb55443ed82`.
- Direct consumed parent: `d0bb822bc2bb0d9607d504ae0611643ee2f0cf6e`.
- Release `target/release/cell_current`: SHA-256 `1c8829b280f6b1125dd527956de0eefa6b773c097747f7da9c1eb52c3061a817`, 2,687,872 bytes.
- Exact profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-supplemental-timing-provisional.json`, SHA-256 `1d3c4a6b37931ac16ba7f3702793fb4c6610494fa6864a468b0c0dc65baa0895`, 4,151,353 bytes.
- Input manifest: SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.
- Intended fresh label: `calibration-20260913-r2-27`.

I independently checked the actual clean HEAD and direct parent, hashed the release runner and profile, and compared all 49 tracked source/test/Cargo files with the tested development tree. The selected verification additionally records 11,938 matching selected identities; the concise snapshot STATUS exception is documented. No measurement was running in this new build during review.

## Contract and code assessment

The reviewed diff covers `discontinuity.rs`, `metrics.rs`, exact selectors in `types.rs`, `inputs.rs` and `process.rs`, admission/inventory tests, the new profile, `docs/development/calibration-supplemental-timing.md`, and the readiness-review appendix. I reviewed the affected production paths and regression assertions against the consumed parent. Native deck generation and the binary decoder have no diff against that parent.

The amendment is a defensible general calibration correction within the retained standing fix authority. The detection floor is a fixed half of the existing pair current budget, applied independently to every trace. It is not selected from a condition identifier, comparison error, or shift search. This deliberately expands the set of raw timing landmarks, so it changes which curves can pass the bounded time-mapped comparison. The explicit new profile and appendix correctly acknowledge that change instead of retroactively changing the meaning of old results.

Revision-9 reconstruction executes first and propagates its original errors. The supplemental scan cannot excuse an original wide cluster, corner, reconstruction residual, or other reconstruction failure. It uses monotone shortest suffixes and fixed continuation probes, excludes existing features and their timing neighborhoods, and retains the count bound. Both outer continuation discrepancies must exceed 0.5 microamps. Optional additional groups must fit the 1 fs width, interior stencil and prescribed-corner support; otherwise they remain raw and unanchored. Finite nonzero estimated net amplitudes at most 1 microamp are metadata only. The existing reconstructed curve, resolved jumps and residual accounting are returned unchanged.

The existing unique, ordered, same-direction timing pairing, competing-jump refusal, 100 fs bound, source-corner priority and overlapping-interval anchor rule remain in force. Every retained raw sample still participates in the full 1 microamp shape gate after the fixed mapping. Raw integrated current/energy remain evaluated in physical time. A timing match does not independently establish a resolved-jump amplitude/one-sided limit for these raw features. The half-budget floor is a candidate rule, not proof of general waveform accuracy or completeness of detection.

Pair comparison and independent model signatures select the same new construction only for the exact revision-10 profile. Earlier exact profiles retain their prior behavior. Profile mutation and old-review reuse are rejected, and this calibration profile remains refused by the held-out route. Model format, prediction, physical inputs, all 6,804 native calculations, binary deserialization bounds, and scientific/resource limits remain unchanged.

## Verification assessed

I inspected the retained test logs, replay test sources and assertions, validation metadata, and independently verified hashes for all 247 attempt-26 replay records and all 317 attempt-24 regression records against their verification manifests.

- `target/check-logs/focused-_gqrldtu`: five focused checks pass, including all 6,804 identical decks/input proofs, exact-profile admission/refusals, raw value preservation, small single/split features, unsupported optional eligibility and negative shape/timing/count/original-width cases.
- `target/check-logs/full-u_mjtxza`: 991 Rust tests pass, four are ignored; 18 Python tests, format and whitespace checks pass. The full suite used two Rust test threads; existing warnings remain. This does not establish unrestricted-concurrency timing behavior.
- `target/calibration-supplemental-timing-development/attempt26-replay-verification.json`, SHA-256 `9d4790507969c247ffa64ddf1a82ef93de26e23b8a2501baf51d35bed61b1b7a`: all 247 returned conditions pass the new-profile counterfactual replay, including 2,223 reference/measurement checks, 741 controls/signatures and 494 refinement pairs.
- `target/calibration-supplemental-timing-development/prior24-replay-verification.json`, SHA-256 `b9e13b1da4c1354686a3406029ebc4aff3e6d66f72214c0db0a09dd2a9345f40`: all 316 prior successes remain valid under the separate representation regression; the original condition-316 wide-cluster rejection remains. This uses original settings/profile and is not new-profile native evidence.

The initial fixture error and partial prototype corner-eligibility failure are disclosed and retained. The final complete asserted replays supersede those development checks without changing their evidence. I did not rerun a duplicate full suite or launch any native executable.

## Operator and evidence assessment

I reviewed all 13 helper adaptations against the preceding operators and verified their actual hashes against `target/calibration-supplemental-timing-build-handoff/helper-identities.json`, SHA-256 `32d58e1d4cbf9c073c08ce2eace59566ac02d40e7257fdcbe035b65075f4e006`. This manifest binds the exact reviewed helpers. Principal identities are:

- `archive-attempt.py`: `9fdb812381016ad86662ab35150266ee5e061b8c6afe136362d5a30bfa083ae1`.
- `archive_check.py`: `3af0bf8aa01ec926178f5b5a6967fe21d5045c047576000a7ce411e7e6a548ae`.
- `archive_clone.py`: `b556d94e37e2469102c06fb88f6072274033b7c9f27c4eba2feb773eb00a6b57`.
- `preflight.py`: `154ec295803b5a055da0787b1e01cde536555ad608702088a1d97f9b1286d425`.
- `run-attempt.py`: `4d21531129fc1c9461c00f74aae00fcc61f039d699be963f043165c14e00c62b`.

Changes route to the new build/profile/label and retain the new amendment alongside the attempt-25 narrative correction. The format-agnostic no-follow APFS clone and archive-completeness primitives are byte-identical to their previously reviewed versions. Returned raw/deck proofs and summary artifacts must be present and hash-correct before sealing; partial outputs retain unvalidated status. No full-copy fallback or evidence deletion is introduced.

The Git storage record reports the check actually ran before staging: 8,487,035,468 selected bytes, 25,564,005,528 required, and 183,807,823,872 free. This is separate from the unchanged native reservation plus 8 GiB archive metadata headroom. The preservation record reports 132,774 historical identities and original files/staging/prior builds preserved; I assessed that record without duplicating the whole historical audit.

Before native use, the operator must bind this actual review to the exact clean commit/runner/input/profile, retain the standing authorization, refresh issue status, and pass fresh source/tool/readiness, unused-label, archive-clone and storage checks. The native checked admission remains authoritative. Any changed implementation or relevant helper bytes require affected reassessment.

## Supported claim boundaries

Approval permits the proposed fresh calibration experiment after those prerequisites. It does not establish that all 756 conditions converge or that an unseen condition cannot regress. Attempt 26 and every earlier failed attempt remain BLOCKED and immutable; saved-trace replays are software development evidence only. A completely fresh native run must satisfy the full calibration inventory and every existing gate. Held-out acceptance still requires separately frozen inputs/model/protocol and explicit authorization. No held-out, Task 10, R3, Docker, provisioning or final-4 execution is covered.

## Simple Explanation

The change recognizes smaller abrupt features so the existing timing check can compare them consistently. It preserves the current samples and error limits. The reviewed software and saved-data checks support trying the next calibration run; they do not substitute for that run.
