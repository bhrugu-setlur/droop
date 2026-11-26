# Correction to the attempt-25 narrative

The sealed attempt-25 `result.md` incorrectly says that the failed call produced
no raw trace. Its own immutable raw inventory and archived file establish that
call 0434 produced a **partial, unvalidated** raw trace: 5,179,102 bytes,
39,031 samples, ending at native time 9.37083333333333535e-09 seconds. Its SHA-256 is
`b30c38db1670f8340b1ace628ab2dcf66b3f574693bb998b036887ce64eb4b3f`.

The archive contains 435 raw files: 434 returned invocation proofs and this one
partial file. The archive procedure correctly preserved the partial bytes and
marked `validated_proof: false`; no data was lost. The narrative error came from
mistaking a search listing that excluded ignored raw files for proof of absence.

The native convergence failure, 48 validated conditions, one invalid condition,
707 not run and BLOCKED outcome are unchanged. The partial file is not a valid
reference, does not cover the full required interval and does not establish a
fix for attempt 24. The original archive and its SHA index remain untouched.
This correction supersedes only those two raw-file statements in its narrative.
Summary SHA-256 remains
`4d022ad0f91ff099bcb17f85ec7a6d2f313c98e57c3196fa0a2bb6a57afb3ff1`.
