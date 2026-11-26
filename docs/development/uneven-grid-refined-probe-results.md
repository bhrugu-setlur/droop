# Refined model probe: result (November 9, 2026)

Status: done. Calibration only. This changes no model, limit, profile or held-out record,
and these points are not held-out data. The plan and its rules are in
[uneven-grid-refined-probe.md](uneven-grid-refined-probe.md). Independent evidence review
(Claude Opus 5.5, the user's choice while the usual reviewer was out of usage) round 1
accepted it. It reproduced the decision with its own script, and every one of the 1,689
grades by predicting each point the way production does. Its corrections are made here
and were not re-reviewed.

## Outcome

Rule 1 applies: `r` is 0.179%, under the 0.2% line. The instrument check passed (all ten
node checks equal the model's rows) and coverage passed. The rule is settled: it stays
rule 1 when the near-limit failure passes (0.119%) and when near-limit passes fail
(0.179%; there are none).

The result sits right at the line. Three failures is the most rule 1 allows: one more
anywhere would have given rule 2 (about 0.239%). The one ungraded point, flip-flop
(58, 2, 20), would by itself have given 0.238% had it failed. "Settled" in the plan covers
only the near-limit extremes, not this.

At these 1,675 graded points, the refined model shows no sign of needing more nodes
before a held-out set. Under the plan, the next step is a new held-out design, which is
the user's decision, with its own contract check and the user's approval of the exact run.
That design must keep away from this probe's points.

## Run

`uneven-refined-probe-20261108-r2-1` (attempt `-q`), commit `918f817da`, executable
`c2b465c8`, contract `ef8dc1d1`, approved by the user ("Yes, start it (Recommended)",
which also approved the raw removal below). Launched 02:41:06 UTC November 9; the summary
was written at 12:02:26 UTC, 9 h 21 min against an estimate of 8.2 to 10.0 h. It ended
`UNEVEN_RERUN_FINISHED_WITH_FAILURES`, the expected outcome when any condition is invalid.

- 15,210 requests: 7,245 simulations returned (5,070 switching and 2,175 control, as
  planned) and 7,965 reused a shared deck. No call failed, aborted or timed out. Per
  simulation run, the flip-flop averaged 20.8 s and the clock buffer 21.9 s, against
  21.1 s and 22.7 s in the new-node run. The slowest took 47.5 s, against the 600 s limit.
- 1,689 conditions validated and 1 was invalid: flip-flop (58, 2, 20), a refinement
  failure (smooth current difference over budget, levels 0 and 1), the kind earlier runs
  had. It was recorded and not retried.
- Summary `10649cb4`. All 54,076 recorded artifact hashes match the files, and no
  recorded file is missing.
- Raws: 5,067 switching raws (74.5 GiB) were removed after their rows were saved
  (1,689 x 3), manifest `223a877f`. The 2,175 control raws and the invalid condition's
  3 raws stay: 2,178 raws, 30.8 GiB.
- Free space was 161.1 GiB at launch and 129.7 GiB at its lowest. The disk guard never
  acted, and both launchd jobs exited 0 and were removed. The two folders hold 31.1 GiB.

The removal manifest's `rule` text, compiled into the route, cites the October 24
retention amendment. That amendment does not cover this run. The removal rests on the
user's approval of contract `ef8dc1d1`, recorded in `user-run-authorization.json`.

Grading: ignored test `refined_probe_grade` at `03a145260`, whose grader and fixture code
equal the reviewed commit. Output `grade/result.json` and `graded/probe.jsonl`.
`analyze.py`, pinned by the contract, gives `analysis.json`. Records are in
`target/uneven-refined-probe-analysis-20261109-r1` and
`target/uneven-refined-probe-preparation-20261108-r1`.

## Instrument check and coverage

All ten node checks validated, and each saved row's curve and endpoints equal the model's
stored row. Five of those rows came from the October main pass and five from the
new-node run. The five on load node 5 deliberately repeat points the new-node run
measured, under other case names, so they check the route rather than add new data.

Four points touch a filled node and are left out of the rate and coverage. Every cell type
has all its counted points graded except the flip-flop (958 of 959, lowest slew cell
97.9%), so coverage passes.

## Rate

| Cell type | Failed | Share | Weight |
| --- | --- | --- | --- |
| Inverter | 0 of 40 | 0% | 2/84 |
| NAND2 | 0 of 160 | 0% | 8/84 |
| MUX2 | 0 of 478 | 0% | 24/84 |
| Clock buffer | 0 of 39 | 0% | 2/84 |
| Flip-flop | 3 of 958 | 0.31% | 48/84 |

`r` = 0.179%. By region, as description: fast cells 0.120% (1 failure), slow cells 0.238%
(2 failures). The slow figure is over 0.2% on its own; the rule is on the whole set.

The passing points are far from their limits: the median point's worst check is 0.13 of
its allowance, the closest pass is at 0.85, and none is above 0.9.

## The three failures

All three are flip-flop activity times. Every other check on them passed.

| Point | Slew, load | Check | Error | Allowance | Share |
| --- | --- | --- | --- | --- | --- |
| (40, 14, 4) | 1,370 ps, 2.4 fF | t10 | 77.6 ps | 53.6 ps | 1.45 |
| (40, 14, 15) | 1,370 ps, 77.6 fF | t10 | 77.6 ps | 53.6 ps | 1.45 |
| (58, 8, 14) | 190 ps, 63.5 fF | t90 | 21.85 ps | 21.79 ps | 1.003 |

The sections below are description, chosen after seeing the numbers.

- Event 40, in the slowest slew cell (1,252 to 1,500 ps): the same miss to within 0.02 ps
  at 2.4 fF and 77.6 fF. Load plays no part, so the miss probably covers that whole slew
  cell. The plan puts two points in each slow cell on purpose; both count. Its t10 sits
  where accumulated activity barely moves: one point of share moves the time by 125 ps,
  more than twice the allowance. The prediction's share at the true time is 9.97% against
  10%. The four corners' own t10 values span only 29 ps, and moving the corners' marks
  without blending (transport) misses by 21 ps; the blend's own curve puts the mark 77 ps
  off. Event 40's other 18 points pass, with no timing check
  above 0.08 of its allowance. This resembles held-out case 110 (a slow-slew t10 on a
  plateau), but that is a pattern, not a cause.
- Event 58, in the fast cell from 160 to 226 ps: t90 misses by 21.85 ps against 21.79 ps.
  It is near the limit by the plan's bound, and it is the same 21.85 ps miss the model
  check found at twelve event-58 anchors, all at 190.3 ps with loads from 2 to 171 fF.
  So this miss also does not depend on load and probably covers its whole slew cell. The
  corners straddle the mark by 36.5 ps and transport misses by 3.5 ps; the blend moves it
  further.

## Limits

- One point per cell measures near the middle only, and the centre may not be the worst
  place. Each event has ten points per region, so an event's problem shows only where its
  points fall.
- The inverter and clock buffer have 20 points per region; the rate is a whole-model
  figure.
- Comparisons are with saved rows. One failure is near the limit, and the rule holds
  either way.
- Both flip-flop misses (event 40 from 1,252 to 1,500 ps, event 58 from 160 to 226 ps)
  look load-independent, so they likely span their slew cells. A held-out point of either
  event in those cells would likely fail; the next held-out design should know this.
- Rule 1 says the refined model looks ready for a held-out question, not that a held-out
  set will pass. At 0.179%, 336 points would be clean about 55% of the time if failures
  were independent, and failures cluster by event.
