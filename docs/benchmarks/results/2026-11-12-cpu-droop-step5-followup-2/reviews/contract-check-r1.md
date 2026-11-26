# Step 5 follow-up 2 held-out contract check, r1 (November 12, 2026)

Independent check of branch `cpu-droop-step5b` at `34a894ec4` (on main `b51063681`; follow-up 2
commits `542be8c5d`, `a808a0521`, `ae6b58078`, `34a894ec4`) and of the frozen folder
`followup-2/held-out-1` (contract sha256 `b8c165cf…02d6a`). Nothing was edited, staged or
committed in W. Nothing was written under T5. No ngspice ran on any deck; `simulate` and `check`
were not run. All regeneration happened in a temporary folder.

## Verdict

Ready to ask the user to approve the run. No P1 or P2. The contract matches the design note's
follow-up 2 and follow-up 1's procedure: same limits, rules, margin, deck rules and simulator.
The plan, the 900 calibration decks and the whole frozen folder regenerate byte for byte from a
`git archive` of `34a894ec4`, and build-3 rebuilds byte for byte from the calibration traces.
The P3 points need no change before the run and no refreeze.

## Findings

**P3-1 `docs/development/cpu-droop-step5-design.md:194`: the charges are given to the wrong
classes.** "The other 114 classes … stay rough. Their transistor-level charge is small: 3.4 to
4.8 fC per falling select … −0.9 to −0.1 fC per rising one". Those numbers are right, but they
are build-3's charges for the eight tabled classes (falling 3.44–4.82 fC, rising −0.905 to
−0.128 fC). The 114 rough classes have no transistor-level data. Reword in the result or the
design note, e.g. "The eight tabled classes draw 3.4 to 4.8 fC …". The contract records only
the design note's path, so this needs no refreeze.

**P3-2 `fixtures/cell-char/sources.json:3` and `:90`: stale notes.** Line 3 says "six new
netlists"; there are now ten (`mux4_2` and `clkbuf_1` came in `4e8a5543c`). Line 90 says the
`clkbuf_16` netlist is "used only for the tool check against the accepted model"; follow-up 2
now builds tables from it. Do not edit before the run: the file's sha256 is in the plan, and
`freeze` and the staged-source check depend on it. Mention it in the result.

**P3-3 The extra points cluster.** The seed put two of each `clkbuf_16` class's four points in
the same grid interval, about 1 ps apart: class 2 (A fall) h05 at 71.93 ps and h06 at 70.95 ps
(interval 2 of 16); class 3 (A rise) h08 at 121.55 ps and h09 at 120.83 ps (interval 4). So each
four-point class tests three distinct intervals, not four. Do not redraw: picking a new seed
after seeing the draw is the thing the frozen seed prevents. The result should say so.

**P3-4 Step 6 already uses these tables.** `target/cpu-droop-step6-20261112/events-2/tables`
merges build-3's tables (its merge record names `tables.bin` `0d273bc1…`, the contract's), and a
`step4_events` run with them was in progress during this check. That is the plan the step 6
design describes (diagnostic rerun before freezing), and follow-up 1 did the same. Step 6 must
quote this held-out outcome. If it is FAIL or INVALID, say the follow-up 2 curves are
unvalidated, or rebuild the events with those classes rough.

**P3-5 What a PASS will and will not show.**
- It checks table interpolation against fresh isolated-cell ngspice. It does not show that step
  6's `clkload7` miss closes. The `clkbuf_16` tables carry 18% less charge than the rough
  triangles step 6 used there (A fall 40.2 against 49.2 fC; A rise 34.5 against 42.0 fC) but a
  12–24% higher 10 ps peak (0.62 against 0.56 mA; 0.56–0.61 against 0.50 mA). Only step 6's
  diagnostic rerun can show the effect on the dip.
- For `mux4_2` the load axis does nothing physically. The output does not change, and the
  charge differs by under 1e-5 fC across loads at one slew. The held-out loads therefore test
  little; the slews carry the check.
- The check can still fail. The same measures failed attempts 1 and 2. Build-3's worst at
  doubled spacing is 0.56 (class 4, averaged current). The `mux4_2` currents (peaks 10–33 µA)
  sit near the 10 µA peak floor, but averaged current and timing still bite (0.56 and 0.42 at
  doubled spacing).
- The design's "every load gave the same ratio" (line 198) holds within 2.8% (attempt 1) and
  0.8% (attempt 2). "Nearly the same" would be exact.

## What I verified

**Code change (`a808a0521`).**
- `class_axes` (`tools/cell_char/run.py:116`) unpacks a list as [slew points, load points] and
  an integer as both. `table.axis` still returns one point for a zero load, whatever the count.
- Since follow-up 1's recorded result (`7daba5cad`), this is the only change to `tools/cell_char`
  and `tests/test_cell_char.py`. `freeze`, `draw`, `build`, `check`, `deck.py`, `table.py` and
  `signal.py` are unchanged. `merge-tables` already refuses a failed build (follow-up 1's P3-1).
- Other paths are unchanged, shown by regenerating with the new code:
  - attempt 1 and attempt 2 plans (both planned before the commit; square grids and zero
    loads): byte-identical, 308 and 756 decks;
  - follow-up 1's calibration-2 plan, with its own `sources.json` from `7f04c7219`: byte-identical;
  - follow-up 1's frozen contract (seed 20261112, extra 0): same sha256 `8ea680ed…`, same
    predictions, decks and sources.
- Tests: from the archive, `python3 -B -m unittest discover -s tests -p 'test_cell_char.py'`
  ran 18 tests, all OK. That includes the new `test_class_axes` (integer, list, widened ends,
  zero load). No test runs `plan` end to end with a list grid; the regeneration covers it.

**Classes (calibration-3/plan.json).**
- The tally has 2 `clkbuf_1`, 2 `clkbuf_16` and 122 `mux4_2` classes. The plan holds all four
  clock classes and the eight `mux4_2` classes with count ≥ 100. The 114 excluded classes in
  `grid-3.json` are exactly the `mux4_2` classes with count < 100, and the same 114 in all three
  grid files.
- The eight are `S0` or `S1` rise or fall with A0–A3 low. Counts 637–2820.
- The 114: at most 68 events and 0.678 pC each, 6.547 pC together (6.745 pC in absolute value).
- Order follows the plan rule (cell, then charge): 0 `clkbuf_1` fall, 1 rise; 2 `clkbuf_16`
  fall, 3 rise; 4–11 `mux4_2` by charge. So `--extra 2,3` is the two `clkbuf_16` classes.
- Tally and sources hashes in all three plans match `T5/tally.json` and `sources.json`. Each
  plan's grid equals its grid file.
- Axes recompute from the tally ranges with my own widen-by-1.1 rule (relative error ≤ 4e-15):
  - clock classes: 17 × 1, load 0, even slews (`clkbuf_1` 34–55 and 43–75 ps; `clkbuf_16`
    63–118 and 94–192 ps);
  - `mux4_2`: 33 even slews (98–787 ps) × 3 loads spaced by ratio (1.78–82.5 fF);
  - jobs per class n × m plus corners: 19 and 103; 900 in all.
- Every `mux4_2` event in step 6's five block-6 edge decks (62 events: 10, 28 and 24 in three
  rising edges) falls in a tabled class (5, 6, 8, 9 or 10), inside its table's slew and load
  range. The design's "they include every `mux4_2` class in step 6's edges" holds.
- The tally's clock-cell classes all have load [0, 0], as the design says.

**Builds.**
- build-3: passes `build_passed`. Invalid 0; precision 9.27e-05 over 40 corner pairs; storage
  0.0325 over 860 curves; density worst 0.562 over 820 points; failures 0; unresolved timing 0;
  12 of 12 classes complete. The design's "0.0001, 0.032, 0.56, 900 simulations" is right.
- All 900 `status.json`: return code 0, a trace, no timeout. Longest deck 127 s against the
  900 s timeout.
- From the raw traces, using the archived code, I recomputed the worst density point of every
  class, the worst precision pair (`c02-s16-l0-L1`) and the worst storage curve (`c01-s0-l0-L0`).
  All equal the report exactly. All 43 traces read validate, and their binned curves equal
  `tables.bin` bit for bit.
- A full `build` of calibration-3 from the archived code, into a temporary folder, reproduced
  `build-report.json`, `tables.json` and `tables.bin` byte for byte (`cmp`). Build-3 is exactly
  what the committed code makes from these 900 traces.
- Attempt 1 (5 × 5): fails only density. 70 failures, all eight `mux4_2` classes, slew indices
  1–2, worst 2.154. Attempt 2 (9 × 9): 63 failures in six `mux4_2` classes, slew index 1–2,
  worst 1.551. Clock classes pass in both (worst 0.131). Precision and storage pass in both.
- Charges per event, build-3 against the tally (rough): `clkbuf_1` 4.23–4.28 / 1.08–1.14 fC
  (rough 6.14 / 2.35); `clkbuf_16` 40.1–40.3 / 34.4–34.6 fC (rough 49.3 / 42.0); `mux4_2`
  falling 3.44–4.82 fC (rough 5.6 and 10.4); rising −0.905 to −0.128 fC (rough −0.49 to +0.74).
- Timeline: grid 11:10:09, attempt 1 plan 11:10:27, build 11:27:56; `grid-2.json` 11:28:20,
  build-2 12:40:36; commit `a808a0521` 12:42:58, `grid-3.json` 12:43:05, calibration-3 plan
  12:43:07; simulate done 13:40:26, build-3 13:43:26; commits `ae6b58078` 13:43:45 and
  `34a894ec4` 13:43:59; contract 13:44:05 (local time). No reference exists.

**Contract.**
- sha256 `b8c165cf…`. Seed 2026111202, extra classes [2, 3], tool commit `34a894ec4…` in full.
- 28 points: four each for classes 2 and 3, two for each other class. 56 decks, named h00–h27,
  L0 and L1.
- Every point is inside its grid and at least 0.25 of the local step from grid values. The
  smallest margin is 0.2507, at h25's load, measured in log space (the `mux4_2` load axes are
  spaced by ratio; I checked the ratios are constant). Slew axes are even. Clock loads are
  exactly 0.
- All 28 prediction hashes match. Each prediction equals `table.blend` of build-3 bit for bit,
  and my own bilinear blend agrees exactly. Charges and peaks are in line with the build.
- Plan, build report, `tables.json` and `tables.bin` hashes match calibration-3 and build-3.
  Deck rules, window, bin and source hashes equal the plan's. Staged sources match.
- Format, design path, limits, rules, deck rules, window and bin are equal to follow-up 1's
  contract, key for key. `HELD_OUT_MARGIN` 0.25 and two/four points per class are unchanged.
- `ngspice` equals `calibration-3/ngspice.json`, follow-up 2's other attempts and follow-up 1's
  (ngspice-47, `5845b18c…`). The binary on PATH today hashes to `5845b18c…`. I did not run it,
  so I did not re-read its version string.
- Decks: one ramp of slew / 0.6 centred on 19 ns, starting from the class's before-state (e.g.
  h12: S0 from 1.8 V, A0–A3 and S1 at 0). `mux4_2` decks have `C_LOAD_X`; clock decks have no
  load capacitor. L1 differs from L0 only in the step (0.125 against 0.25 ps).

**Regeneration.**
- From a `git archive` of `34a894ec4` (tools, tests, `fixtures/cell-char` and the pinned
  sources), `plan` with `T5/tally.json`, `sources.json`, the three cells and `grid-3.json`
  rebuilt calibration-3 exactly: `plan.json`, 900 decks, staged sources (`diff -r`, run files
  excluded).
- `freeze` from the same archive with calibration-3, build-3, `--seed 2026111202`,
  `--extra 2,3` and `--commit 34a894ec4…` rebuilt `held-out-1` exactly: contract (same sha256),
  28 predictions, 56 decks and staged sources (`diff -r` clean).

**Netlists.**
- `clkbuf_1`, `mux4_2` and `clkbuf_16` hash to `80812164…`, `50e6740d…` and `9b06a425…`, as in
  `sources.json`. The files are tracked.
- I fetched all three from the upstream raw URLs at `cda3df2a` (`clkbuf_16` has no URL in
  `sources.json`; I used the same path pattern). Their sha256 matches. As a control, `inv_16`
  matches too.
- Ports: `A VGND VNB VPB VPWR X` for the buffers, `A0 A1 A2 A3 S0 S1 VGND VNB VPB VPWR X` for
  `mux4_2`. Devices are only `nfet_01v8` and `pfet_01v8_hvt` (4, 28 and 40), so the two pinned
  models suffice.

**No run files.**
- `held-out-1` holds only `contract.json`, `jobs/`, `predictions/` and `sources/`. Each of the
  56 job folders holds only `deck.cir`. There is no `status.json`, `run.log`, `trace.raw`,
  `run-started.json`, `run.json`, `ngspice.json` or `check-report.json`.
- Nothing under `followup-2/` is newer than the contract. It is follow-up 2's only frozen folder.
- W's tracked tree is clean at `34a894ec4`. Its untracked files are outside `tools/` and
  `tests/` and do not affect `tool_identity`.

**Not verified.**
- That the seed was chosen before any draw was seen. Only one frozen folder exists, and the
  contract came 6 s after the last commit; deleted earlier draws would leave no trace.
- The "0.1 mV" claim (step 6's; skipped as asked).

## Hash anchors for followup-2/held-out-1 at review time

Run from inside `held-out-1/`:

- `contract.json`: `b8c165cff15eadf8889139527369f55c7db01cbde18c9fb75e8d4c5f78a02d6a`
- decks (`ls jobs | sort`, each as `jobs/<name>/deck.cir` through `shasum -a 256`, then hashed):
  `19efbb7a46f6c598cffd22083a53ea5ccaa3939f3c1fd86e5299bdd44c36412b`
- staged sources (`find sources -type f | sort | xargs shasum -a 256 | shasum -a 256`):
  `192e0dce5952b343fe464e59385c310253ba17c0e0c1c076887f141268b16883`
- predictions (`shasum -a 256 predictions/hNN.bin` for h00–h27, then hashed):
  `fd95c10960c6f889f0a601a2c7a19f4dc73ceb2050a1a21ca2ae69f7273c1103`
