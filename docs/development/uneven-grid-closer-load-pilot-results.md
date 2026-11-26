# Closer-load pilot: result (November 3, 2026)

Status: done. Calibration only. This changes no model, limit, profile or held-out record,
and these points are not held-out data. The plan and its rules are in
[uneven-grid-closer-load-pilot.md](uneven-grid-closer-load-pilot.md).
Independent evidence review (Claude Opus 5.5, the user's choice while the usual reviewer
was out of usage) round 1 accepted it: it reproduced the decision with its own script and
the grading byte for byte. Its minor notes are applied here and were not re-reviewed.

## Outcome

Rule 1 applies: `r''` is 0.102%, under the 0.2% line. 3 of the 66 failed points still
fail, and no near or other point fails. The rule is settled: it stays rule 1 when
near-limit failures pass (0.102%), when near-limit passes fail (0.142%) and when the two
stricter-recipe targets keep their production result (0.124%). All ten node checks
reproduce their calibration rows exactly.

At these points, closer nodes in both directions look enough. The plan's recommendation
is now to size a model with the closer slews and loads. Nothing is adopted, and a new
held-out set stays unfair until a rebuilt model has been checked.

The [remaining-failures note](uneven-grid-closer-slew-remaining-failures.md) predicted
that event 27's three misses would pass with closer loads. They do: (27,0,5), (27,0,7)
and (27,3,2) went from 1.24, 1.36 and 1.45 times their allowance to 0.50, 0.54 and 0.47.

## Run

`uneven-closer-load-pilot-20261103-r2-1`, commit `ba440a4d6`, executable `10a52ae5`,
contract `92fd21f7`, approved by the user ("Yes to both (Recommended)", which also
approved the raw retirement below). Launched 14:35:51 UTC on November 3 and finished
17:54:52 UTC, 3 h 19 min against an estimate of 3.35 h. It ended
`UNEVEN_RERUN_FINISHED_WITH_FAILURES`, the expected outcome when any condition is invalid.

- 5,346 requests and 2,958 distinct simulations (1,782 switching, 1,176 control), as
  planned. Two simulator calls ended in solver aborts, the kind the probe had six of,
  and were recorded and not retried.
- 591 conditions validated, 3 invalid.
- 1,773 switching raws removed after their rows were saved (591 x 3), manifest
  `50c5158e`. The 1,176 control raws and the invalid conditions' 9 raws stay.
- Summary `d6603d05`. All 18,998 recorded artifact hashes match.
- The attempt keeps 16.37 GiB (16.25 GiB in its native-run folder), against about 16 GiB
  expected. The disk guard never acted; free space was 43.4 GiB at launch and 26.2 GiB
  at its lowest, near the end.

To make room, the interior probe's and the closer-slew pilot's kept raws (2,004 traces,
27.9 GiB) were retired first, with the user's approval as an exception: both runs are
cited baselines here, but this pilot reads only their saved rows and grades. Manifests
`104e6146` and `a0adc12c`, record `target/project-space-cleanup-20261103-pilot-raws`.
The six failed calls' partial raws, all decks and all rows stay.

The 3 invalid conditions are all clock buffer: one refinement failure (smooth current
difference over budget) and the two solver aborts. They leave three clock-buffer other
targets ungraded: (34,0,9), which was also ungraded in the closer-slew pilot, (34,3,12)
and (34,4,10).

Grading: ignored test `uneven_closer_load_grade` at `eedcaa08c`, whose non-test code
equals `ba440a4d6`. `closer-load.jsonl` is `1758ef03`, `node-checks.jsonl` `f9ae144d`,
the same bytes as the closer-slew pilot's. `analyze.py` (`4f5d9732`, pinned by the
contract) gives `analysis.json` `ed0a92a6`. Records are in
`target/uneven-closer-load-pilot-analysis-20261103-r1` and
`target/uneven-closer-load-pilot-preparation-20261103-r1`.

## Coverage

Coverage passes, so the rules apply: all 66 failed points and 77 of 80 near and other
points (96.2%) are graded. The clock buffer has 7 of its 10 other points, above the
minimum of 5; every other cell type has all 10. The NAND2 points ungraded in the
closer-slew pilot, failed (3,3,1) and near (3,3,2), are graded now and pass.

## Rate and rules

| Cell type | Failed still failing | Near now failing | Other now failing | Share of `r''` |
| --- | --- | --- | --- | --- |
| Inverter | 1 of 7 | 0 of 0 | 0 of 10 | 0.022% |
| NAND2 | 0 of 5 | 0 of 5 | 0 of 10 | 0% |
| MUX2 | 2 of 30 | 0 of 13 | 0 of 10 | 0.080% |
| Clock buffer | 0 of 0 | 0 of 0 | 0 of 7 (3 ungraded) | 0% |
| Flip-flop | 0 of 24 | 0 of 12 | 0 of 10 | 0% |

No graded other point failed, so the sample term `m U / R` is zero. With about 10 other
points per cell type standing for about 1,900 untested passing points, that cannot rule
out new failures among them. One failing other point would have added 0.22% (inverter),
0.93% (NAND2), 2.69% (MUX2), 0.34% (clock buffer, with 7 graded) or 5.40% (flip-flop),
and any of these would have taken `r''` over 0.2%. The rule rests on that sample too.

One point is near the limit: MUX2 (29,4,3) passes at 0.999 times its allowance on t50.
Counted as failing, it gives the 0.142% reading.

## Where the rest sit

Against the closer-slew pilot's 11 still failing, 8 now pass. No point newly fails: none
that passed, or was ungraded, in the closer-slew pilot fails now.

| Point | Cell | Check | Production | Closer slews | Closer loads |
| --- | --- | --- | --- | --- | --- |
| (0,3,3) | Inverter | t90 | 1.34 | 1.42 | 0.70 |
| (0,4,4) | Inverter | t90 | 2.54 | 2.16 | 1.03 |
| (1,4,3) | Inverter | averaged current | 1.69 | 1.24 | 0.54 |
| (3,3,1) | NAND2 | t90 | 1.02 | ungraded | 0.66 |
| (3,4,3) | NAND2 | t90 | 1.42 | 1.01 | 0.69 |
| (24,3,5) | MUX2 | t90 | 2.15 | 1.16 | 1.68 |
| (27,0,5) | MUX2 | averaged current | 1.21 | 1.24 | 0.50 |
| (27,0,7) | MUX2 | averaged current | 1.34 | 1.36 | 0.54 |
| (27,3,2) | MUX2 | t10 | 1.42 | 1.45 | 0.47 |
| (29,4,3) | MUX2 | t50 | 1.37 | 1.002 | 0.999 |
| (29,4,5) | MUX2 | t50 | 1.37 | 1.02 | 1.02 |

Values are the worst check as a multiple of its allowance. The three left:

- Inverter (0,4,4), t90 at 1.03. Closer loads halved it. The remaining-failures note
  traced it to the inverter's lumpy last 10% to 20% of activity; that was not re-checked
  with these anchors.
- MUX2 (24,3,5), t90 at 1.68: a mark on a very flat stretch, where 1% of the activity
  takes 79 ps. It got worse with closer loads, from 1.16.
- MUX2 (29,4,5), t50 at 1.02, within 0.1% of its closer-slew result. Event 29's output
  does not change, so load should barely matter here; that is an inference, not checked.

The paired ratio of each target's worst check, closer slews over closer loads, shows
where load spacing matters. By group its median is 1.00 for failed, near and other
points. By cell type it is 1.74 for the inverter (2.09 for its failed points), 1.28 for
NAND2 (1.49), and 1.00 for MUX2, the clock buffer and the flip-flop. For MUX2 and the
flip-flop the worst check mostly does not change (within 1% at 44 of 53 and 44 of 46
targets); the clock buffer's seven ratios run from 0.99 to 1.19.

Against production the median ratio is 2.37 for failed points, 1.93 for near points and
2.00 for other points, and by cell type 2.46 (inverter), 1.93 (NAND2), 2.04 (MUX2), 1.89
(clock buffer) and 2.26 (flip-flop). Only one target did not improve on production,
clock-buffer other point (34,2,12), at 0.111 both ways.

## Limits

- This measures the fast-slew cells only, at the middle of each cell. Slow-slew,
  light-load cells stay unmeasured.
- The targets were chosen because the probe found them, so this is a selected, clustered
  sample. `r''` is an estimate from about 10 other points per cell type, and one failing
  other point would move it by 0.2 to 5.4 points, as above.
- A model with closer slews and loads would hold far more rows than this pilot, so this
  does not predict that model's rate anywhere else, and it does not size it.
- The anchors are new simulations in both directions, so against the closer-slew pilot
  the change is load spacing measured through different anchor rows.
- Comparisons are with saved rows, as in the probe and the closer-slew pilot.
- The code review, the run checkpoint and evidence review round 1 (accepted) were done
  by Claude Opus 5.5, the user's choice while the usual reviewer was out of usage.
