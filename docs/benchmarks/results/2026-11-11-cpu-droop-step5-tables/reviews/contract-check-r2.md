# Step 5 held-out contract check, r2 (November 11, 2026)

Re-check of the r1 fixes in `0754e4d2a` (on `867583fe8`) and of the new frozen folder
`held-out-2` (contract sha256 `ccd7ba8a…2972`). Nothing was edited, staged or committed in the
repository; no ngspice run touched a held-out deck; nothing was written in `held-out-1/` or
`held-out-2/`.

## Verdict

Ready to ask the user to approve the held-out-2 run. Every r1 finding is fixed, and held-out-2
matches the design. What is left is three small P3 hardening points (below). None changes the
contract or the frozen data. They can be made before the run without refreezing, as long as
`freeze`, `draw`, `deck.py`, `table.py` and the `signal.py` measures stay unchanged. If they are
made, the result should name the commit used for `simulate` and `check`.

## Findings

No P1 or P2.

**P3-a `tools/cell_char/run.py:198-200`: `simulate` checks the simulator only after the run.**
For a frozen folder it writes `ngspice.json` from whatever `ngspice` is on PATH and runs. `check`
(`run.py:437`) refuses a mismatch only after the single run has been spent. Today's identity
matches the contract (binary sha256 `5845b18c…` and version), so the risk is low here.
Smallest fix: when `contract.json` exists, compare `ngspice_identity()` with
`contract['ngspice']` before writing anything, and refuse if they differ.

**P3-b `run.py:194` and `run.py:434-438`: the guards leave two gaps.**
- The no-resume guard looks only for `status.json`. Suppose a run is killed before any deck
  finishes. It leaves `ngspice.json` and some `run.log` files, but no `status.json`. A second
  invocation then passes the guard. `ThreadPoolExecutor` still runs every deck without a
  `run.log`, and only the in-flight ones raise. No `run.json` is written. `check` does not require
  `run.json`, so the report would not show that two invocations happened.
- `check` hashes the decks but not the staged `sources/` files the decks include.

Smallest fix:
- In `simulate`, refuse a frozen folder if `ngspice.json` exists or any job folder holds more
  than `deck.cir`.
- In `check`, hash `sources/<stage>` against `contract['source_files_sha256']` (all keys except
  `liberty`).
- In `check`, require `run.json` with `decks == len(contract['jobs'])`, or copy it into the
  report.

All 15 staged sources match today.

**P3-c `tests/test_cell_char.py:200`: three new rules are untested.**
- The quiet-prediction timing rule (`signal.py:171`).
- The ngspice-mismatch refusal (`run.py:437`).
- Writing `run.json`.

I traced all three by hand and found no error. Smallest fix: one assert that `compare(flat,
active_reference)['ratios']['timing']` is `inf`, and one that a different `ngspice.json` raises
`SystemExit`.

Notes, no change needed:
- `experiments/align-attempt1.txt` does not record its arguments. I reproduced its `buf_4` line
  exactly (plain 22.16, aligned 147.82, storage 0.014). That used calibration attempt 1 and
  0.25 ps bins.
- The strict-settings decks use the accepted `clkbuf_16` values for `vntol` (1.25e-7) and
  `trtol` (0.5), with bypass off. They keep `chgtol` 4e-22, which is 100× tighter than the
  accepted 4e-20, so the claim holds.
- For the result: the "before" quiet check uses [-3, -2] ns, but the initial level uses
  [-2, -1] ns (r1). The design note does not say this yet.
- At 13:29, during this review, uncommitted edits appeared in `src/char_tables.rs` and
  `src/bin/cpu_droop.rs` in the worktree. They came from another session, after `0754e4d2a`, and
  I did not review them. They do not touch `tools/`, `tests/` or `docs/`, which still equal
  `0754e4d2a`. Held-out-2's predictions come from Python and are frozen, so these edits do not
  affect the held-out judge. They do change the Rust blend. r1 said it matched Python, so recheck
  that before estimate 2. Run the held-out simulation from a clean tree at a named commit.

## Each r1 fix

- **P2-1: fixed.**
  - `run.py:340` now passes `atol=0.0`. All 32 `dfrtp_1` load axes are now detected as
    ratio-spaced, and all 48 slew axes as even.
  - The new test (`test_cell_char.py:184`) fails when `atol` is put back to the default, so it
    guards the bug.
  - The smallest margin is 0.2516 of the local step, in each axis's own spacing. It is on an
    even slew axis.
  - `dfrtp_1` load intervals, lightest to heaviest: 8, 8, 7 and 9 of 32. The claim of 8 in the
    lightest interval is right.
- **P3-1: fixed, with the gaps in P3-a and P3-b.**
  - `freeze` records each deck's sha256 (`run.py:400`).
  - `check` refuses a changed deck or a different `ngspice.json`.
  - `simulate` refuses a frozen folder that has any `status.json`, and writes `run.json`.
- **P3-2: fixed.**
  - `test_check_outcomes` covers pass, fail and invalid (levels disagree), FAIL over INVALID, a
    changed deck refused, and no resume.
  - 13 tests pass.
- **P3-3: fixed.**
  - It matches `proposed_acceptance.rs:699`: the prediction's activity against its own baseline,
    ≤ 0.02 fC → mismatch.
  - It has no effect on held-out-2. The smallest prediction activity is 0.915 fC (class 17).
- **P3-4: fixed.**
  - Design note line 118 says "worst 0.96%". Recomputed: p3 differs by 0.95% of the accepted
    charge, or 0.96% of the tool's.
  - The strict-settings traces reproduce `results.txt`: 0.0495 and 0.040 nA in every setting, and
    charge 295.83360 vs 295.83364 fC and 46.06262 vs 46.06263 fC. That supports "same 0.05 nA and
    same charge to 0.0001 fC".
  - The align record supports "22 to 148" and "helped little". It is mixed across the other
    classes: better on 6, 7, 13, 18, 23 and 24, worse on 0, 1 and 19.
- **P3-5 and r1 caveats: stated** at design note lines 143-158:
  - solver tolerances not varied;
  - the window (the accepted decks confirm −8 to +16 ns: origin 19 ns, stop 35 ns);
  - what "quiescent" means;
  - held-out-1 superseded;
  - what the held-out check cannot catch.
- **Scope of `0754e4d2a`:** four files (`run.py`, `signal.py`, the tests and the design note). Every
  hunk belongs to one of the fixes above. Nothing else changed.

## What I verified on held-out-2

- **Regeneration.** `freeze` from a `git archive` of `0754e4d2a` regenerates the whole folder,
  byte for byte (`diff -r` clean). It used calibration-3, build-3, `fixtures/cell-char/sources.json`
  (sha256 matches the plan), seed 20261111 and extra classes 6,7,8,9. That covers the contract
  (same sha256), the 48 predictions, the 96 decks and the staged sources.
- **Points.** There are 48 points: 2 per class, and 4 for classes 6-9. Those are the four
  `dfrtp_1` CLK classes where Q does not change. All points lie strictly inside their grids. The
  16 single-value load axes sit exactly on their one value.
- **Predictions.** All 48 prediction hashes match. Each prediction equals `table.blend` of
  build-3's tables bit for bit. My own bilinear blend agrees to 3.6e-16 relative.
- **Decks.** The 96 deck hashes in the contract match the files. Each job folder holds only
  `deck.cir`.
- **Inputs.** The hashes of `plan.json`, `build-report.json`, `tables.json` and `tables.bin` match
  calibration-3/build-3. The source hashes, deck rules, window and bin match the plan.
- **Simulator and commit.** `ngspice` equals `calibration-3/ngspice.json` and today's identity.
  `tool_commit` is the full `0754e4d2a…`. The contract was written at 12:56:44, 12 s after the
  commit.
- **No run files.** held-out-2 has no `trace.raw`, `status.json`, `run.log`, `run.json`,
  `ngspice.json` or `check-report.json`.
- **held-out-1.** It still matches all four r1 anchors, and no run files are in it.
- **Checks run.** `python3 -B -m unittest discover -s tests -p 'test_cell_char.py'`: 13 passed. My
  scripts were read-only, run with `python3 -I -B` from my scratch folder. No `__pycache__` was
  left in the repository.
