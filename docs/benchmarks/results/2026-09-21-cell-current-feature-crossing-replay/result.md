# Feature crossing timing — completed offline replay

September 21, 2026. This is development evidence from retained traces, not a new
native calibration run, held-out acceptance, or a model-accuracy result.

| Comparison | Validated | Invalid |
|---|---:|---:|
| Previous revision 12 | 747 | 9 |
| Half-amplitude prototype | 751 | 5 |
| Final revision-13 production profile | 751 | 5 |

All 747 previous passes remain valid. Recovered EDFXTP1 conditions are 65/0/1,
70/0/0, 78/0/0 and 82/0/2. The final production implementation matches the
prototype's complete condition states and failure reasons.

## Remaining five

| Condition (event/slew/load) | Remaining failure |
|---|---|
| 52/0/0 | 2.100 µA smooth difference immediately after a prescribed source corner |
| 55/0/2 | 1.255 µA one-sided jump difference; its previous smooth failure is fixed |
| 70/0/1 | 1.260 µA smooth difference |
| 70/0/2 | 1.222 µA smooth difference |
| 78/1/0 | 1.156 µA smooth difference |

The last three lack a sufficiently resolved pair of halfway crossings under the
new rule; existing timing and shape checks continue to reject them. Diagnostic
larger neighborhoods help some cases and hurt others, so they were not adopted.
The finest-level pre-jump estimate in 55/0/2 samples another nearby current
transition. Wider diagnostic probes agree much better across levels, but widening
the prescribed stencil has not been implemented or established as a sound fix.
The [earlier diagnosis](../2026-09-21-cell-current-nine-failure-diagnosis/result.md)
and [rule description](../../../development/feature-crossing-timing.md) explain
the distinction between timing alignment, source-corner response, and jump
estimation.

## Checks and limits

- All 756 conditions were replayed through the production parser, controls and
  refinement checks under profile
  `c9f0d2c88965dce0677b415677494c1dcce507ac021eddf7cba9a91ecbfd35e5`.
  Source identities stayed unchanged throughout the replay.
- A focused profile test verifies all 6,804 native decks remain byte-identical,
  numerical/resource limits are unchanged, and the old review cannot admit the
  new profile. All 35 discontinuity tests pass.
- `tools/check full` passes: 1,026 Rust tests, five intentionally ignored,
  21 Python tests, formatting and whitespace checks (`full-u7oh3n36`).
- The prototype also replayed all 76 known ringing failures from attempt 31:
  73 invalid, and the same three revision-12 exceptions remain valid. No new
  ringing case passes in this set. The final numerical helper matches the
  tested prototype after a metadata field rename; its original source is saved.
- The [independent review](independent-code-review.md) found no actionable or
  blocking issues. Its input/admission security check found no bypass. It is a
  working-tree software review, not a native execution approval record.
- No native simulator, Docker, held-out run, or calibration attempt was launched.
  Original evidence, profiles, approval bytes, and pre-existing edits were preserved.

`summary.json` records the counts, recovered and failed conditions, checks and
file hashes. `production-replay.jsonl` contains the complete production results;
`baseline-states.jsonl` contains the prior condition states. The remaining files
retain the ringing replay, tested numerical helper, source identities and the
separate jump-stencil diagnostic.

Calibration remains blocked by the five conditions above. The next action is
to resolve their feature-boundary, corner-response and jump-estimation problems
before preparing another full native attempt.

## Simple Explanation

Using a clearly identified halfway point fixes four timing mismatches without
loosening the limits or losing previous passes. Five failures still need a
different remedy; this change does not establish a complete calibration pass.
