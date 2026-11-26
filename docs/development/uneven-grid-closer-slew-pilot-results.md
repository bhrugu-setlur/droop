# Closer-slew pilot: result (November 3, 2026)

Status: done. Calibration only. This changes no model, limit,
profile or held-out record, and these points are not held-out data. The plan and its
rules are in [uneven-grid-closer-slew-pilot.md](uneven-grid-closer-slew-pilot.md).
Independent evidence review (Claude Opus 5.5, the user's choice while the usual reviewer
was out of usage) round 1 reproduced the decision with its own script and the grading
byte for byte. Its corrections are made here and were not re-reviewed.

## Outcome

Rule 2 applies: `r'` is 0.349%, over the 0.2% line. The failed group more than halved, to
11 of 66, counting one ungraded point as failed, and no other point fails. The rule is
settled: it stays rule 2 when near-limit failures pass (0.309%), when near-limit passes
fail (0.349%) and when the two stricter-recipe targets keep their production result
(0.371%). All ten node checks reproduce their calibration rows exactly.

Closer slew nodes help in the fast-slew cells but are not enough alone. The plan says to
take where the rest sit to the user. Nothing is adopted.

## Run

`uneven-closer-slew-pilot-20261102-r2-1`, commit `818ab896f`, executable `36b002d9`,
contract `e72d3999`, approved by the user in advance. Launched 04:20:29 UTC on November
3 and finished 07:17:50 UTC, 2 h 57 min against an estimate of 2.9 h. It ended
`UNEVEN_RERUN_FINISHED_WITH_FAILURES`, the expected outcome when any condition is
invalid.

- 5,238 requests, 2,613 distinct simulations, as planned.
- 579 conditions validated, 3 invalid.
- 1,737 switching raws removed after their rows were saved (579 x 3), manifest
  `04a54f4b`. Control raws and the invalid conditions' raws stay.
- Summary `2a48f41a`. All 18,612 recorded artifact hashes match.
- The attempt keeps 12.29 GiB (12.16 GiB of raws), against about 13 GiB expected. The disk guard never acted;
  free space was 31.3 GiB at launch and 19.0 GiB at the end.

The 3 invalid conditions are refinement failures (smooth current difference over
budget), one of the kinds the probe and the full calibration had: NAND2 (3,12,2) and
clock buffer (34,5,9) and (34,5,10). No retry ran. They leave three targets ungraded:
failed (3,3,1), near (3,3,2) and other (34,0,9).

Grading: ignored test `uneven_closer_slew_grade` at `5e1666431`, whose non-test code
equals `818ab896f`. `closer-slew.jsonl` is `c7bf8e83`, `node-checks.jsonl` `f9ae144d`.
`analyze.py` (`b2e89a6d`, pinned by the contract) read the probe's graded file
`bbfde6b5`. Records are in `target/uneven-closer-slew-pilot-analysis-20261103-r1` and
`target/uneven-closer-slew-pilot-preparation-20261102-r1`.

## Coverage

Coverage passes, so the rules apply: 65 of 66 failed points (98.5%) and 78 of 80 near and
other points (97.5%) are graded. Each cell type has at least 9 of its 10 other points.

## Rate and rules

| Cell type | Failed still failing | Near now failing | Other now failing | Share of `r'` |
| --- | --- | --- | --- | --- |
| Inverter | 3 of 7 | 0 of 0 | 0 of 10 | 0.066% |
| NAND2 | 2 of 5 (1 ungraded) | 0 of 4 (1 ungraded) | 0 of 10 | 0.044% |
| MUX2 | 6 of 30 | 0 of 13 | 0 of 10 | 0.239% |
| Clock buffer | 0 of 0 | 0 of 0 | 0 of 9 | 0% |
| Flip-flop | 0 of 24 | 0 of 12 | 0 of 10 | 0% |

MUX2 alone is over 0.2%; the other four give 0.110%. No graded other point failed, so
the sample term `m U / R` is zero. With about 10 other points per cell type standing for
about 1,900 untested passing points, that cannot rule out new failures among them. One
failing other point would have added 0.22% (inverter), 0.93% (NAND2), 2.69% (MUX2),
0.26% (clock buffer) or 5.40% (flip-flop). The rule itself does not depend on this.

One point is near the limit: MUX2 (29,4,3) fails at 1.002 times its allowance on t50.

## Where the rest sit

What cleared:

- All 24 flip-flop failures and 24 of 30 MUX2 failures pass.
- 48 of 51 averaged-current failures pass. The diagnosis traced most non-inverter ones
  (46) to steep edges a few ps off (median 2.2, at most 4.2 ps). This fits that
  explanation but does not prove it.
- Timing marks cleared less often: t90 4 of 9, t50 2 of 4, t10 0 of 1. The t90 count
  includes the ungraded point (3,3,1) as not cleared.
- By slew cell, every failure in the 20-80 ps cells cleared (11), 34 of 38 in 80-160 ps
  (counting the ungraded (3,3,1) as not cleared), and 10 of 15 in 160-320 ps. Neither
  failure in 10-20 ps cleared.

The 10 graded points still failing:

| Point | Cell | Check | Before | Now |
| --- | --- | --- | --- | --- |
| (0,3,3) | Inverter | t90 | 1.34 | 1.42 |
| (0,4,4) | Inverter | t90 | 2.54 | 2.16 |
| (1,4,3) | Inverter | averaged current | 1.69 | 1.24 |
| (3,4,3) | NAND2 | t90 | 1.42 | 1.01 |
| (24,3,5) | MUX2 | t90 | 2.15 | 1.16 |
| (27,0,5) | MUX2 | averaged current | 1.21 | 1.24 |
| (27,0,7) | MUX2 | averaged current | 1.34 | 1.36 |
| (27,3,2) | MUX2 | t10 | 1.42 | 1.45 |
| (29,4,3) | MUX2 | t50 | 1.37 | 1.002 |
| (29,4,5) | MUX2 | t50 | 1.37 | 1.02 |

Values are the worst check as a multiple of its allowance. They fall in two groups:

- Four got slightly worse, by 1.7% to 5.7%: inverter (0,3,3) and MUX2 event 27 at
  (27,0,5), (27,0,7) and (27,3,2). Closer slew nodes do not address these. Their cause is
  not established.
- Six improved but stay over: three only just (1.002 to 1.023), and inverter (0,4,4) is
  still 2.16 times its allowance on t90.

As description, the worst check typically halves: the median ratio of production error
to closer-anchor error is 2.06 for failed points, 1.92 for near points and 1.76 for other
points. 7 of 49 other points got worse but still pass. For failed points by cell type
the median is 1.48 for the inverter, 1.65 for NAND2, 1.99 for MUX2 and 2.38 for the
flip-flop, so the inverter improves least. By the check that failed before, it is 2.08
for averaged current, 1.37 for shape, 0.98 for t10, 1.37 for t50 and 1.76 for t90.

## Limits

- This measures the fast-slew cells only, at the middle of each cell, as the probe did.
  Slow-slew, light-load cells stay unmeasured.
- The targets were chosen because the probe found them, so this is a selected, clustered
  sample. It cannot show a rate at or below 0.2%.
- The rate is an estimate from a small sample. Failures cluster by event, and `U / R` is
  large, so one other point can move `r'` a long way.
- A model with new slews would hold rows the pilot does not, so this does not predict that
  model's rate anywhere else.
- Comparisons are with saved rows, as in the probe. A new held-out set stays unfair until
  a rebuilt model has been checked.
- The code review's round 3 and the run checkpoint were done by Claude Opus 5.5, the
  user's choice when the usual reviewer was out of usage.
