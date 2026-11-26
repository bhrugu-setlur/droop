# Fast-slew interior probe: result (November 2, 2026)

Status: done. Calibration only. This changes no model, limit, profile or held-out
record, and these points are not held-out data. The plan and its rules are in
[uneven-grid-interior-probe.md](uneven-grid-interior-probe.md). Independent evidence
review (GPT-6.1-Sol) round 1 reproduced the decision and every count here without my
scripts. Its corrections are made here and were not re-reviewed.

## Outcome

Rule 3 applies: `r` is 3.54%, over the 0.2% line, and the failures are spread out by
the plan's test. The rule is settled: it stays rule 3 at both near-limit extremes
(3.43% and 3.71%). The plan says to stop here and take this to the user.

The model fails about 3.5% of the time at the centres of the fast-slew cells. A new
held-out set is not the fair next question.

## Run

`uneven-interior-probe-20261101-r2-1`, commit `450acdb8b`, executable `9da26ef7`,
contract `29704fd2`, approved by the user. Launched 00:34:40 UTC on November 2 and
finished about 08:55 UTC, 8 h 21 min against an estimate of 8.2 h. It ended
`UNEVEN_RERUN_FINISHED_WITH_FAILURES`, which is the expected outcome when any condition
is invalid.

- 18,630 requests, 7,308 distinct simulations, as planned.
- 2,058 conditions validated, 12 invalid.
- 6,174 switching raws removed after their rows were saved (2,058 x 3), manifest
  `38c2e96d`. Control raws and the invalid conditions' raws stay.
- Summary `1ca68002`. All 66,198 recorded artifact hashes match.
- The attempt retains 17 GiB, as estimated. The disk guard never acted. Free space fell
  about 10 GiB between 03:36 and 03:44 UTC, while retained evidence grew about 1 GiB in
  that half hour. The cause of the rest is not identified.

The approval record's `preflight_sha256` names the preflight script, where earlier runs
named its output, because the record was written first. The preflight passed all 20
checks before launch. `authorization-preflight-note.json` explains this, and the
approval record stays unchanged.

The 12 invalid conditions are the same two kinds the full calibration had: 6 solver
aborts (exit 1, one level, inverter and NAND2) and 6 refinement failures (smooth
current difference over budget: events 7, 32, 34 (three), 36). No retry ran.

Grading: ignored test `uneven_interior_probe_grade` at `6a3c7f91c`, which differs from
`450acdb8b` only in documents. `graded/interior-probe.jsonl` is `bbfde6b5`. Records are
in `target/uneven-interior-probe-analysis-20261102-r1` and
`target/uneven-interior-probe-preparation-20261101-r1`.

## Coverage

Every cell type is covered, so the rules apply. Four fill-adjacent points are left out.

| Cell type | Counted | Graded | Lowest slew or load cell |
| --- | --- | --- | --- |
| Inverter | 110 | 108 (98.2%) | 90.0% |
| NAND2 | 440 | 435 (98.9%) | 97.5% |
| MUX2 | 718 | 717 (99.9%) | 98.3% |
| Clock buffer | 138 | 135 (97.8%) | 90.0% |
| Flip-flop | 660 | 659 (99.8%) | 98.3% |

## Rate and rules

| Cell type | Failed | Share | Weight | Most in one slew or load cell |
| --- | --- | --- | --- | --- |
| Inverter | 7 of 108 | 6.48% | 2/84 | 42.9% |
| NAND2 | 5 of 435 | 1.15% | 8/84 | 80.0% |
| MUX2 | 30 of 717 | 4.18% | 24/84 | 63.3% |
| Clock buffer | 0 of 135 | 0% | 2/84 | none |
| Flip-flop | 24 of 659 | 3.64% | 48/84 | 62.5% |

The concentration test needs at least 60% in every cell type with a failure. The
inverter misses it, so the result is rule 3. That rests on one small cell type: without
the inverter the other three would pass the test, MUX2 and the flip-flop by little.
The rule stands as fixed. This note only records how close it was.

Five points are near the limit, where any one metric within its bound makes a point
near the limit: 2 failures and 3 passes, all but one on averaged current.

No blend or comparison error occurred, and every graded point had available timing.

## What failed

| Check | Failed points |
| --- | --- |
| Averaged current | 51 |
| t90 | 9 |
| t50 | 4 |
| Shape | 2 |
| t10 | 1 |

Weighted by event share, averaged-current failures are 2.89% and timing failures
0.63%. Timing alone is therefore also over the 0.2% line.

The sections below are description, chosen after seeing the numbers.

Most misses are small. The median worst check is 1.04x its allowance, 48 of 66 are
under 1.1x, and 2 are over 2x. Of the 51 averaged-current failures, 46 are under 1.1x
and 41 sit on the fixed 10 uA floor. This does not change any result, and no limit
should move because of it.

The failures are far fewer places than the count suggests. They sit in 28 of 420 event
and slew-cell pairs. In 9 pairs every sampled point failed, holding 33 of the 66
failures, and 14 pairs with at least half failing hold 48. Load barely matters in many
of these: event 30 in the 80-160 ps cell misses by 10.36 to 10.37 uA at all six sampled
loads, and event 80 by 10.10 to 10.11 uA at all three. Those points are close to
repeats of one measurement, not independent samples. So 3.54% is a description of the
sampled cells, and its failures cluster by event as the plan warned.

The 80-160 ps cell stands out for the two biggest cell types:

| Cell type | 10-20 | 20-40 | 40-80 | 80-160 | 160-320 |
| --- | --- | --- | --- | --- | --- |
| Inverter | 0/22 | 1/21 | 0/22 | 3/22 | 3/21 |
| NAND2 | 0/88 | 2/87 | 0/87 | 1/87 | 2/86 |
| MUX2 | 2/144 | 0/143 | 5/143 | 19/144 | 4/143 |
| Clock buffer | 0/27 | 0/28 | 0/28 | 0/28 | 0/24 |
| Flip-flop | 0/132 | 0/132 | 3/132 | 15/131 | 6/132 |

Timing has 14 failed marks, under the 20 the plan needs, so the timing study's rules
do not apply. As a pattern only: 3 are exposed, 2 are straddled with transport alone
missing (both inverter, 0 of 12 without it), and all 14 are straddled. In all 12
non-inverter marks the blend's own curve moved the mark further than transport did.

## Limits

- The reference is the saved row. Near-limit points bound the row-to-raw effect.
- Every point is a cell centre in a fast-slew cell, so this rate does not apply to
  random points or to slow slews. The centre may be the blend's worst place in a cell,
  but that is a hypothesis and is not measured. The fresh set failed 3 of 335 graded
  points.
- Slow-slew, light-load cells were not measured.
- MUX2 and flip-flop sampling takes every second and fourth event and load, so events
  with no failure here are not cleared at unsampled positions.
- The cause is not established. This note shows where failures sit, not why.

## Next step

This is the user's decision. A new held-out set is not fair yet. As an illustration,
if a new set shared the fresh set's rate of about 0.9% and points failed independently,
a clean set would have about a 5% chance. Failures cluster, so that is not a forecast.
No limit changes.

Options, with the recommendation first:

1. Use the 2,058 saved rows to find why the blend misses in those event and slew-cell
   pairs. No simulator, and these are calibration rows, so nothing held-out is spent.
   Any changed model still needs new coordinates, frozen predictions and approval.
2. Add all five new slews: about 5,190 conditions, about 23 h, then a fresh held-out
   set. Nothing yet shows that more nodes would clear these misses.
3. Stop here and record the model's limits.

The user chose option 1. See the [diagnosis](uneven-grid-interior-diagnosis.md).
