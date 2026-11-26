# R2 calibration run-input amendment

Status: **user-approved September 6, 2026; implemented for software verification**.
The approval covers software implementation and synthetic verification only.
It does not authorize calibration execution or reserve a run label.

## Why native integration needs an amendment

The approved [readiness run-input amendment](readiness-run-inputs.md) states:
“Calibration and acceptance budgets remain unchanged and their commands remain
unavailable.” Its corrected executable path and exact input-pair admission are
also readiness-only. The approved settling profile is separately identified as
a provisional readiness profile. Extending these contracts to calibration
requires an explicit amendment, even though the numerical settings stay fixed.

The original calibration manifest permits a 1 MiB raw file per child and 1 GiB of aggregate
retained output. In the retained [sixth READY attempt](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-6/result.md),
all 756 raw files exceed 1 MiB: the smallest is 1,933,419 bytes and the largest
is 11,389,371 bytes. Together they contain 4,860,519,659 uncompressed bytes.
These are saved readiness measurements, not new calibration results. Using
calibration's existing limits would reject even these already proven midpoint
conditions.

## Exact approved input changes

The separate calibration manifest derives from the approved readiness manifest;
the separate provisional profile derives from the approved settling profile.
Every earlier input, profile, approval and evidence file retains its bytes.

| Setting | Original calibration | Approved calibration |
| --- | ---: | ---: |
| Raw bytes per child | 1 MiB | 16 MiB |
| Aggregate retained bytes | 1 GiB | 144 GiB |

The profile changes only its manifest-hash binding. It retains the existing
16 MiB parser limit and all preparation windows, stimuli, timesteps, tolerances,
settling limits, numerical budgets, grids and provisional status. Readiness and
acceptance phase limits remain unchanged. Calibration keeps exactly 6,804
serial calls, 30 seconds per child and its existing 204,120-second wall ceiling.
Those ceilings are limits, not expected duration or an execution authorization.

The runtime admits these exact snapshots:

- [Manifest](../../fixtures/cell-current/input-manifest-r2-calibration.json),
  SHA-256 `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.
- [Profile](../../fixtures/cell-current/reference-profile-r2-calibration-provisional.json),
  SHA-256 `06b13e193081e57fd501461e46c8b334e49263c1f22770c04a822948cba991cd`.

## Storage accounting

Reserve the existing readiness allowance of 21 MiB before each child: 16 MiB
raw, two 1 MiB diagnostic streams, a 1 MiB deck, a 1 MiB invocation proof or
failure artifact, and 1 MiB private temporary output. Keep every retained byte
charged. Release only the 64 MiB serial staging allowance after proven owned
cleanup. Also reserve 756 MiB for bounded case reports, the existing 128 MiB
model ceiling, 8 MiB for the terminal summary and 256 bytes for the attempt
marker. Model chunks count toward the model allowance, not a second library.

The conservative upper bound is:

`6,804 × 21 MiB + 64 MiB + 756 MiB + 128 MiB + 8 MiB + 256 bytes`

This is **150,827,172,096 bytes (140.468751 GiB rounded upward)**, within a
144 GiB cap, leaving 3,791,650,560 bytes of headroom. These are logical retained
byte reservations; raw and private-output monitors retain their existing
polling limitations. This amendment neither allocates that storage nor raises a
numerical limit. A condition exceeding a cap must stop without retry.

## Native software contract

Admit only the exact calibration pair with a version-2 independent-review
record bound to the finalized implementation and executable. Extend the
existing corrected executable selection, native diagnostic/raw-header
interpretation and settling-profile behavior to this pair. Keep the native
tool and source identities fixed; do not introduce arbitrary paths or lookup.

Require the exact retained sixth READY summary (SHA-256
`7a038443d561a68479f896731ae20d51062fb2c867bfacb1ed9104239823e8de`).
Its immutable bytes bind the input/profile identities and all 756 completed
invocations and proofs; caller-authored READY verdicts are rejected. The only allowed
input differences for this transition are the two calibration storage fields
and the corresponding profile binding above. This does not authorize another
readiness run or reinterpret the old result as calibration accuracy.

Integrate one shared budget for serial child admission, native raw/stream
retention and terminal publication. Preserve clean reviewed-code checks around
each child, fresh issue-status admission, immutable proofs, safe cleanup,
consumed labels and stop-on-first-failure behavior. Keep experimental R3 G/H
guarded. Default tests exercise these behaviors with synthetic files, saved-trace replay
and fake processes. They never invoke the simulator.

Calibration execution still requires a concrete reviewed build, valid inputs
and provenance, an unused label, bounded storage and separate user authority.
Held-out references, Task 10, Docker and final-4 remain outside this amendment.

## Command contract

`cell_current calibrate` requires `--inputs`, `--profile`, `--input-root`,
`--attempt`, `--readiness-summary`, `--attempt-issue-status` and
`--implementation-review`. The first two must select the exact pair above;
readiness evidence must be the sixth attempt's original `summary.json`.
There are no resume, overwrite, subset or arbitrary executable flags.

A complete result prints `CANDIDATE <label>`; a retained scientific/process
refusal prints `BLOCKED <label>`. Both publish a terminal summary with
`accuracy_claim: not_evaluated`. Admission/publication failures exit 2 with a
controlled diagnostic. A publication failure retains earlier files and consumes
the label, but may leave no terminal summary. Native raw/deck files remain in
the owned native output prefix; their identities and retained diagnostic/proof
artifacts are bound by the terminal package. No failed attempt retries.

Before live use, finalize and independently review a clean calibration build,
package its version-2 record with explicit calibration `--input-manifest` and
`--profile` paths, and obtain separate authorization for one concrete run.
The earlier readiness build and review do not approve this new implementation.

The subsequent [time-alignment and grid amendment](calibration-time-grid.md)
adds an exact refined provisional profile for calibration while preserving all
numerical limits and the original input/profile bytes. Use that profile for the
next reviewed calibration build.

The [calibration precision amendment](calibration-precision.md) adds the next
exact provisional profile, tighter numerical settings and observed-option checks.
Its version-2 record must bind that profile and the newly reviewed build.

The [charge-tolerance refinement](calibration-charge-tolerance.md) selects the
next exact calibration profile after the precision attempt stopped. It retains
all pass limits and requires a newly bound version-2 record.

## Local terminal failure diagnostics — September 9, 2026

Attempt 10 exposed an observability gap: a checked process error stopped the
run after 85 conditions, but publication discarded its in-memory explanation.
The portable summary correctly retained only its closed `process`/`request`
classification. No exact OS, simulator or cleanup cause can be recovered from
that attempt, and the old result remains blocked.

A completed blocked calibration now returns its error detail to the local
operator through `CalibrationPublication::failure_detail()` and one JSON-quoted
stderr line. The detail is limited to 4,096 UTF-8 bytes (including a truncation
suffix); quoting escapes newlines and terminal controls. This is a private
operator diagnostic and may contain local paths or tool text. Keep its exact
capture locally. Inspect it before archival and exclude or redact sensitive
text and local absolute paths from portable reports, recording the original
capture hash and size if redaction is needed. Portable summaries and their
closed failure fields remain unchanged. Early admission/argument errors retain
the existing controlled messages, stdout still reports `BLOCKED <label>`, and a
successfully published blocked result still exits zero.

This software correction changes no simulator settings, source identities,
scientific bounds, process-group cleanup, limits, retries or admission. Use the
same exact preparation-window profile and a fresh reviewed clean build, rebuilt
runner, version-2 binding and unused label for the next calibration attempt.

The same final review found that candidate publication always advertised model
version 1 in its chunk encoding label. Publication now derives that label from
the already validated model's format version: version-1 bytes keep their
existing label and version-2 bytes receive `ordered_concatenation_of_model_v2_bytes`.
Chunk contents, ordering, sizes and hashes remain unchanged. This corrects
metadata for the existing model formats; it introduces no new format or model.

## Temporary-output polling correction — September 9, 2026

Attempt 11 retained `private temporary output metadata: No such file or directory
(os error 2)` after 76 validated conditions. The read-only monitor enumerated a
private output and then failed its metadata lookup. Temporary descendants may
legitimately disappear between those operations, or between directory metadata
and enumeration. Skip only `NotFound` for descendants of the private HOME/TMP
roots in those two lookups. Missing roots and every other filesystem error
remain terminal. Observed entries still count toward the entry/depth ceilings;
byte limits, symlink/hard-link/special-file checks and unknown-output rejection
remain unchanged. The monitor remains a polling bound, not a filesystem quota.
No process cleanup, retry, source, simulator, numerical or profile rule changes.
A new exact build/review binding and unused attempt label are still required.

The attempt-12 follow-up addresses the same deletion race at a regular file's
link-count observation. Synthetic path metadata inspection reproduced zero
links while a concurrent unlink completed. Zero denotes an unlinked file,
not an extra hard link. Continue charging its observed size, but reject only
link counts greater than one and include that count in the private failure
message. Real hard-link rejection, missing-root and other unsafe-file checks,
entry/depth/byte bounds, cleanup, profiles and scientific rules remain intact.
The failed attempt did not record its link count, so its exact count remains
unknown; the synthetic reproduction does not relabel its native result.
