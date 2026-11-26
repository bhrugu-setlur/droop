# Native calibration attempt 12: BLOCKED

Attempt `calibration-20260909-r2-12` used independently reviewed clean build
`1b14199e5d1d41dda477c3c0ddd02447973813a9`, runner SHA-256
`7302e4ea4d2ac9721d56220b108c4168f31965312aa8e7654611a9a3c274dacd`,
and unchanged prepared profile SHA-256
`c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff`.
It completed at 2026-09-09 12:53:34 UTC with 357.72 seconds of recorded
monotonic elapsed time, 156 launched native children, 155 returned proofs,
and 17 validated conditions. Call 0155 (event 1, maximum slew/load, event
level 2) left no raw trace. No model or accuracy result exists.

The primary saved process error is `private temporary output contains a hard
link`. The current check rejects every link count other than one, including
zero. It did not record the observed count, so this attempt does not establish
whether the count was zero or greater than one. The inspected exact operator
capture is retained; it contains no sensitive text or local absolute path.
Its secondary reader-cleanup messages remain reported, without claiming they
prove a surviving process.

A separate synthetic create/unlink race on this machine reproduced a successful
path metadata lookup reporting zero links after a file disappeared: the short
audit observed seven absent lookups, 28 one-link lookups and one zero-link
lookup. It used only task-owned temporary files, which were removed after its
writer joined. This is software diagnostic evidence, not another native run or
a measurement of the failed file. Its original record is retained as
`synthetic-link-count-race.json`.

Next: treat a zero-link regular-file observation as an unlinked temporary file,
keep its observed bytes charged to the cap, continue rejecting counts greater
than one, and record the actual count when rejecting a hard link. Verify the
change with deterministic open/unlink metadata and existing guard tests, then
use a newly reviewed clean build and unused calibration label. Keep simulator,
profile, numerical, process ownership/cleanup and scientific boundaries unchanged.

The archive preserves all bound artifacts, 156 native decks, every available
raw trace as deterministic lossless gzip, actual review and operator records,
input/issue/readiness observations, applicable contracts and diagnostic records.
Summary SHA-256:
`4f54544ad6046fab82a80acfca27de035e72668c6a9b56e0c04b62012205c301`.
`raw-identities.json` binds raw/compressed identities; `sha256.json` seals all
archived files except itself. This label and measured build remain immutable.
No held-out reference, Task 10 acceptance, R3, Docker, source provisioning or
final-4 work was performed.
