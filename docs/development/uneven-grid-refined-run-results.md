# Refined grid: new-node run result (November 7, 2026)

Status: run, failed-point rerun, model assembly and model check done; both evidence reviews
(round 1, Claude Opus 5.5) accepted, their notes applied here and not re-reviewed. The
model check meets the plan's rule, and its independent review accepted it. Calibration only: no model,
limit, profile or held-out record changes, and no accuracy claim follows. The plan is
[uneven-grid-refined-plan.md](uneven-grid-refined-plan.md).

## Outcome

`uneven-refined-calibration-20261103-r2-1` (attempt `-n`) ended
`UNEVEN_RERUN_FINISHED_WITH_FAILURES`, the expected outcome when any condition is invalid:
20,404 of the 20,454 new nodes validated and 50 did not (0.24%, against 0.25% in the
October uneven-grid calibration). Each validated node has its row saved and recorded. The
50 go to the failed-point rerun (plan step 1 after the run).

## Run

- Commit `84b5f2089`, executable `93266402`, contract `e2ea1a07`; the build checkout was
  clean at that commit at admission and after the run. Launched 00:03:06 UTC November 4
  and finished about 12:00 UTC November 7: 3.5 days, inside the 3.0 to 3.7 day estimate.
  Both one-shot launchd jobs exited 0 and were removed. The disk guard never fired
  (lowest free space 31.0 GiB, November 5, before the mid-run cleanup).
- 184,086 requests: 63,654 distinct simulations launched, as planned (61,362 switching,
  2,292 control), and 120,432 reused. 184,072 returned; 14 ended in solver aborts, were
  recorded and not retried.
- Mean returned simulation 15.5 s; inverter 2.8, NAND2 4.1, MUX2 9.1, flip-flop 21.1, clock
  buffer 22.7. The slowest returned call took 72.2 s (clock buffer). The four clock-buffer
  solver aborts ran 215 to 289 s before stopping, the ten inverter and NAND2 aborts 18 to
  53 s; all under the 600 s limit. The flip-flop's 48 events, run last, set the pace for
  the final two days.
- Summary `2bcf8bd4a56cc9be4bba689dcc13ae14220aae8db6a5f2424afd1a217215d820`
  (157.8 MB, under the 320 MiB cap). All 654,342 artifact hashes it records match the
  files (cases, invocations, numerical failures, raw removals, rows); the 20,404 row files
  on disk are exactly the recorded ones.
- Raws: 61,212 switching raws removed after their rows were saved (20,404 x 3), manifest
  `1348d2c8` (18.4 MB, under the 32 MiB credit). Kept: the 2,292 control raws and the 150
  switching raws of the 50 invalid conditions. On disk: 38.6 GiB (34.3 native, 4.3
  records), the plan's 36.5 GiB plus about 40 MB per invalid condition; the storage budget
  reserved 412 GiB of its 512 GiB cap.
- The removal manifest's rule field cites the October 24 retention amendment, which names
  only the uneven grid's full calibration. The authority for these deletions is the user's
  November 3 approval of contract `e2ea1a07`, whose retention rule covers them.

## Invalid conditions (event, slew, load on the refined grid)

Solver aborts, 13 conditions, 14 calls ("Timestep too small" at an input source, the
failure October's ladder rungs partly fixed):

- Inverter (1,3,3), (1,5,0), (1,9,19).
- NAND2 (2,5,17), (2,6,11), (2,7,10) (two calls), (2,9,11), (2,9,19), (5,7,21).
- Clock buffer (34,7,16), (34,9,20), (34,9,22), (34,14,25).

Refinement, 37 conditions: every call returned, but adjacent levels differ by more than
the unchanged limit (31 smooth-current, 5 one-sided jump, 1 jump direction; (34,7,14) also
fails the smooth check):

- NAND2 (3,0,1), (7,1,8), (7,3,5), (7,3,6), (7,5,2).
- MUX2 (12,4,9), (13,0,23), (13,1,0), (13,2,1), (19,7,7), (21,3,2), (21,5,24), (32,9,5),
  (33,4,15), (33,4,23).
- Clock buffer (34,1,23), (34,7,14), (34,9,7), (34,9,10), (34,9,11), (35,0,11),
  (35,11,9), (35,11,13), (35,12,11).
- Flip-flop (36,7,7), (36,7,19), (41,7,8), (41,7,12), (56,0,3), (58,4,9), (58,4,19),
  (58,5,22), (70,1,14), (70,4,13), (70,8,3), (70,8,9), (75,10,17).

Ten of the 19 events here (1, 2, 3, 7, 21, 33, 34, 35, 58 and 70) also failed in the
October calibration, several at neighbouring nodes (NAND2 event 7 near (7,0,5), (7,1,4)
and (7,2,2) of the October list, now refined (7,0,10), (7,2,8) and (7,4,4)). The failures
sit in the same hard spots, now sampled more densely.

## Failed-point rerun (November 7)

`uneven-refined-rerun-20261107-r2-1`: fixed policy
`fixtures/cell-current/uneven-refined-rerun-policy.json` (`6c534fb6`), the 50 above with
the October ladder's rungs a, b and c, each compared by revision 15. Code review round 1
approved `d5e54658d` (its test notes in `b6d1e77ab`); run checkpoint passed; executable
`ae53f871`, contract `e37ac47a`. The user approved the exact run, including its raw
deletion ("Yes, start it (Recommended)"). Route `rerun-uneven-grid` on the refined inputs.

It ran 18:38 to 19:28 UTC (51 minutes) and ended `UNEVEN_RERUN_FINISHED_WITH_FAILURES`:

| Rung | Recipe | Ran | Validated | Time |
| --- | --- | --- | --- | --- |
| a | TRTOL x0.5 | 50 | 38 | 34 min |
| b | TRTOL x0.5, solver switched | 12 | 4 | 10 min |
| c | TRTOL x0.25, VNTOL x0.5 | 8 | 0 | 7 min |

- 42 of the 50 validated: 1 inverter in a and 2 in b, NAND2 7 in a and 1 in b, MUX2 7 in
  a, clock buffer 11 in a and 1 in b, flip-flop 12 in a. With the main run, 20,446 of the
  20,454 new nodes now have rows.
- Summaries `b28a1688`, `0800b53e`, `141dee9a`, each naming the source run and the
  previous rung. Every artifact hash they record matches (1,564, 364 and 233 files); rows
  on disk are exactly the validated conditions. 126 switching raws removed (38 x 3 and
  4 x 3), manifests `d045e938`, `0371858a` and `ed149745` (empty). Kept: each rung's
  control raws and every invalid condition's switching raws; 5.8 GiB in all.
- 33 calls aborted with "Timestep too small", recorded and not retried; the longest ran
  202 s. No call timed out.
- The removal manifests' rule field cites the October 24 amendment, which names only the
  uneven grid's full calibration. The authority for these deletions is the user's
  November 7 approval of contract `e37ac47a`, recorded in `user-run-authorization.json`.
- Independent evidence review (round 1, Claude Opus 5.5): accepted; its notes on the
  abort details below are applied and were not re-reviewed.

Eight conditions remain invalid:

- Refinement in every rung, the same check each time: NAND2 (3,0,1), (7,1,8), (7,5,2);
  clock buffer (34,7,14). As in October, the stricter recipes do not change these.
- MUX2 (12,4,9): solver aborts in a and b, refinement in c. MUX2 (21,3,2) and (32,9,5):
  aborts at level 0 in a and at every level in b and c. Flip-flop (56,0,3): aborts at every
  level in all three rungs. All four returned every call in the main run.
- Every abort is "Timestep too small" at an input source's current, at or near an input
  ramp: for (12,4,9), input A1's early ramp at 0.99 ns (S's source current); for (21,3,2)
  and (32,9,5), mostly about 30 ps before that ramp, once exactly at it and once at the
  end of S's switching ramp (19.19 ns); for (56,0,3), DE's ramp at 0.79 ns in b and the D
  switching ramp at about 19 ns in a and c (DE's source current); near the switching ramp
  at about 19 ns for the points rung b then fixed. This repeats the October diagnosis:
  stricter settings move the failure to a ramp rather than fix it.

## Refined model (November 7)

`uneven-refined-model-20261107-r2-1`, route `assemble-refined-model`, no simulator. Policy
`fixtures/cell-current/uneven-refined-model-assembly.json` (`15ef987d`); commits
`57a7b2231`, `466696686` and `38bb0bb7e`, code review round 1 (two findings, fixed) and
round 2 approved; executable `2a5cf0c4` from a clean build checkout
(`native-refined-model-assembly-build`); records in
`target/uneven-refined-model-assembly-preparation-20261107-r1`.

- Model `4ed25c8d430a2a8257646cd0a496bb8404eb97f5f4ad4817a90ca63135cc6b31`, format 6,
  2,639,451,099 bytes in 2,518 chunks, all re-hashed; summary `4a4cc647`. 128 s, 12.2 GB
  peak memory. The dry run gave the same model.
- 31,872 rows: 11,415 measured October rows carried unchanged to their refined nodes
  (11,390 from the main pass, 18, 2 and 2 from ladder rungs a to c, 3 from the corner-step
  rung), 20,404 from the new-node run, 38 and 4 from the refined ladder's rungs a and b,
  and 11 fills. The summary states each source's comparison revision: 14 for October's
  main pass and ladder rungs, 15 for its corner-step rung and every refined source.
- Fills, by the October rule on the refined grid, each from two measured neighbours:
  NAND2 (3,0,1), (7,1,8), (7,5,2); MUX2 (12,4,9), (21,3,2), (23,4,8), (32,9,5); clock
  buffer (34,7,14), (34,10,18), (34,11,28) on slews; flip-flop (56,0,3). The October fills
  (23,2,4) and (34,5,9) now use closer neighbours; (34,6,14) is unchanged at (34,11,28).
- Each fill's record of its stored row against the blend it averages shows peak gaps up
  to 91 µA at fast-slew fills (NAND2 (3,0,1), against a 119 µA peak) with charge gaps
  near 1e-17 C: very sharp steps averaged over grid cells, not fill error. October's
  "at most 16 µA" does not carry over.
- The dry run found two gaps, fixed before the review: the model accepted no axis longer
  than 15 (now 16, 23, 25 and 29, on the refined grid only), and that record stopped when
  a sign change rounded onto a segment end (now taken at that end; comparisons keep the
  strict area).

## Model check (November 7)

The plan's check (after the run, step 3), on calibration rows only, no simulator: ignored
test `refined_model_check` (grader `refined_check_event`, commits `4f2c0b157` and
`2456d0dca`) on model `4ed25c8d`. Output in
`target/uneven-refined-model-check-20261107-r1/graded-r2`.

- Node check, exact: all 2,058 of the interior probe's validated points lie on refined
  nodes, and every stored row equals its probe row (curve and endpoints).
- Off-node check: the closer-load pilot's 581 validated anchors (each inside a refined
  cell) and the closer-slew pilot's 569 (each on a load node, between slews), graded as
  the probe was against the refined model's own blend. 20 of 1,150 fail (1.74%): 10 in
  each set, every one on the t90 timing check alone; none is next to a fill.
  - Flip-flop event 58, 12 points, all at 190 ps (between refined slews), each 21.8 ps
    late against a 21.8 ps allowance: at the limit.
  - MUX2 event 24, 5 points at 95 and 135 ps, up to 1.9 times the allowance.
  - Inverter event 0, 3 points at 190 and 269 ps, up to 1.2 times.
  - For scale: the uneven model at the probe's own points failed 66 of 2,054 graded, 51
    of them on averaged current; no averaged-current failure remains here.
  - Sensitivity: with the 12 event-58 points passing, 8 of 1,150 fail (0.70%); counting
    the six invalid anchor conditions as failures gives 2.25%, and the probe's event-share
    weighting 2.26%. No passing anchor is within the probe's near-limit bound; the closest
    pass is at 0.97 of its allowance.
  - Independent review (round 1, Claude Opus 5.5): accepted; it reproduced the result
    three ways, including predicting every anchor through a copy of the production
    predict path. Its minor notes are applied here and in the test.
- Rule (fixed in the plan): the node check is exact and 1.74% is at most 3%, so the next
  step is the short slow-slew probe (320 to 1,500 ps cells, still unmeasured), then a new
  held-out design.
- The grader's first count compared the comparison's own outcome, which says
  "mismatch" rather than "fail", and found none; corrected in `2456d0dca` to count the
  point outcome as the probe's analysis does. The graded records of both runs are
  identical (`graded-r1-miscounted` is kept).

## Next

The slow-slew probe: a design and its decision with the user first, then the user's
approval of the exact run.

## Limits

- The case records give each refinement failure's check, not its size; sizes need a
  replay of the kept raws.
- Eight conditions have no measured row; the fill rule's error there is not measured.
