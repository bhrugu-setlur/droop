# Clock-buffer truncation recipe for calibration

The user authorized continuing until full calibration starts. The fixed
[six-condition comparison](calibration-clock-truncation.md) completed all 54
fresh calls, and production replay validated all six conditions. Independent
scientific evidence review and sealing are required before its promotion is
admitted to a new native run. This result covers those six conditions only.

The exact [promoted profile](../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clock-truncation-provisional.json)
has SHA-256 `b6225d8598cb51b41c821797b2b4452b69f313ea1682ea4364e294056abe4644`.
It adds the explicit marker `calibration_truncation_recipe` with value
`clock-three-quarter-edf-half` to the existing calibration namespace. The
parser requires that marker only for this exact profile. No earlier profile
or approval changes meaning, and the ordinary 4 MiB profile bound remains.

Every calibration deck must match the six-condition recipe: RELTOL 7.5e-7,
clock-buffer TRTOL 0.75, EDF TRTOL 0.5, and TRTOL 1 for other cells. Physical
inputs, source points, preparation, maximum steps, all other numerical settings,
comparison rules and accuracy limits remain unchanged. The executable opens
the genuine six-pass terminal and its two original strict replay records
through retained directory descriptors and checks their exact hashes before
reserving a qualification or calibration label. Missing, changed or symlinked
records cannot be replaced with a supplied success flag.

First run the unchanged ordered [690-condition qualification](../../fixtures/cell-current/clock-truncation-qualification-conditions.json),
SHA-256 `ce147f68e1d7f085da2a29d0c3a2ef3f44238e48bf04fce0b4355473254ae972`.
Only its profile binding changes from the preceding inventory; its selection
and ancestry metadata describe the original coordinate selection. The new
six-pass recipe prerequisite is checked separately. Its 6,210 requests contain
2,592 distinct decks and 3,618 same-attempt aliases. The six-condition comparison
overlaps this unchanged inventory at 34/3/3: nine requests must match its decks,
and all are generated afresh in qualification. No cross-attempt reuse is allowed.

Keep four workers, 120-second children, six hours total, 256 GiB reservation,
32 MiB raw/one million samples, 1 MiB streams/cases, 8 MiB terminal and more than
121,332,826,112 free bytes, with AC power and an open lid. A complete passing
qualification, strict replay and independent evidence review are prerequisites
to full calibration. The full grid remains 4,116 conditions/37,044 requests,
13,020 distinct decks/24,024 same-attempt aliases, with its existing resource
limits and conservative storage margins. All 54 comparison decks and all 6,210
qualification decks must match the compiled full-grid export.

Each native stage requires an unused label, a clean identified build, pinned
inputs/tool, fresh provenance and host checks, a version-2 implementation review
record, frozen operator protocol and actual independent launch admission.
There is no retry, resume, runtime override, changed accuracy limit, held-out
reference generation or acceptance authorization. Keep original evidence and
the existing manifest-first raw-retention rules.

## Simple Explanation

Use the clock setting that passed all six problem cases, check it on the same
larger subset, then start full calibration after its storage and launch checks.
