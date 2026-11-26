# Uneven-grid held-out set (plan step 6, October 28, 2026)

Status: user decisions recorded October 28. This authorizes no held-out
run; that run needs its own frozen contract, an independent contract check
and the user's approval of the exact run.

## Decisions

The user chose the recommended option for each question (October 28):

1. **Points: two slews by two loads per event, 336 conditions.** Each sits at
   the centre of one grid cell, so it tests interpolation only: one cell in
   the factor-2 ladder and one in the uniform part of each axis.
   - Slew (every cell): 60 ps, centre of 40-80 ps; 879.17 ps, centre of
     755-1,003.33 ps (7/12 of the 10 ps to 1.5 ns range).
   - Load: 6 fF, centre of 4-8 fF; and 7/12 of each cell's legal load range,
     the centre between its 3/6 and 4/6 nodes: inverter 105.96 fF,
     NAND2 97.41 fF, MUX2 173.78 fF, clock buffer 893.69 fF, flip-flop
     100.08 fF.
   - No earlier held-out set used these coordinates. The consumed sets sat at
     1/4 and 3/4 (quarter points) and 1/12 and 11/12 (outer twelfths) of each
     range; 3/4 and 11/12 are centres of other cells of this grid and are not
     reused.
2. **Points next to a filled grid point are reported separately**, outside the
   main pass/fail result. A held-out point is fill-adjacent when a corner of
   its cell is one of the three filled nodes. With these points that is one
   condition: MUX2 event 23 at 60 ps and 6 fF (corner (23,2,4)).
3. **Pre-check on calibration points first.** Before any held-out point is
   used, one calibration node per event (84) is simulated again with this
   grid's calibration recipes and every raw output kept, and each is graded
   with the held-out reference precision rule. Even events use the node at
   80 ps and 8 fF (slew index 3, load index 4, a corner of the ladder cell);
   odd events use 755 ps and the lower load node of the 7/12 cell (slew index
   7; load index 8 for the inverter, NAND2 and flip-flop, 9 for the MUX2, 11
   for the clock buffer, a corner of the uniform cell). None of these failed
   in the calibration. If all 84 pass, the rule is frozen unchanged; if any
   fails, the failures go to the user before any held-out point is used.

## Fixed

- The model `3cc94429` (`uneven-model-20261028-r2-1`), its inputs, recipes
  and window (-8 to +16 ns).
- Model accuracy allowances in `compare_curves`.
- The reference precision rule approved October 21: scaled ceilings, raw
  level differences only, event 57 static-control activity reported but not
  gated ([acceptance-scaled-precision-plan.md](acceptance-scaled-precision-plan.md)).
- Predictions for all 336 conditions are generated from the frozen model and
  saved with an ordered hash index before any held-out reference exists.

## Pre-check mechanics

`fixtures/cell-current/uneven-grid-precision-check-policy.json` (format
`powerscope-uneven-grid-precision-check-policy-v1`) lists the 84 nodes. It is
a third fixed policy of route `rerun-uneven-grid` (`--rerun-policy`), source
the full calibration r2-2, where every listed node must have validated. Its
single rung `p` keeps the calibration recipe and checks; a validated
condition's row is saved as usual but its raw outputs are kept rather than
retired. Afterwards the ignored replay `replay_uneven_grid_conditions` with
`POWERSCOPE_UNEVEN_REPLAY_PRECISION=1` grades each validated node with the
October 21 rule (`calibration_precision_diagnostic`; its `approved` entry
applies exactly the held-out reference precision rule). That grade is not a
full held-out reference pass: a held-out reference must also meet its
policy's other checks, notably the raw 2 ps adjacent-level timing gate, so
the pre-check also reports each node's raw timing differences against 2 ps.
Calibration nodes use calibration recipes and checks, so the pre-check is
evidence about the rule, not a held-out reference proof. No held-out
condition, prediction or model change is involved.

## Pre-check result (October 28)

Run `uneven-precision-check-20261028-r2-1` (rung `-p`, summary `fabae496`,
build of `e694654f8`) completed in 31 minutes: all 84 nodes validated, 384
calls launched and 372 reused, no raw removed. The grading replay
(`precheck-grades.jsonl` in the preparation) passed all 84 under the October
21 rule: the largest share of any ceiling used was 0.91% (averaged current),
and the largest raw adjacent-level timing difference was 0.13% of 2 ps. The
rule is therefore frozen unchanged for this grid's held-out run.

## Held-out set and predictions

`HeldOutSet::UnevenCellCentres` selects this set explicitly on the uneven
manifest only (`events::uneven_cell_centres`; coordinate hash
`7ae8e6a8`, frozen by `events` tests in the outer-twelfths text form). The
uneven model predicts held-out cases of this set only; each must sit bit for
bit at the midpoint of its model cell's nodes. The ignored export
`uneven_held_out_prediction_preparation` reads the assembled model through
its summary and chunk hashes and writes 336 `case-NNNN.json` files and
`index.json` last, each marked `fill_adjacent` from the assembly's fills (one
condition: event 23 at 60 ps and 6 fF). The official export comes from a
clean build of the reviewed commit, before any held-out reference, with an
independent byte-for-byte reproduction.

Saved October 28 from a clean checkout of `bd6419340` (review approved, no
findings): `target/uneven-held-out-predictions-20261028`, 336 predictions,
index `ddcde948`, one fill-adjacent condition. A source-only rebuild
reproduced all 337 files byte for byte, as did the reviewer's own run. No
held-out reference exists for these coordinates.

## Native route (October 28)

The candidate54 held-out route (`accept`, [native-acceptance.md](native-acceptance.md))
gains a fourth contract kind, `powerscope-native-uneven-grid-acceptance-contract-v1`.
Authority, governing records, build identity, the one-shot supervisor and the
consumption markers work as before; the catalogue marker names the uneven
inputs and this set. The user chose (October 28) to record and retry failed
references rather than stop.

- Reference policy
  `fixtures/cell-current/reference-profile-r2-held-out-uneven-grid-proposed.json`
  (`acceptance_reference::parse_uneven`): derived from the exact uneven-grid
  calibration profile, so the window (-8 to +16 ns), settling, trace limits
  and candidate54 default recipes are the calibration's (decks carry the same
  options), with the 7 x 7 held-out floors and budgets, the October 21 rule
  and the 2 ps gate. Roles: event plus both controls, three levels: 3,024
  fresh calls.
- Limits: 600 s per call and a 48 MiB raw cap (the calibration's), 90,720 s
  per attempt, four workers. Each finished call keeps 53 MiB reserved, so the
  reservation ceiling is 168 GiB; disk need is the storage estimate,
  107.4 GB if every possible call wrote the calibration's largest raw
  (28.2 MB), and launch requires 116.0 GB free (estimate plus the 8 GiB
  reserve). Expected use is about 60 GB.
- Failures: a contained timeout, the exact solver-abort transcript or a
  numerical failure is recorded (after the same one-child and code-identity
  checks as the calibration) and the run goes on; any other failure stops it.
  After the main pass, a condition whose event calls did not all return, or
  whose reference failed its checks, with all six controls returned, is
  retried with rungs a, b and c of the failed-point rerun in order (event
  calls only, at all three levels, main-pass controls reused). It takes the
  first rung whose reference passes; the model comparison never chooses. At
  most 16 conditions are retried (144 calls); with more, none are. Retries
  have their own call numbers and record paths (`acceptance-retry-<rung>`).
  Controls are kept for at most 16 conditions; the seventeenth releases
  them, so memory stays bounded however many points fail.
- A recorded failure's deck and its observed raw (or the absence of one) are
  checked again in the terminal closure, like a returned call's.
- Result: the main result covers the 335 other conditions; any of them
  without a valid reference makes it INVALID. The fill-adjacent condition
  (case 92) is graded and reported in `fill_adjacent` only.
- Summary (format `powerscope-native-uneven-grid-acceptance-result-v1`): one
  compact row per case naming its published `cases/case-NNNN.json` report
  and its hash (a full row is about 19 KB, so 336 of them would nearly fill
  the 8 MiB summary). Recorded failures keep their fields inline, except
  long ones (the staged-source index, settings) stored once in
  `recorded_failure_shared` under their hash. Even 3,024 recorded failures
  stay within the cap.
- Preparation `prepare-acceptance-uneven` (read-only) checks the assembly
  summary and chunks, the five calibration summaries it names (single-link
  copies under `--calibration-archive/<label>/summary.json`), every saved
  prediction byte, and renders every deck the run may use (3,024 main plus
  3,024 retry event decks; index `1216db3b`, pinned in the contract code).
  The bundle adds `base-inputs.json` (candidate54's fine-grid inputs).

The first run of the preparation on the real files (October 28, 24 s)
reproduced all 336 saved predictions byte for byte. No reference has been
generated.
