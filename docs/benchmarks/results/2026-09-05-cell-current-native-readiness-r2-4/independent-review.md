# Independent final software review

Reviewed implementation commit: `76a6557f52ee2d453aa848ba1779dd02392b4082`.
Reviewed parent: `c4b30491b3d784463b7c4a9593c7c33eb50d0333`.
Reviewer role: independent; review performed by the available final-review agent.
Verdict: **approved**. No blocking findings in the reviewed change.

The review inspected the complete commit delta, relevant current guidance, the version-2 readiness review contract, the unchanged strict raw parser, the checked invocation sequence, artifact reservation and terminal failure handling. The checkout was clean at the reviewed commit. This is the final software review of the raw-header correction and failure-record change, building on the prior review retained for the parent implementation.

The raw header correction requires both exact amended input-manifest and profile hashes. It accepts the pinned executable's exact `ngspice-47, Build ` header, including the trailing space. All other profiles retain their previous expectation. The change maps the raw writer's build-date field separately from the manifest's feature description; it does not weaken native executable identity checks, diagnostics, source binding, numerical checks or guarded experimental entry points.

The trace-failure record is written only after the existing strict parser rejects a retained, checked raw file. It includes the canonical invocation and exact input/profile/deck/raw identities. The reason comes from controlled parser descriptions and is capped at 4,096 bytes; rejected arbitrary header text is not copied into it. Serialization and writing remain bounded by the existing artifact allowance and exclusive no-follow evidence writer. A successful failure-record write returns the original parse error; reservation or write failure remains a terminal failure. Diagnostic failure, trace failure and successful proof paths cannot spend the same invocation artifact credit twice. No dispatch continuation or source cleanup is introduced after a parse failure.

The two new tests exercise exact-pair versus legacy/profile-byte-change selection, replay the complete saved waveform with its exact deck and diagnostic-bound context, and reject a foreign release, nonempty build date, feature text in the date field and missing trailing space. They also verify trace-failure identities, controlled reasons, retained bytes and single-use prepaid artifact storage. Tests use saved data and do not launch a native simulator.

The new archive preserves the third attempt as BLOCKED with one launched child and zero accepted invocation proofs. I independently checked all 19 file identities in its SHA-256 index. The narrow Git attributes preserve the raw and stdout bytes without newline conversion. The documentation and snapshot status distinguish successful offline replay from a new or retrospectively successful native run.

I read the supplied full-check logs: 905 Rust tests passed, four were ignored, and 17 Python tests passed; the format and whitespace check logs contain no failures. Tests were not rerun during this review. I independently measured the release runner: SHA-256 `85e145100204d4d3a1beb59564d848745645689e20d6e8d2b4cefc9bbbc325b6`, 2,118,512 bytes.

Limitations: this review covers software correctness and the preserved evidence interpretation. It does not demonstrate readiness across all 756 invocations, validate accuracy, authenticate the operator or maintainer, or authorize another native attempt. Raw-file read/identity failures before parser entry and process errors without a returned result remain outside the added trace-reason record, as documented. No simulator, admission, source provisioning, calibration, held-out reference, Docker, Task 10 or final-4 operation was performed by this reviewer. A later attempt still needs its own authorization, fresh issue observation, unused label and checked version-2 run identity.
