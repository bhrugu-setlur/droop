# Approved full51 intermediate relative-precision diagnostic

The user approved the reviewed45-call intermediate-tolerance proposal with
“ok i approve”. This covers guarded implementation/checks/review, a new clean
identified build, actual independent launch admission, one-shot execution,
replay/capture, evidence review and sealed archival without routine start approval.
The historical proposal and all earlier approvals remain unchanged.

The [approved contract](../../fixtures/cell-current/full51-relative-three-quarter-approved-contract.json)
is SHA-256 `e62191f223cf63bf8e72db46fe963ca1d9ea43c47fbcf4cf2d02b71fa7683ab7`.
It binds proposal083ea705, proposal seal05f214ef and reviewb907b002.
The [profile](../../fixtures/cell-current/reference-profile-r2-full51-relative-three-quarter.json)
is51a712c0; [matrix](../../fixtures/cell-current/full51-relative-three-quarter-deck-matrix.json)
isf99c1e17. Only RELTOL changes from baseline1e-6 to7.5e-7. The proposal's exact
zero-padded exponent and matrix annotation are retained; execution uses this
fixed profile and no runtime override.

Use `diagnose-full51-precision` only with fixed unused label
`full51-relative-three-quarter-20261014-r2-1`. Coordinates13/0/1,34/1/3,
34/1/6,47/6/4,71/1/1 each require three roles and three levels:45 fresh distinct
calls. Preserve36+9 batching, no aliases/retry/resume/subset/runtime override.
Numerical failures continue within the fixed matrix; operational failure stops
and retains the actual closed partial outcome.

Comparison reads only the actual retained r2-2 baseline through the existing
no-follow anchor in sibling `native-full51-precision-replacement-build`.
Its terminale6b88216, replay1348aede, originalac35da95 approval andafa309b67
code identity remain required. Old baseline data never count as new invocations.
The stopped RELTOL-half attempt and all original raw/approval bytes stay intact.

The approved indented profile is exactly7,303,986 bytes, above the ordinary4MiB
profile reader bound. Preserve its51a712c0 hash: only that exact length/hash may
pass the library decoder beyond4MiB, and only the fixed full51 CLI route reads up
to this exact size. Unknown, changed or padded large profiles refuse before JSON
decoding; other CLI routes retain4MiB. No measurement resource cap changes.

Require exact source/tool/build/profile/matrix/review identities, unused prefixes,
AC/open lid, four workers,120-second children,1800-second arm,4GiB reservation,
32MiB raw/one-million samples,1MiB streams/case,8MiB terminal and more than40GiB
free (12GiB conservative total storage estimate). Every physical input, time step,
guard, absolute/charge tolerance, integration/iteration setting and accuracy rule
remains unchanged. Actual compiled45 canonical renders, original baseline check
and independent admission must pass before native launch. Default tests use fake
processes/synthetic data and launch no ngspice, Docker or acceptance run.

The earlier failure is localized to the0.89ns preparation ramp, before the19ns
target event; its unique internal cause remains unproven. Neither completion nor
accuracy improvement is promised. This test covers only the five fixed calibration
conditions. No new model/library, qualification, full-grid or held-out work is
authorized. Accepted calibration48, saved predictions and prior seals are retained.

## Simple Explanation

Try precision between the baseline that finished and the tighter setting that
stopped. Keep every pass limit and save the actual outcome, including failures.
