# Fine-grid calibration: 1,000 transient iterations

The user approved applying this correction on September 26, 2026. It changes
only the transient iteration allowance in the existing 7×7 calibration profile
from 100 to 1,000 at all three levels. The new fixture is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-iterations-1000-provisional.json`,
SHA-256 `4cec578e790115fb1f4114b1a8843dd5ecf431285769927d5f79d210597e1f51`.
It retains the fine-grid manifest `f318ee26…`; no new grid or manifest is needed.

Uniform CHGTOL=5e-22 C, Gear integration, voltage/timestep levels, input waveforms,
loads, raw encoding, comparison rules and every numerical pass limit remain
unchanged. Keep two workers, the 120-second child timeout, all output/call limits
and the existing aggregate ceilings. This explicitly increases the solver's
iteration allowance; it does not introduce retries or per-condition settings.

## Evidence and remaining validation

Attempt 38 stopped at event 5 / slew 1 / load 3 / level 2 with `Timestep too small`
at the first falling-input corner. Its sibling at load 2 was cancelled. The
separately retained September 26 fine-grid failure diagnosis reproduced the
partial numerical array twice at ITL4=100 and once at 200. At 400, 1,000, 2,000
and 5,000, the event completed with identical full numerical arrays. 400 is the
smallest tested successful allowance, not a proven minimum. The larger value
1,000 provides margin without changing the observed successful output.

Three previously completed event decks retained exact numerical arrays at
1,000, and the cancelled neighbor completed with identical arrays at 100 and
1,000. These twelve diagnostic calls establish a candidate correction, not
complete-condition validation, full-grid convergence, or interpolation accuracy.
The original attempt remains BLOCKED and immutable. Its archive and the separate
diagnosis are retained in the original checkout's `docs/benchmarks/results/`.

The September 26 complete-condition validation subsequently passed 12/12
conditions (108/108 native calls) in 6.05 awake minutes. It covers seven NAND2
points around the failed 5/1/3, plus 35/5/6, 55/1/5, 81/4/1, 10/5/1 and 18/5/1.
Every event and both controls passed all three refinement levels through the
production validator with no overrides. All 45 numerical arrays shared with the
earlier pilot are byte-identical. This evidence is sealed in the original
checkout's `docs/benchmarks/results/2026-09-26-cell-current-fine-grid-iterations-1000-validation/`.

## Binding and measurement boundary

Only the new exact profile hash enables this combination of settings. Prior
profiles retain their original iteration limits and behavior. Every one of the
37,044 canonical decks must differ from attempt 38 only at `.option itl4=100`
versus `.option itl4=1000`. The runtime must observe the exact iteration setting;
missing or mismatched option diagnostics and an old review binding must fail.

Validate complete affected and nearby event/control/refinement conditions with
the new canonical profile before another full calibration. The official run
requires full software checks, a fresh clean build, one independent exact-build
review, a version-2 record, fresh provenance/storage/archive preflights, a new
unused label and separate user launch approval. Implementation approval does not
authorize the full run or held-out acceptance. The model and held-out coordinates
are unchanged; acceptance retains its frozen-contract approval boundary.

## Simple Explanation

Let the simulator make more attempts to solve each time point while keeping
the required accuracy unchanged. Check the complete affected conditions before
committing to another long calibration.
