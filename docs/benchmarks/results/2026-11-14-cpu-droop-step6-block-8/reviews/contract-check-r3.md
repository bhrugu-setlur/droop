# Step 6 redo (`block-8`): independent contract check, round r3

Checked: contract `T6/block-8/contract.json`, sha256
`03a9ca2455f9580272bb6681f2d5721d91e694a3bb815289d10adb3a38719dca`; tool commit
`6a8d012e237622fce53b070ab633e0b1eaf0fe82` (branch `cpu-droop-step5b`); frozen edge
`edge-0230-fall`; calibration edge `edge-0355-rise`. I read W/AGENTS.md, round r2's report, the
diff from `8da6ab338` to `6a8d012e2`, the design note, the block-7 result and the diagnostics.

T6 = `target/cpu-droop-step6-20261112` in the `cell-current-inputs` checkout,
W = the `cpu-droop` worktree. Nothing in W, `T6/block-7` or `T6/block-8` was written, moved or
deleted. W is still at `6a8d012e2` with clean tracked files and no `__pycache__`. No frozen deck
was run. The only falling-edge ngspice runs were two copies ending at 9.9 ns that saved only the
time vector. Nothing from the falling edge was compared with Droop, and the Droop solver was not
run. All my work is in this folder.

## Verdict

**Ready to ask the user for approval.** I found no P1 or P2 problem. The redo changes exactly one
deck line. The contract regenerates byte for byte. The predictions are run 1's fingerprinted files
and a fresh solve reproduces them. The calibration numbers in the brief are right. `run` and
`check` work for a one-edge contract with the extra files present. The iteration-limit change does
not loosen any acceptance test. The P3 notes below correct some wording about why run 1 was slow
and list what the write-up must say. None of them needs a refreeze.

The main new fact: the iteration limit explains all of run 1's slowness. The machine load was not
a material cause (P3-1).

## Findings

### P1

None.

### P2

None.

### P3 (wording, reporting and operation; no refreeze)

**P3-1. The slowness was the iteration limit, not the shared machine.** The design note lists "the
shared machine" as the second of "two things" that made run 1 slow. Its evidence is the
calibration level 0: 1.2 CPU hours on November 12, and 72 seconds on November 14 with the same
6,556 steps. Load stretches wall time, not CPU time by a factor of about 60, and this ngspice does
not link OpenMP, so threads cannot inflate CPU time either (`otool -L`). I ran copies of the
calibration level-0 deck with `itl4=100` and `itl4=10000`:

| itl4 | accepted | rejected | total Newton iterations | analysis time | trace |
| --- | --- | --- | --- | --- | --- |
| 100 | 6,556 | 665 | 17,507 | 45 s | identical to block-6 and block-8 |
| 10,000 | 6,556 | 665 | 37,307 | 99 s | identical |

The iteration counts differ by exactly 2 × 9,900. So two solves never converge at any limit; each
one runs to the limit, fails, and the step is cut the same way. At 1,000,000 each costs about
2 million iterations at 2 to 2.7 ms, or 4,000 to 5,500 CPU seconds. The November 12 log shows
4,139 user seconds.

Run 1's falling level 1 used 43.9 CPU hours in 51.9 elapsed hours (`stop.json`), so load cost it
at most about 15%. A falling level-1 copy to 9.9 ns gave the same 6,635 time points at
`itl4=100` and `itl4=1000`, and used 76 against 178 CPU seconds. That is roughly 40 to 55
never-converging solves before 9.9 ns. At a million iterations each, that is roughly 25 to 30 CPU hours,
which matches run 1's crawl. The block-7 `result.md` hedges correctly ("may have added to it").
In step 6's result, correct the design note's second bullet: the limit alone explains it.

**P3-2. "Does not change which steps are accepted" is too strong.** Accurate version: every
accepted step passes the same Newton tolerances and the same truncation-error test (ngspice
`dctran.c`: a step is kept only if the solve converges and the error estimate allows at least 0.9
of the step). The limit changes the step sequence only where a solve would have converged after
101 to 1,000,000 iterations. That happens:

- Calibration level 0: no (identical trace).
- Falling level 1 before 9.9 ns: no (100 vs 1,000 give identical time points).
- Calibration level 1: yes. It took 14,082 vs 14,086 steps, first different at 4.81 ns. Node
  voltages differ by at most 0.34 µV in the window and 1.57 µV anywhere from 0 to 20 ns.

The design note's "It does not change what is accepted" should read "it does not change the
acceptance tests".

**P3-3. Two diagnostic statements are inaccurate.**

- The note and `result.md` say that before 4.95 ns the falling and rising decks differ only in
  the ten clock buffers' inputs. In fact 18 sources differ from 0 ns: the ten clock-buffer inputs
  and the S0/S1 select lines of four `mux4_2` cells (`u3`, `u6`, `u8`, `u12`), held at opposite
  static levels. This holds against both `edge-0355-rise` and `edge-0159-rise`. Flip-flop clock
  preparation differs from 4.95 ns.
- `result.md` says "the rising copy passed 3.7 ns within 25 seconds". It omits that the same copy
  (`edge-0159-rise` level 1, `itl4=1000000`) then made no progress past 3.77 ns for 145 s until
  it was stopped (`diag/rise/L1/progress.txt`: 59.1 s at 3.767 ns, stopped at 203.8 s). So the
  rising deck stalls too. The falling deck is not uniquely broken; it just has more
  never-converging solves.

Neither point changes the fix. Correct both in step 6's result.

**P3-4. Abort risk is small and fails safe. Tell the user.** After a failed solve, ngspice backs
up, cuts the step by 8 and drops to first order. It stops with "Timestep too small" only when the
step reaches its minimum twice (`dctran.c`). The minimum is 1e-11 of the step bound (`traninit.c`):
5e-23 s at level 0 and 2.5e-23 s at level 1. That takes about 12 back-to-back failures at one time
point. For solves that never converge, 100 and 1,000,000 fail and cut identically, so 100 adds no
risk there. It only cuts earlier where a solve would have converged slowly, and a smaller step
makes the retry easier. ngspice's default `itl4` is 10, so 100 is ten times the default. The
falling level-1 copy at 100 went through 9.9 ns with 662 rejected steps and no warnings. If it does
abort, the exit code or the short trace makes the edge INVALID (my fake runs below). It cannot
produce a wrong PASS or FAIL. The user should know that INVALID again would need a new decision
before a third attempt (the design note says so).

There is no directional bias. Smaller steps after a cut can only be more accurate, and the
level-1 against level-0 rule still guards the reference.

**P3-5. The write-up must say these things.**

- The redo's `check-report.json` must name contract `03a9ca24…`. Neither `run` nor `check`
  compares `contract.json` with an approved hash (r2 P3-4, still true).
- Decide now how the run-1 against redo level-0 diagnostic is reported (for example
  `compare_traces` ratios and largest voltage difference), and state that it cannot change the
  outcome. Run 1's trace used `itl4=1000000`, so any difference measures the limit change on the
  falling edge.
- Run 1's rising pass, the repeat check, used the old decks. The calibration shows the limit
  change moves nothing the limits can see (above).
- Confirm both redo traces are finite (r2 P3-2: a NaN on a non-worst node would pass unnoticed).
- STATUS.md still says "Next: step 6". Update it only after `check`. A commit before or during the
  run moves HEAD, and `run` or `check` then refuses.

**P3-6. Operation.** Keep W at `6a8d012e2` with clean tracked files until `check` writes its
report. Untracked files are fine; W has three. Launch detached. Expect minutes, not hours: the
calibration levels took 72 and 118 s, and the falling level-1 copy took 76 CPU seconds to 9.9 ns.
If it runs for hours, something else is wrong. Two ngspice processes start together, within the
shared-Mac limit. Free disk is 159 GB; the run needs about 20 MB. Swap is nearly full
(17.1 of 18.4 GB), but each ngspice uses about 240 MB.

## What I verified

1. **Frozen folder against run 1** (byte comparisons and sha256).
   - Identical: `grid.sp`, `grid-cut.sp`, `nodes.json`, all 11 staged sources, and both edges'
     `droop-events.json`, `expected-outputs.json` and `droop.json`.
   - Each of the four decks differs from block-7's in one line only: `.option itl4=1000000` →
     `.option itl4=100`.
   - `block.json` differs only in `edges`, which keeps two of the five entries unchanged.
   - `droop-events-all.json` (not in the contract) keeps two of the five windows, unchanged, with
     identical header keys and capacitances.
   - Block-6's calibration decks equal block-7's, so "same decks apart from the limit" holds back
     to the calibration.
   - The tools in `d62e0da33` (prepare) and `6a8d012e2` (freeze) are identical; only the design
     note changed.
2. **Contract.**
   - sha256 `03a9ca24…` matches.
   - Against run 1's `84b667fa…`, only `tool_commit`, `edges`, `rules` (the coverage wording) and
     the `block.json` and falling-deck hashes changed. The 17 common hashes are identical, and
     `design`, levels, limits, solver hash and ngspice are unchanged.
   - The tool's own `frozen_problems` on the real folder returns nothing. The file list equals
     `contract_files()`. Both frozen folders hold only `deck.cir`.
   - Current ngspice (`/opt/homebrew/Cellar/ngspice/47`, sha256 `5845b18c…`) equals the contract.
     The solver `19bd67f2…` equals `T6/cpu_droop-step6` and `W/target/release/cpu_droop`.
   - Levels and limits equal `BLOCK_LEVELS` and `DESIGN_LIMITS`. The rules text matches the code
     (`trace_problems`, `output_problems`, the 0.1 precision rule, outcome logic).
   - Order of writing: commit `6a8d012e2` at 20:05:10, then `ngspice.json` (20:05:11), then
     `contract.json` (20:05:17).
   - `freeze` from a clean clone at `6a8d012e2`, on a copy of block-8 without its contract and with
     the brief's arguments, wrote a contract identical byte for byte.
3. **Predictions.**
   - Both `droop.json` files equal block-7's, written November 12 at 14:38. That is before run 1
     started (15:48 local) and before any falling-edge ngspice output existed. The only falling
     ngspice output anywhere in T6 is run 1's level-0 trace.
   - The November 14 reruns have identical `traces_v` (57 nodes × 10,001 samples).
   - The reruns differ only in timing fields and in `node_max_droop_v`, by up to 0.033 mV, always
     higher in run 1's file. That field is the maximum over all windows solved together (five in
     run 1, two now; I recomputed both exactly). `check` does not use it.
   - Droop's falling peak is sharp: 2.2174 mV at 1,006 ps, within 1% for only 3 ps, with no rival
     local maximum. The peak-time rule is not fragile on Droop's side.
4. **Calibration with the new decks** (recomputed from the raws).
   - Level 0: 6,556 steps, every vector identical to block-6's (difference 0.0).
   - Level 1: 14,082 against 14,086 steps, at most 0.34 µV on the comparison grid.
   - Droop against new level 0: block dip 0.0843, node 0.1242, peak time 0.0, same worst node,
     6.7934 against 6.8507 mV. Level 1 against level 0: 0.0009, 0.0062, 0.02.
   - Both traces cover 0 to 20 ns, are finite, and every cell output is at its expected level.
   - `block-8/edge-0355-rise/comparison.json` equals my recomputation and run 1's calibration
     ratios.
5. **ngspice semantics**, from the ngspice source (`dctran.c`, `traninit.c`) and the runs in P3-1
   and P3-2. `itl4` is the per-time-point limit passed to the Newton solve. A failure backs up,
   cuts the step by 8 and sets order 1. Acceptance needs convergence and the truncation-error
   test. The abort happens only at the minimum step, twice.
6. **One-edge `run` and `check`**, run for real from a clean clone at `6a8d012e2` with a fake
   ngspice, on copies of block-8 that keep every extra file (`droop-rerun-*.json`,
   `droop-all.*`, `droop-events-all.json`, the calibration's raws, logs and `progress.txt`):
   - Matching reference: PASS.
   - Exit code 0 but traces ending at 15 ns: INVALID, with the coverage reason.
   - Exit code 1: INVALID.
   - The real contract with a different ngspice on PATH: `run` refused before writing
     `run-started.json`.

   `run` checks only the frozen edge's folders and `check` hashes only contract files, so the
   calibration outputs and extra files cannot make either refuse.
7. **Unit tests.** The 18 tests in `tests/test_cpu_droop_tools.py`, including the new
   `test_block_deck_settings`, pass at `6a8d012e2`.
8. **Measurement order.** The sequence was:
   - the user asked for the stop;
   - `check` ran from the clean tree at `8da6ab338` (INVALID; the falling edge compared nothing,
     with `precision_ratios` and `droop_vs_ngspice` both null);
   - diagnostics on copies only;
   - evidence commit, then the tool change;
   - `prepare`, Droop rerun, calibration (rising, diagnostic);
   - design note commit, then freeze.

   That order is sound. The diagnostic decks end at 6 or 9.9 ns and run `rusage all` instead of
   `write`, so they saved no voltages. The limit was chosen from run time, not from any falling
   result. Predictions, limits and levels are unchanged, and no falling comparison has ever been
   made. So rerunning the INVALID edge is not "retry until pass", provided the user approves and
   the result reports run 1.
9. **What I could not verify.** I cannot prove from the files that nobody looked at the voltages
   in run 1's falling level-0 trace. That rests on the brief and `result.md`. File access times on
   this disk do not follow a simple rule, so they cannot settle it. Even if someone had looked,
   the frozen predictions and limits predate it, so the risk is to transparency, not to the test.

## Files here

- `calib.py`: calibration recomputation.
- `itl/`: calibration level-0 copies at 100 and 10,000.
- `fallpre/`: falling level-1 copies to 9.9 ns, time vector only.
- `repo/`: a shared, sparse clone at `6a8d012e2`.
- `refreeze/`: the regenerated contract.
- `fakebin/` and `fake-*/`: the plumbing tests.

## Simple Explanation

The first run's careful simulation crawled because of one setting. It let the simulator try up to
a million times to solve a hard moment before taking a smaller step. Some moments never solve at
that step size, so each one wasted about half an hour before the simulator gave up and took the
smaller step it would have taken anyway. With the limit at 100 it gives up after a fraction of a
second and lands on the same steps. On the trial edge the result is identical, and where it
differs at all it is by less than a millionth of a volt. Nothing else in the frozen redo changed:
same parts, grid, inputs, limits and Droop predictions, all fixed before any falling-edge answer
existed. The redo is ready for the user's approval. A few explanations in the notes should be
corrected in the final write-up, but none of them affects the test.
