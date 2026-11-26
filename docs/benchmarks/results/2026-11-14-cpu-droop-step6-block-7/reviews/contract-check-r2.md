# Step 6 block comparison: independent contract re-check, round r2

Checked: tool commit `8da6ab338f6f52d0e02739cd8cec2f1240549cd6` (branch `cpu-droop-step5b`), contract
`T6/block-7/contract.json` sha256 `84b667fa6ec064d2e2ec4e194833a7b0f52d7b9e621b3c0cf06dd00935ded683`,
frozen edges `edge-0230-fall` and `edge-0159-rise`, calibration edge `edge-0355-rise`, design
`W/docs/development/cpu-droop-step6-design.md` at that commit. Round r1's report was read in full.

Nothing was run in ngspice. `run`, `check`, `compare`, `freeze` and the solver were not run on T6.
Nothing in W or T6 was written, moved or deleted (W's HEAD and tracked files are unchanged, and no
`__pycache__` was created). All work is in this folder: `src/` is a `git archive` of 8da6ab338,
`repo/` a throwaway git repo of the same tools (so the commit and dirty-tree checks run for real),
`fakebin/ngspice` a fake simulator, `regen/` and `refreeze/` the regenerated block and contract.

## Verdict

**Ready to run.** I found no P1 or P2 problem. Both r1 findings that needed code (P2-1, P2-2) are
fixed and behave correctly in my own fake-simulator tests. r1's P1 is resolved by the user's choice
and the design note now states it plainly. The frozen folder and contract regenerate byte for byte
from the tool commit. The P3 notes below are for the run's operation and the result write-up; none
needs a refreeze.

## Findings

### P1

None.

### P2

None.

### P3 (operate and report; no refreeze)

**P3-1. Keep the tool tree fixed from run start until `check` finishes.** `run` and `check` both
refuse unless W's HEAD is exactly 8da6ab338 and tracked files are clean (`step6_block.py:500`,
`cell_char/run.py:180`). While I worked, a new untracked folder
`docs/benchmarks/results/2026-11-12-cpu-droop-step5-followup-2/` appeared in W. Untracked files are
allowed. But committing it (or editing STATUS.md) before `run`, or during the day-long run, makes
`run` or `check` refuse (my case X). That is safe, not misleading. To avoid it, either run and check
from a separate clean worktree at 8da6ab338, or commit nothing on W until `check` has written its
report. Also launch `run` detached (nohup plus caffeinate). If the parent process dies, `run.json` is
never written and the run cannot be resumed (r1's note still applies).

**P3-2. A NaN in a non-worst node's trace would go unnoticed.** `compare_traces` uses `np.max` and
Python `max` (`step6_block.py:386`, `:398`). A NaN peak on a node that is not the worst is skipped by
`max`. My fake case J (NaN on the smaller node near its peak, both levels, exit 0, full trace) gave
PASS. Real ngspice aborts on non-convergence instead of writing NaN, and an abort is now caught by the
exit-code and coverage checks, so this is hardening only. In the result, confirm that both traces of
each edge are finite (one line of numpy).

**P3-3. A trace with no `time` vector crashes `check`.** `trace_problems` reads `['time']`
(`step6_block.py:512`). My case K raised `KeyError` instead of writing INVALID. It cannot give a wrong
verdict, and ngspice writes a `time` vector for any transient plot. If it ever happens, record the edge
as invalid by hand.

**P3-4. Wording.**
- The frozen rules text (`step6_block.py:486`, in the contract) says "invalid if ngspice fails". It
  does not name the trace-coverage rule, which the code and design note (line 102) do. Read "fails"
  as including a trace that does not reach 20 ns, and say so in the result.
- The design note (line 105) says "the run and the check refuse ... another ngspice". Only `run`
  checks ngspice (`step6_block.py:533`). `check` has nothing to compare it with. This is fine, but the
  sentence overstates `check`.
- Neither `run` nor `check` compares `contract.json` itself with the approved hash. `check-report.json`
  records `contract_sha256` (`step6_block.py:604`); `run-started.json` does not. In my case f, editing
  the contract's limits changed the outcome and the report's hash. The result must confirm the
  report's `contract_sha256` is `84b667fa…`.

**P3-5. What a PASS would mean.** As the design note says (lines 33–40), only `edge-0230-fall` is new
evidence. `edge-0159-rise`'s 42 non-mux events are identical to the calibration edge's. Its 28
`mux4_2` events change any node's predicted peak by at most 0.022 mV, below what the limits can see.
Report "1 new edge passed, plus a repeat check" and not "2 of 2" without that context. r1's other P3
notes (block scope, capacitance stand-in, prediction provenance, solver binary, ngspice install files)
still belong in the result.

**P3-6. Cost.** "About 14 CPU hours" is a floor. The calibration edge took 1.15 + 5.9 CPU hours; the
rising frozen edge has 70 input changes against 42. At check time the load average was 15 to 46 and
swap was 17.3 of 18.4 GB used, with a long solve running. Four ngspice processes start at once.

## What I verified

1. **r1's findings.**
   - P1-1: resolved by the user's choice (falling edge plus `edge-0159-rise`). The design note states
     that only the falling edge is new evidence. I re-derived it: on `edge-0159-rise` the 42 non-mux
     events equal `edge-0355-rise`'s exactly (as a multiset of node, time, kind, class, slew, load,
     cell). There are 28 `mux4_2` events. The largest per-node peak change in Droop's prediction is
     0.0222 mV. The falling edge has the same 42 nodes and cells with different classes.
   - P2-1: fixed. `check` reads `run.json` return codes and rejects a non-zero or missing code, a
     missing trace, and a trace not covering 0 to 20 ns (`step6_block.py:505-515`, `:584`).
   - P2-2: fixed. `run` and `check` refuse a changed fingerprinted file, another commit and a dirty
     tree. `check` takes limits from `contract['limits']` (`:578`). `run` checks that each frozen
     L0/L1 folder holds only `deck.cir` before it writes `run-started.json`. r1's "check module limits
     equal the contract's" became "use the contract's limits"; with the commit pinned, both are fixed.
2. **Unit tests.** The 8 step 6 tests (`BlockTests`, `GridReductionTests`, `BlockOutputTests`) pass
   from the archive of 8da6ab338.
3. **Fake-simulator tests** (real `run` and `check` from 8da6ab338 in a temp git repo, real
   `tool_identity`, fake ngspice on PATH):
   - Matching reference: PASS. `run.json` keys are `edge/L0` and `edge/L1`, which match `check`'s
     lookup.
   - INVALID for: L0 exit code 1 with a full trace; L1 killed by SIGKILL (code -9); L1 code missing
     from `run.json`; both levels stopping at 13 ns with exit 0; L1 ending 1 ps early; L0 starting at
     1 ns; no trace with exit 0.
   - A trace with a 0.3 ns gap over the peak was INVALID (levels differ: ratio 3.37). A gap away from
     the peak would not be seen, but one ngspice transient cannot produce a gap.
   - `run` refused, without writing `run-started.json`: a leftover `run.log` in L1; a leftover
     `trace.raw` in L0; a changed deck; a changed staged model; a different ngspice (contract hash, or
     the binary itself changed); a dirty tracked file; HEAD moved to another commit.
   - `check` refused: `droop.json` changed after the run; a tracked file dirtied after the run; HEAD
     moved during the run.
   - A second start was refused. An untracked file alone was allowed.
   - FAIL through the full path: block dip 12% low (ratio 1.2); Droop's worst at another node with
     ngspice's worst 20% low (2.0); small node 0.25 mV off (1.25); peak 60 ps late (1.2). 8% low gave
     PASS (0.8).
4. **A valid reference stays valid.** I ran the new `check` on copies of the calibration edge's real
   ngspice traces (block-6 L0 and L1, return codes 0). Both traces start at 0.0 and end
   3.3e-24 s short of 20 ns; the tolerance is 2e-17 s. Times are increasing, and the largest steps are
   5 ps and 2.5 ps. Outcome PASS. Ratios equal `block-7/edge-0355-rise/comparison.json` exactly: block
   dip 0.0843 (ngspice 6.7934 mV, Droop 6.8507 mV, same node, both at 831 ps), node 0.1242, waveform
   0.1065 mV. Level 1 against level 0: 0.0009, 0.0062, peak time 0.02. The calibration's real ngspice
   runs exited with 0 (`done.txt`).
5. **The frozen contract.**
   - All 25 fingerprinted files match: block, grid, grid-cut, nodes, 11 staged sources, and 5 files for
     each frozen edge. The file list equals `contract_files()`.
   - Against r1's contract (`294d1cd5…`), only `tool_commit` and `edges` changed. The 25 common hashes
     are identical; the 10 dropped entries are the two unused edges.
   - Frozen L0/L1 folders hold only `deck.cir`. There is no `run-started.json`, `run.json` or
     `check-report.json`. Nothing in T6 is newer than `contract.json`.
   - `tool_commit` is the full SHA of W's HEAD. Tracked files are clean.
   - Solver sha256 `19bd67f2…` equals `T6/cpu_droop-step6` and `W/target/release/cpu_droop`. The ngspice
     on PATH resolves to ngspice 47 with sha256 `5845b18c…`, equal to the contract and
     `block-7/ngspice.json`.
   - Limits 0.10, 0.10, 0.2 mV, 50 ps; levels reltol 1e-5 / 5 ps and 1e-6 / 2.5 ps. These equal the
     design note and `DESIGN_LIMITS`.
6. **Regeneration.**
   - I rebuilt the reduced events file (head keys, 13,999 node capacitances, the five windows) from
     `T6/events-2/events.json`. It is byte-identical to r1's copy (`67a7d810…`).
   - `prepare` from the archive of 8da6ab338 used the same Liberty file, `fixtures/cell-char/sources.json`,
     extract, step2 and edge list. All 35 output files equal block-7 byte for byte, and the printed
     summary equals `block-7.prepare.log`. All decks and expected outputs also equal block-6's.
   - `freeze` from the archive, run on a copy with block-7's two `droop.json` files and `ngspice.json`,
     wrote a contract byte-identical to `block-7/contract.json` (sha256 `84b667fa…`). The arguments
     were `--edges edge-0230-fall,edge-0159-rise --calibration edge-0355-rise --commit <full SHA>
     --solver-sha256 19bd67f2… --ngspice ngspice.json`.
7. **Predictions** (from the frozen `droop.json`): one window each, named for its edge, 57 nodes,
   10,001 samples. Falling edge: 2.2174 mV at `ITermNode_li1_96140_418880` at 1,006 ps; the next node
   is 1.5313 mV. Rising edge: 6.8507 mV at `ITermNode_li1_96140_424320` at 831 ps.
8. **Design note against the contract and code.** The edges, calibration edge, limits, levels,
   invalid rules and outcome rules match. The exceptions are the two wording points in P3-4. Follow-up
   2's held-out report (`T6/../cpu-droop-step5-20261111/followup-2/held-out-1/check-report.json`) says
   PASS, 28 of 28, worst ratio 0.2226. Its contract hash `b8c165cf…` matches its `contract.json`.
9. **New code.**
   - Refusals come before side effects. Only `ngspice --version` runs before `run-started.json` is
     written.
   - Each `run.log` is opened with `x`. All four processes start together, and each `wait` result is
     recorded.
   - `check` reads codes before reading any trace, so a killed run is not parsed.
   - `compare_traces` defaults to `DESIGN_LIMITS`, so `compare` behaves as before. Imports resolve
     (the unit tests and my scenarios ran them).

## Simple Explanation

The earlier checker found that the checking code would accept a simulation that crashed partway. It
also found that most of the chosen test edges repeated the trial edge. Both are now dealt with. The code
rejects crashed, cut-short or killed simulations, refuses to run with changed files or a different tool
version, and uses the frozen limits. Only two edges are frozen now, and the design note says plainly
that just the falling edge is new evidence. I rebuilt the frozen files and the contract from scratch,
and they came out identical. A real earlier simulation still passes the new checks. Nothing blocks the
run. Keep the code folder untouched until the check is done, run it detached, and describe the result
honestly as one new edge plus a repeat.
