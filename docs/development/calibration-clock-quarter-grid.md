# Complete clock-grid truncation diagnostic

The user authorized resolving calibration blockers and continuing until full
calibration starts. The clock-balance qualification stopped with 189 validated,
one numerical-invalid and 500 unavailable comparisons. Clock34/1/1 missed the
unchanged smooth-current budget; clock35/0/2 switching level2 timed out after
120.00182875 seconds. Strict replay preserves both failures. Its automatic
capture also failed on a missing test-log filename; the separate capture
recovery must preserve the original failure and partial files before archival.

The next fixed hypothesis tightens CLK TRTOL from0.625 to0.25. EDF keeps0.5,
other cells keep1 and RELTOL remains7.5e-7. Physical inputs, source points,
maximum steps, all other solver settings and every accuracy rule stay fixed.
Earlier behavior is nonmonotonic; a tighter setting is not assumed to pass.

The [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-quarter-grid.json),
[contract](../../fixtures/cell-current/full51-clock-quarter-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-quarter-grid-deck-matrix.json)
freeze all98 clock conditions (events34/35, all7x7 slew/load combinations),
plus13/0/1,47/6/4 and71/1/1:101 conditions,909 fresh calls,363 distinct decks.
Equal decks remain separate calls. No aliases, retry, resume, runtime override,
model, qualification or held-out route is admitted by this profile.

The fixed label is `full51-clock-quarter-grid-20261015-r2-1`, through
`diagnose-full51-precision`. Four conditions per batch bound source staging.
This larger diagnostic has its own909-call,64GiB,two-hour bounds; four workers,
120-second children,32MiB raw files, one million samples,1MiB streams/cases and
8MiB terminal stay fixed. Require AC power, an open lid and more than80GiB free
against a40GiB storage estimate. Other diagnostic scopes retain their limits.

Before reserving a label, the executable requires the original seven-pass
baseline records and five genuine stopped-qualification records: terminal,
complete numerical-invalid case, initiating process failure, strict replay
and verification. Retained no-follow directory handles reject missing or
symlinked records; exact hashes reject copied success flags or altered bytes.
Actual independent launch review must additionally bind the recovered, reviewed
and sealed blocked archive. Legacy approval bytes and archives remain unchanged.

Only a real101-condition pass, strict replay and independent evidence review
can justify a separate promotion of the exact recipe. A new unchanged690-case
qualification must then pass before separate storage and full-run admission.
The diagnostic establishes no qualification, general accuracy or unique cause.

## Simple Explanation

Test every clock setting with tighter simulator error control while preserving
the original pass rules. Keep both failures and the archive error visible.
