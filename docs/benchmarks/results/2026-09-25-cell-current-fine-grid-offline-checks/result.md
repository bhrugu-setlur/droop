# Fine-grid offline checks against attempt 37 (September 25, 2026 UTC)

Calibration-only software checks for the [fine-grid amendment](../../../development/fine-grid-calibration.md).
No simulator ran and no held-out reference exists. Inputs: the retained attempt-37 archive
(`calibration-20260924-r2-37`, library SHA-256 `7ef3b6a1…`).

## Saved-trace replay at the 756 shared coordinates

The attempt-37 event and control traces were replayed through the production deck,
trace, control and refinement checks using the fine-grid manifest (`f318ee26…`) and
profile (`9c029cf7…`). Fine indices 0, 3 and 6 map to attempt-37 indices 0, 1 and 2.

- Every saved deck rendered byte-identically under the fine pair.
- **756/756 validated**; each condition's event convergence record is bit-identical to
  attempt 37's case record ([replay-comparison.json](replay-comparison.json)).
- The 3,360 new coordinates have no saved traces and were reported as not run. Whether
  they converge and settle is established only by the official run.

The replay ran in two parts after an interruption (409, then the remaining 347
conditions); [replay-shared-conditions.jsonl](replay-shared-conditions.jsonl) merges them.

## Interpolation diagnostics on the 3 × 3 library

`outer_420` predicts the five in-between points of each event from its outer corners
(twice the old held-out span), graded by the limits approved in principle:

| Check | Pointwise | Quantile (production Rust) |
| --- | ---: | ---: |
| All checks | 73/420 | 114/420 |
| Energy / excess energy | 292/420 | 292/420 |
| Shape | 110/420 | 156/420 |
| Peak (10 ps average) | 78/420 | 179/420 |
| Timing (eligible) | 128/419 | 192/419 |
| Idle endpoints | 276/420 | 276/420 |

These equal the Python prototype's counts, including per cell. They describe the old
grid and span only; the 7 × 7 diagnostics (`closer_420`, `subgrid_2772`) need the new
calibration library. No acceptance result is implied.

Files: [summary](attempt37-outer420-summary.json), [per-check rows](attempt37-outer420-checks.jsonl),
[hashes](sha256.json).
