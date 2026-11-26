# Uneven-grid held-out result (October 29, 2026)

Status: automatic result and offline diagnosis, pending independent evidence
review. Nothing was promoted. Design: [uneven-grid-held-out-design.md](uneven-grid-held-out-design.md).

## Run

`acceptance-20261028-r2-uneven-1`, contract `98614d64`, build at
`40f149067`, ran 02:14-08:20 UTC October 29 (about 6 h 6 min). All 3,024
simulations returned; none failed, timed out or retried. Every call
recorded the reviewed commit before and after. The longest call took 38 s
(limit 600 s). The raw outputs use 44.2 GiB.

Automatic outcome: **INVALID** (runner exit 2).

- 295 of the 335 main conditions were graded, and all passed. No condition
  failed the model comparison. The closest came to 84% of an allowance
  (averaged current, MUX2 event 28); the median closest share was 22%.
- The fill-adjacent condition (case 92, MUX2 event 23) passed. It is
  reported separately.
- 40 main conditions had no valid reference: all four points of flip-flop
  events 37, 41, 45, 49, 57, 65, 73, 75, 81 and 83. A retry was allowed for
  at most 16 conditions, so no retry ran, and any main condition without a
  valid reference makes the result INVALID.

The label and this held-out set are consumed.

## Why 40 references failed

The summary keeps only `reference_or_metric_invalid`. An offline replay of
the saved outputs (ignored test `replay_uneven_acceptance_conditions`, commit
`1ba4b5916`; no simulator) reproduces all 336 outcomes. It names the error:
a static control is "not strictly below the charge-floor quiescence
threshold". This is a reference check that runs before any model
comparison.

- The held-out policy's charge floor is 2e-17 C. It was copied from the 7 x 7
  held-out policies, and every static control must have activity charge
  strictly below it. The calibration profile's floor is 1e-12 C.
- Two held flip-flop states exceed it at every slew, load and level:
  - clock high, enable low, output high with data low: 1.083-1.092 x the floor;
  - the same with data high: 1.008-1.015 x the floor.

  Every other flip-flop state is at most 0.877 x the floor, and every other
  cell at most 0.457 x. The 40 conditions are exactly those whose initial or
  final control holds one of these two states: 16 fail only the initial
  control, 16 only the final, and 8 (events 57 and 65) both. The replay
  stops at the first, so it reports 24 initial and 16 final failures.
- This is the first stopping cause, and it is enough to make the run
  INVALID. Reference checking returns at this prerequisite, so the later
  representation, adjacent-level, raw timing and precision checks never ran
  on these 40 references. Changing only this prerequisite would not by
  itself show that they are valid.
- The same two states show the same values (1.092 and 1.015 x) in the
  calibration-node pre-check `uneven-precision-check-20261028-r2-1`. So the
  failure was visible in calibration data before any held-out reference.
  The pre-check graded the precision rule only, not this quiescence check,
  as its note says. No review flagged the gap.
- Earlier held-out runs never reached flip-flop references. The October 20
  and 21 runs stopped within the first 47 conditions (events 0-11), and the
  outer-twelfths recovery completed events 0-8 only.

The model's errors at the 40 invalid conditions were not computed, so any
rule decision stays blind to them.

## What this supports

The model passed every graded held-out condition at 295 of 335 main
points, plus the separate fill-adjacent point, under the fixed inputs,
process, voltage and temperature. That is not an acceptance: the run is
INVALID, and the 40 conditions above have no validated held-out reference
(their raw outputs exist). It supports no general accuracy, silicon
stimulus, speed, scale or signoff claim. No numerical limit was changed.

Independent evidence review (GPT-6.1-Sol; `independent-evidence-review-r1.md`
and `-r2.md` in the preparation records): round 1 confirmed the INVALID
outcome, the 295 passes, case 92 and this diagnosis, and asked for the
qualifications above and below and an exact-call replay; round 2 passed.

## Follow-up (October 30)

The user chose the fresh set, option 2 below:
[uneven-grid-lower-cells-design.md](uneven-grid-lower-cells-design.md). This
run's raw outputs were then removed by user decision, with
`raw-removal-manifest.json` in its native prefix, so option 1 would now need
about 6 hours of re-simulation first. The INVALID result and consumed markers
stand.

## Next (user decision)

This contract's INVALID result and its consumed markers stand. Nothing can
turn this run into a pass. A further run or regrade needs a new explicit
decision. Options:

1. Retrospective diagnostic: amend the static-control quiescence rule, then
   regrade this run's saved references once under the amended rule, without
   new simulations. The references were generated and observed before the
   rule was set, so this cannot be a held-out acceptance. It shows what the
   amended rule gives on these outputs, including whether the 40 references
   pass the later checks. Treating it as more than a diagnostic would need a
   separate user decision about the measurement boundary.
2. Fresh held-out set: amend the rule and run new coordinates. Before any
   reference, freeze the rule, model, inputs, coordinates, predictions,
   limits and protocol, then get the independent contract check and the
   exact-run approval. Planning estimate: about 6 hours of simulation plus
   preparation. This is the route to a held-out claim.

In both cases, justify the rule from calibration evidence and an error-budget
reason, not a cutoff chosen to admit these 40 references. Keep any control
threshold separate from the event activity floor unless its other effects are
intended. The pre-check for any future held-out set should run the full
reference prerequisites on calibration nodes, not only the precision rule.
