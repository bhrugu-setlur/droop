# Longer-preparation EDF precision amendment

On October 8, 2026, the user explicitly selected “Approve and continue” for
the reviewed proposal: tighter EDF switching precision, a fixed one-case probe,
then a fresh 686-case qualification before starting the next full calibration.
All pass/fail limits remain fixed. This amendment applies only to the candidate
and sequence below; original profiles, approvals and failed evidence retain
their bytes and meaning. It supersedes the exact-profile and overlap requirements
of [the original protocol](long-preparation-calibration.md) only where stated.
It grants no held-out acceptance authority.

## Exact candidate

The [precision profile](../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-long-preparation-edf-precision-provisional.json)
has SHA-256 `6707dedbaf8b55040e3c7f6faa6db69358f0b651c17d83c6cb657c7f79a86ff3`.
Its bytes append only `edf_switching_charge_tolerance_c: 1e-20` to the original
profile `e075447374ab8d80910662e44aa2bd291b74f00ad98ee408506ec09e43fd2211`.
Runtime accepts this field only at that exact identity. EDF switching uses
CHGTOL 1e-20 instead of 2e-20; all EDF static controls keep 2e-20. All other
cells, solver settings, physical inputs, 19 ns origin, 10 ns preparation guard,
7 by 7 grid, numerical gates and full-run resource limits remain unchanged.
Missing or held-out invocation contexts cannot select these settings.

## Fixed probe and fresh qualification

The dedicated `cell_current probe-preparation-precision` route admits only this
profile and calibration case 47:0:3, all three roles at all three levels. Freeze
all nine exported requests and exact distinct-deck/reuse counts before native
execution. Four workers, 120 seconds per child, 1,800 seconds total, 32 MiB raw,
1,000,000 samples, 1 MiB per stream/case/terminal and 4 GiB attempt storage.
Free space must exceed nine times the raw cap plus 32 GiB. No subset, runtime
override, retry or model publication is accepted. A passing probe does not
qualify full calibration. Preserve every failed outcome.

Only a passing probe permits a fresh qualification. Reuse the original ordered
686 coordinates from inventory SHA-256
`32cc1aee39f67a79ab9b9cfeaca8f9bf2725fb9915aa9b87eac5eeb705f089e1` unchanged.
That retained inventory's embedded original-profile identity remains historical;
the new exported matrix and separately frozen qualification protocol must bind
the actual precision-profile hash and the exact coordinate-inventory hash
together. This explicitly amends the profile pairing only for this candidate.
Require all 6,174 requests, fresh same-attempt traces, no prior-attempt reuse,
the exported exact distinct-deck count and all 686 gates under strict saved-trace
replay. Resources remain four workers, 120 seconds per child, six hours total,
32 MiB raw, 1,000,000 samples, 1 MiB per stream/case, 8 MiB terminal and 256 GiB
attempt storage. Free space must exceed the exported distinct decks times
32 MiB plus 32 GiB. New labels and output prefixes must be unused.

All 24 overlaps must pass unchanged gates and retain identical physical inputs.
Verify exact expected deck differences: EDF switching CHGTOL only. All static
controls and all non-EDF overlap events retain byte-identical decks/settings and
exact numerical outcomes, comparing provenance separately. Only EDF switching
event comparisons change from exact numerical reproduction to the unchanged
production gates. Do not claim exact numerical identity across changed settings.

## Admission, preservation and full launch

Before each native phase, require a clean identified executable, retained
READY-6/source/tool identities, a fresh issue/authority check and the actual
independent code/measurement review with its version-2 record. Preserve legacy
approval bytes. Exporters never launch ngspice; default tests use synthetic
drivers. The one-case route cannot produce a qualification terminal or model.

The original failed qualification remains FAILED: 685 validated, one invalid,
no official terminal. The separate report-writer fix uses the already prepaid
8 MiB summary allowance without changing ordinary one-MiB artifacts or limits.

After the new qualification passes, retain strict replay, overlap comparisons,
exhaustive raw/proof/source closure and independent evidence review in a sealed
archive. Finalize storage using the actual new raw sizes; retain or increase
every prior factor and margin. Do not reduce the prior 284.766 GB planning
free-space requirement merely to make launch possible. Raw retirement requires
the existing exact path/length/hash manifest and ownership checks. Keep accepted
calibration 48, live baselines, week-one evidence and all non-raw evidence.

Only then freeze the full protocol and actual independent final admission,
recheck source/tool/issue/storage and start the next unused full calibration
label. The user's approval authorizes this conditional sequence, not forged
qualification or bypassed admission. The full run remains about 15–20 hours
after several hours of qualification. If the fixed probe or qualification fails,
preserve it and investigate rather than changing the gate or retrying that label.
