# Step 5 follow-up 1 held-out contract check, r1 (November 11, 2026)

Independent check of branch `cpu-droop-step5b` at `7f04c7219` (on main `b51063681`; new commits
`132cb8b3e` and `7f04c7219`) and of the frozen folder `followup-1/held-out-1` (contract sha256
`8ea680ed…1e41`). Nothing was edited, staged or committed. No ngspice ran on any deck. Nothing was
written in `followup-1/`.

## Verdict

Ready to ask the user to approve the run. No P1 or P2. The contract matches the design note's
follow-up 1 and the earlier step-5 pattern. It regenerates byte for byte from `7f04c7219`. The
P3 points below need no change before the run and no refreeze.

## Findings

**P3-1 `tools/cell_char/run.py:517`: `merge-tables` accepts a table set whose build failed.**
`build` writes `tables/` whenever every class is complete, even when the density check fails, so
`followup-1/build/tables` (attempt 1, density 1.63) exists. `freeze` refuses such a build
(`build_passed`); `merge-tables` does not look. Estimate 3 used the right set: the merge record
names build-3 and build-2, and the merged `tables.bin` is build-3's bytes then build-2's bytes
exactly. Smallest fix, later: have `merge-tables` read each set's sibling `build-report.json`,
refuse it unless `build_passed`, and record its hash in `merge-record.json`. This does not touch
`freeze`, `draw`, `deck.py`, `table.py` or `signal.py`, so it needs no refreeze.

**P3-2 Estimate 3 is being built from tables not yet checked.** `estimate-3/events.json` already
uses the merged tables. Step 5 did the same with estimate 2, so this is fine. The estimate-3
result must quote this held-out outcome. If it is FAIL or INVALID, it must say the `buf_12` and
`inv_16` curves are unvalidated, or solve again with them rough.

**P3-3 Wording for the result (do not edit the frozen inputs).**
- `docs/development/cpu-droop-step5-design.md:182` and `:191` still say "six more" cell types.
  With follow-up 1 it is eight. Fix in the follow-up result or the design note.
- `fixtures/cell-char/sources.json:3` says "the six new netlists"; there are now eight. Do not
  edit it before the run. Its sha256 is in both plans, and `freeze` refuses a changed file.
- The contract numbers the classes 0–3. Estimate 3's merged set numbers them 20–23. The result
  should map them.
- `grid.json` says "November 12" (UTC); the design note says November 11 (local). Harmless.

**P3-4 The tightest class gets two points.** `buf_12` A fall (class 1) is closest to its limit:
density 0.84 at doubled spacing. The worst is near slew index 2 of 9, falling to 0.22 by index 7.
One of its two points (h04, 200 ps) sits in that hard interval. The extra points go to class 0,
which is the `place2563` spot's class and carries 94% of `buf_12`'s charge. That follows the
design. The result should name class 1 as the class with the least margin.

## What I verified

**Netlists (`132cb8b3e`).**
- I fetched `buf_12` and `inv_16` from the two upstream raw URLs at `cda3df2a`. Their sha256
  matches `sources.json` and the committed files: `4288d2f3…` and `c016c54d…`. As a control,
  `inv_6` and `buf_4` also match.
- The entries follow the earlier cells' pattern: path, stage, sha256, upstream commit and URL.
- Each netlist has 16 `nfet_01v8` and 16 `pfet_01v8_hvt` devices, so only the two pinned models
  are needed.
- The `.subckt` ports are `A VGND VNB VPB VPWR X|Y`, matching the Liberty pins.

**Classes and grids.**
- `calibration-2/plan.json` holds exactly the tally's four classes for the two cells. Its tally
  and sources hashes match `../tally.json` and `sources.json`. Its grid equals `grid-2.json`.
  Attempt 1's grid equals `grid.json`.
- Class order follows the plan rule: `buf_12` rise (0), then fall (1); `inv_16` fall (2), then
  rise (3).
- The axes recompute from the tally ranges widened by 10%. Every axis is evenly spaced, since
  all ranges span less than 4×.
  - class 0: 5 × 5, 283–748 ps, 316–483 fF;
  - class 1: 9 × 9, 136–341 ps;
  - classes 2 and 3: 17 slew points, load 0.
- The design note's ranges are right: 312–680 ps and 348–439 fF.
- Deck counts: attempt 1 has 96 and attempt 2 has 152 (29 + 85 + 19 + 19), with 0 failed.
- Both calibration plans regenerate from a `git archive` of `7f04c7219`: `plan.json`, all deck
  files and all staged sources are byte-identical.

**Builds.**
- build-2:
  - invalid 0;
  - precision 0.000253 over 12 corner pairs;
  - storage 0.0134 over 140 curves;
  - density worst 0.842 (class 1, point [2, 0], averaged current) over 128 points;
  - failures 0, unresolved timing 0, 4 of 4 classes complete.
- build-1: the same precision and storage. The corner decks are identical, since 9-point and
  5-point axes share their ends. Its density failed 10 times, all in class 1 at slew indices 1
  and 2 (1.62–1.63 and 1.20–1.25). That is "1.63, between slew points", as stated.
- The design note and `grid-2.json` record attempt 1 honestly, and attempt 1's files are kept.
- Timeline: build-1 at 23:18:48, `grid-2.json` at 23:19:06, build-2 at 23:22:36, commit
  `7f04c7219` at 23:23:12, contract at 23:23:20. No reference existed before the change.

**Contract.**
- The contract hash is `8ea680ed…`. It has seed 20261112, extra classes [0] and tool commit
  `7f04c7219…` in full.
- There are 10 points: 4 for class 0 (`buf_12` A rise) and 2 for each other class. That makes
  20 decks.
- Every point lies inside its grid. The smallest margin is 0.267 of the local step, at h07 on
  the slew axis. There are no ratio axes. The `inv_16` loads are exactly 0.
- All 10 prediction hashes match. Each prediction equals `table.blend` of build-2 bit for bit,
  and my own bilinear blend agrees exactly.
- The predicted charges have the right physics:
  - `buf_12` rise: 631–867 fC, rising 1.8 V per fF of load;
  - `buf_12` fall: about 46 fC;
  - `inv_16` fall: about 43 fC;
  - `inv_16` rise: about −23 fC. The Liberty tally is also negative here (−20.5 fC per event).
- The hashes of `plan`, `build-report`, `tables.json` and `tables.bin` match calibration-2 and
  build-2. The deck rules, window, bin and source hashes equal the plan.
- `ngspice` equals `calibration-2/ngspice.json` and `calibration/ngspice.json`. The binary on
  PATH today hashes to `5845b18c…` and reports ngspice-47.

**Regeneration.**
- `freeze` from a `git archive` of `7f04c7219` rebuilds the whole folder (`diff -r` clean). The
  inputs were calibration-2, build-2, `sources.json`, `--seed 20261112` and `--extra 0`. That
  covers the contract (same sha256), the predictions, all 20 decks and the 16 staged sources.

**Deck preparation (combinational cells).**
- Each deck has one input source. It starts at the pre-event level, with no preparation moves,
  and makes one ramp of length slew/0.6 centred on 19 ns.
- `buf_12` decks have `C_LOAD_X`. `inv_16` decks have no load capacitor. Level 1 differs only in
  the step.
- On 12 calibration-2 traces (three per class):
  - the input crosses 50% at 0.000 ps;
  - the 20–80% time equals the slew;
  - the output is at the expected level at −1 ns and at +10 ns, with one crossing.

**No run files.**
- `held-out-1` holds only the contract, `deck.cir` files, predictions and sources.
- There is no `trace.raw`, `status.json`, `run.log`, `run-started.json`, `run.json`,
  `ngspice.json` or `check-report.json`.
- Nothing in the step-5 data folder is newer than the contract except `estimate-3/`.
- It is the only frozen folder for follow-up 1.

**Tool.**
- Since the evidence review, `tools/` changed only by the `tool_identity` / `check` hardening
  (`1dc58de11`) and `merge-tables`. `freeze`, `draw`, `deck.py`, `table.py` and `signal.py` are
  unchanged.
- `python3 -B -m unittest discover -s tests -p 'test_cell_char.py'`: 17 passed.
- No `__pycache__` was left, and the tracked tree is clean. During the review an untracked
  `docs/development/cpu-droop-step6-design.md` appeared. It came from another session, not this
  check, and it does not touch `tools/` or `tests/`.

**Not verified.** The instance counts in the design note ("7" and "9 clock-load instances").

## Hash anchors for followup-1/held-out-1 at review time

Run from inside `held-out-1/`, as in contract check r1:

- `contract.json`: `8ea680edd3a70540eca5265fc6b09a73bb47f718ffe5d120821a50cdd67e1e41`
- decks (lines `<sha256> jobs/<name>/deck.cir`, names sorted, then hashed):
  `c65ec1127fa703dffdea269a688af65f38c68b3b30202c8161709dafd4696b34`
- staged sources (`find sources -type f | sort | xargs shasum -a 256 | shasum -a 256`):
  `71c56cc912431bf5d61b3d43860f6f9d15e4fdefdc72abcd8cf47533dfda4e00`
- predictions (`shasum -a 256 predictions/hNN.bin` for h00–h09, then hashed):
  `7b43aa1c0de789814161069f082e9da80b7f27aca99ca3918cd025ba841e30f3`
