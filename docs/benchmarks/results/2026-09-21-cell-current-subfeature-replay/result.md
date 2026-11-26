# Revision 14 saved-trace replay

Three of the five remaining failures are fixed in the comparator. The complete
offline replay passes **754 of 756 conditions**, versus revision 13's 751, with
**no regressions**. Two failures remain unresolved. This is reference-consistency
evidence from retained traces, not a new native calibration or held-out accuracy
result.

## Change and recovered conditions

Separate significant, short current excursions receive their own turning-point
timestamps. Independently detected landmarks must meet the existing timing bound,
match unambiguously, and preserve prescribed source corners. See the
[rule and rejected alternatives](../../../development/subfeature-timing.md).
No numerical limit, reconstruction stencil, simulation setting or native deck
changed. All 6,804 generated decks are byte-identical to revision 13.

| Event / slew / load index | Result | Worst smooth difference across comparisons |
| --- | --- | --- |
| 70/0/1 | Recovered | 0.711 microamps |
| 70/0/2 | Recovered | 0.855 microamps |
| 78/1/0 | Recovered | 0.563 microamps |

The profile is
`fixtures/cell-current/reference-profile-r2-calibration-subfeature-provisional.json`,
SHA-256 `ef39acd198312c8154a50440ece8fe8e098580866b0c980cb3c251b2cd4c4abc`.
Its only JSON addition to revision 13 is
`raw_subfeature_timing: mutual_nearest_turning_points`. Existing profiles and
original evidence retain their behavior and bytes.

## Two unresolved failures

- **52/0/0:** event levels 1/2 differ by **2.099916 microamps** near a source corner,
  exceeding the unchanged 1 microamp smooth-current limit. More flexible timing
  landmarks did not establish a robust fix.
- **55/0/2:** event levels 1/2 fail the one-sided jump-current check; the prior
  diagnostic measured **1.255227 microamps**, above the unchanged 1 microamp limit.
  A test-only alternative that retained transition samples exposed a later smooth
  discrepancy of about **1.489 microamps**. That alternative was not implemented.

The retained experiments do not prove these discrepancies are impossible to fix
or establish a simulator defect. Further reference-generation or estimator
investigation is needed. Repeating unchanged native settings is not an established
remedy. A new native experiment still requires its exact clean-build review and
admission binding; this work creates no approval record and launches no simulator.

## Verification and evidence

- [Full 756-condition production replay](production-replay.jsonl), checked against
  the [revision 13 result](../2026-09-21-cell-current-feature-crossing-replay/result.md):
  754 validated, two invalid, three recovered, no regressions.
- [Ringing diagnostic](ringing-diagnostic-replay.jsonl): 73 of 76 remain rejected;
  the same exceptions, 15/0/2, 22/0/2 and 27/1/0, remain. The old profile validates
  archived decks while an explicit test-only override selects the new comparator.
  Every output row labels this override; it does not authorize native use.
- `tools/check full` passes: **1,034 Rust tests passed**, five ignored; **21 Python
  tests ran**, 18 passed and three skipped. Formatting and whitespace checks pass.
  Seven new helper tests cover bounded excursions, ambiguous or missing features,
  source corners, shape differences, jump checks and feature limits.
- [Independent software review](independent-code-review.md): no actionable or
  blocking findings. This is not a native-run approval.
- [Summary and artifact hashes](summary.json), [source identities](source-identities.json)
  and [selected diagnostic experiments](diagnostic-experiments.json) retain the
  results. Source identities were unchanged throughout the final replay.

## Simple Explanation

Three failures came from nearby dips sharing one timing marker. Giving clearly
identifiable short dips separate markers fixes those comparisons without loosening
the limits. Two traces still disagree too much, so calibration remains incomplete.
