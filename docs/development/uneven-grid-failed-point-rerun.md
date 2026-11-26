# Uneven-grid failed-point rerun (plan step 5, October 28, 2026)

The full calibration `uneven-calibration-20261025-r2-2` finished with failures
(summary `a4ca9acf`): 11,390 of 11,418 conditions validated and 28 did not.
Ten had a solver abort ("Timestep too small", at an input source's current:
inverter event 1, NAND2 event 2 x3, clock buffer events 34 x5 and 35). Eighteen
returned every call but failed refinement (adjacent levels differ by more than
the unchanged 1 µA limit): NAND2 events 3 and 7 x6, MUX2 21, 23 and 33, clock
buffer 35, flip-flop 44, 48, 58 x2, 64 and 70 x2. The four aborts at events 1
and 2 repeat the stopped r2-1 attempt exactly.

## Policy

`fixtures/cell-current/uneven-grid-rerun-policy.json` (module `uneven_rerun`)
lists exactly those 28 conditions and three ordered recipes ("rungs") for
their switching calls at all three levels:

| Rung | TRTOL | VNTOL | Matrix solver |
| --- | --- | --- | --- |
| a | x 0.5 | unchanged | unchanged |
| b | x 0.5 | unchanged | switched (KLU and SPARSE swapped) |
| c | x 0.25 | x 0.5 | unchanged |

Precedents: halved and 3/8 TRTOL fixed the 7 x 7 grid's clock-buffer
refinement failures; KLU cured five NAND2 solver aborts in the cell-policy
screen. Each rung is at least as strict as the calibration recipe.
Static controls, maximum timesteps, method, RELTOL, CHGTOL, ITL4, stimulus,
window, every check and every limit stay the calibration's. Controls render
byte-identical decks.

## Run

Route `rerun-uneven-grid` (the uneven-grid flags plus `--source-summary`).
Before any label it checks the source summary's hash, that it finished with
failures on these inputs and profile, and that its invalid conditions,
read through every summary-bound case record, are exactly the list. Rung `x`
is the attempt `<label>-x`: rung a runs all 28; each later rung runs only the
conditions no earlier rung validated, so a condition takes the first rung
that validates it. A rung that neither completes nor finishes with failures
stops the rerun. Rungs share the policy's profile identity, so one review
record binds them; each summary records its rung, conditions, source and the
previous rung's summary hash.

Each rung is a pooled uneven-grid attempt with the calibration's admission
style, manifest limits (600 s per call), failure recording and raw retirement;
validated rows are `rows/condition-NNNNN.bin` under the full-grid index. No
rung builds a model. Outcomes per rung: `complete`, `finished_with_failures`
or `blocked`; the rerun prints `UNEVEN_RERUN_COMPLETE`,
`..._FINISHED_WITH_FAILURES` or `..._BLOCKED`.

Model assembly (step 6) uses the main run's 11,390 rows and each listed
condition's first validating rung. No accuracy or held-out claim follows.

## Result and diagnosis (October 28)

`uneven-rerun-20261028-r2-1` finished with failures in 37 minutes: rung a
validated 18 of 28, b 2 of 10, c 2 of 8. Six conditions remain invalid. The
diagnosis replayed retained outputs through the production checks with the
ignored test `replay_uneven_grid_conditions` (no simulator run; outputs
in the rerun preparation's `diagnosis-20261028`).

- NAND2 (7,0,5), (7,1,4), (7,2,2): levels 1 and 2 differ by 21.2, 10.1 and
  4.9 µA (limit 1 µA; peak supply current 0.14-0.19 mA), identical to three
  decimals in r2-2 and all three rungs. The difference sits exactly at the
  input ramp's start corner: level 2 classifies the current step there as a
  jump, levels 0 and 1 as a fast excursion. This is a comparison
  (classification) problem, not simulator accuracy, so no recipe fixes it.
  The rungs that validated (7,2,3), (7,3,0) and (7,1,3) only changed that
  classification by chance.
- Clock buffer (34,5,9), (34,6,14): ngspice stops ("Timestep too small" at
  the input source) at exactly the input ramp's start corner. The failing
  level moves between runs (level 0 in r2-2, level 0 or 1 in the rungs), so
  stricter settings only move the crash. The same holds for the points the
  rungs fixed at events 1 and 34.
- MUX2 (23,2,4): in r2-2 it missed by under 1% (1.009 and 1.005 µA against
  1 µA). In every rung the stricter settings instead stopped ngspice at
  0.89 ns, the start corner of an earlier input ramp.

All six failures occur at an input ramp's start corner.

## Corner-step rerun (user decision, October 28)

The user chose to fix the comparison for the three NAND2 points and to fill
the three crash points from neighbours when the model is built (step 6).

At those corners every level steps by the same current (-79.11 µA for
(7,0,5)) over a sub-attosecond raw interval whose width differs by level. A
~1 µA ripple about 0.8 fs later joins the step's cluster at levels 0 and 1
(one interval changes by 1.10 µA, over the 1 µA grouping limit) but not at
level 2 (0.92 µA). So levels 0 and 1 keep the cluster raw as a corner
overrun, level 2 reconstructs a jump, the comparison keeps the unmatched
jump raw, and two near-vertical raw lines of different widths differ by
4.9-21.2 µA at one instant.

Comparison revision 15 (`discontinuity::corner_steps`) keeps revision 14 and
adds one rule. For a jump at a prescribed input corner that only one level
resolved, the end of the step in each level becomes a fixed landmark paired
like the corner. The step is the unique largest raw interval inside the
corner's ±0.5 fs jump band changing in the jump's direction by more than
1 µA, and it must end after the corner; otherwise nothing is added. No raw
sample, limit or other check changes, and equal jump topology is compared
exactly as before. Replaying r2-2's retained outputs, it validates all six
event-7 conditions that failed there and changes no other failure.

The corner-step policy (`uneven-grid-corner-step-rerun-policy.json`, format
v2) selects it only for (7,0,5), (7,1,4) and (7,2,2), each invalid in the
ladder's last rung (`uneven-rerun-20261028-r2-1-c`, summary `117a4bc2`). Its
single rung `d` keeps the calibration recipe, so every deck is byte-identical
to r2-2's. The route takes `--rerun-policy` (either fixed policy) and
`--source-summary` (r2-2 for the ladder, the rung-c summary for this one).
The 11,412 conditions validated so far are untouched. Whether the held-out
references use revision 15 is decided when that protocol is frozen.

Run `uneven-corner-rerun-20261028-r2-1` (rung `-d`, summary `431d5f86`,
October 28) completed: all three validated. Its 27 decks and parsed raw data
are identical to r2-2's (only the raw files' headers differ). So 11,415 of
11,418 conditions are validated; (23,2,4), (34,5,9) and (34,6,14) remain for
the neighbour fill in step 6.
