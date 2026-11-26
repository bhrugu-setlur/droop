# Refined model held-out result (November 10, 2026)

Status: PASS, confirmed by independent evidence review (Opus 5.5: r1 changes required, wording
only; r2 accepted). Model `34d48aab` promoted to the project's accepted model (user decision,
November 10). Portable evidence:
[2026-11-10-cell-current-refined-held-out-acceptance](../benchmarks/results/2026-11-10-cell-current-refined-held-out-acceptance/result.md).
Design: [uneven-grid-refined-held-out-design.md](uneven-grid-refined-held-out-design.md).

## Run

- Label `acceptance-20261109-r2-refined-drawn-1`, contract
  `cc5d6dea0c830b1886bbbfc4d1a425fd685213e6e2b3fc77abfdfbf275b900b1`.
- Model `34d48aab` (refined grid, format 7), 336 drawn points, predictions index `1c9de33e`
  saved before any switching reference at these points, reference policy `69f8d166`.
- Executable `fbce6bf1`, built clean from `8b669f4d4`. Code/security review `f26a1454` and
  contract review `425debd5` (Opus 5.5): pass.
- User approval "yes" at app position 10663 (23:15 UTC November 9), grant `81786bb3`.
- Launched 23:16:06 UTC November 9; the runner and supervisor exited 0 at 05:26:20 UTC
  November 10 (6 h 10 min). Records: `target/uneven-refined-acceptance-preparation-20261109-r1`
  (terminal observation `terminal-observation.json`) and analysis
  `target/uneven-refined-result-analysis-20261110` (`margins.py`, `margins.json`).

## Automatic outcome

- `acceptance PASS`: 336 of 336 conditions pass, 0 fail, 0 invalid. No retry was needed.
- 3,024 of 3,024 requests returned, no request failures, no terminal failure. Runner and
  supervisor stderr are empty. The run itself did not update the accepted library or promote
  anything; promotion was a later user decision (see Next).
- Summary `caed7a75`. All 9,774 summary-bound files match their hashes. All 3,024 per-call code
  records name `8b669f4d4`, clean before and after. 44.2 GiB of raws kept; 87.0 GiB free after.

## Margins

Each figure is error divided by its allowance (1.0 is the limit).

- Model comparison: the largest is 0.78, NAND2 event 7 at its slow slew and light load
  (integrated shape; t90 0.63 and t50 0.52 at the same point). Next are flip-flop event 73 at
  its fast slew (0.65 at both loads, averaged current) and NAND2 event 3 (0.61). The other 332
  are below 0.45; the median point's largest is 0.09.
- The two former misses: events 40 and 58 reach at most 0.16. Inverter event 0 reaches 0.06.
  (The draw placed all three away from their earlier problem regions; see the design note.)
- Reference checks: every gated check passed at all 336 points. The largest gated precision
  share is 1.07% (averaged current, event 28); the largest adjacent timing difference is 0.08%
  of 2 ps. 54 static-control activity checks exceed their ceilings (at most 1.87 times, event
  57); the policy reports them and does not gate them.

## What this supports

Model `34d48aab` matched fresh ngspice switching references within the frozen allowances at
these 336 points, under policy `69f8d166`, with the pinned inputs, ngspice and this build. It
is the first independent test of the format 7 fix.

No switching reference existed at these points before the predictions were saved; the nearest
earlier same-event switching deck at a held-out load is 18.2% away in slew. Static controls had
mostly been run before: 1,992 of the 2,016 static-control calls repeat, byte for byte, decks run
by the closer-load pilot and the refined probe (122 event-and-load pairs through the same event,
44 more through another event with the same held inputs and load). Static controls check
reference validity and are not compared with predictions. Neither run is a model source, but
both guided the format 7 fix.

It does not show general accuracy across the grid or for other models, silicon behaviour,
signoff readiness, speed or scale. The pinned Liberty data's licence is still an open upstream
question.

## Next

- Evidence review r1 (`target/uneven-refined-result-analysis-20261110/independent-evidence-review-r1.md`,
  `60dca5e6`): PASS supported; P2 asked for the static-control wording above. Review r2
  (`0e51375f`): accepted.
- Review r1 P3 (evidence only in git-ignored folders) is closed: the portable copy above holds
  12,821 files (181 MB) with `sha256.json` and `not-copied.json`. Every one of the 9,774
  summary-bound files is in it or listed there with a matching hash; all 3,024 decks match.
  Records with local paths or app thread IDs, the 2.5 GB model library and the raws stay local.
- User decision November 10 ("proceed with both"): the copy above and promotion of model
  `34d48aab` (2,518 chunks, re-hashed in place at sealing). The library stays at
  `target/uneven-refined-acceptance-preparation-20261109-r1/candidate/library/`.
- The launch job has exited (code 0) and was booted out.
