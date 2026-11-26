# Step 6 block comparison: independent contract check, round r1

Checked: tool commit `cfac8bfcd` (branch `cpu-droop-step5b`, based on main `b51063681`), contract
`T6/block-7/contract.json` sha256 `294d1cd534d821d5f30feef37bb375ad9507e298734b7cdc09c408c6a070ebfa`,
design `W/docs/development/cpu-droop-step6-design.md` at that commit. Nothing was run in ngspice, and
the solver, `run`, `check`, `compare` and `freeze` were not run on T6. Nothing in W or T6 was changed.
All work is in this folder (`src/` is a `git archive` of `cfac8bfcd`, `scripts/` holds the checks,
`regen/` is the regenerated block, `fake/` holds the synthetic tool tests).

## Verdict

Not ready to ask the user to approve the run yet. The frozen files are sound: they regenerate byte for
byte, every hash matches, the predictions are consistent and no frozen edge has run. But `check` does
not enforce the contract's own rule that an edge is invalid when ngspice fails (P2-1). Also, three of the
four frozen edges replay the calibration edge's clock events exactly, and the only thing that differs
(the mux4_2 select events) is too small for the frozen limits to detect (P1). The user should decide
on that with the numbers before approving. Fixing P2-1 needs a code change and a refreeze. Nothing has
run, so a refreeze is allowed.

## Findings

### P1 (blocks the run as framed)

**P1-1. Three of the four frozen edges repeat the calibration edge. Their one new part cannot move the
gate.** The design (line 33) picks the rising edges for their "different `mux4_2` activity (28, 24 and
10 select changes)".
- On `edge-0159-rise`, `edge-0359-rise` and `edge-0027-rise`, the 42 non-mux events are identical to
  `edge-0355-rise`'s, with the same nodes, start times, slews, loads and classes. The ngspice decks
  differ only in the mux4_2 stimulus. Droop predicts the same worst dip on all four rising edges:
  6.8507 mV at `clkbuf_6_8_0_clk`'s node at 831 ps. The calibration's ngspice reference was seen, and
  it led to the follow-up 2 tables now used by 4 of those 42 events.
- The mux4_2 events change any node's peak droop by at most 0.022, 0.033 and 0.002 mV on the three
  edges. The node floor is 0.2 mV. Their whole contribution to the waveform is at most 0.09 mV.
- Sensitivity: I took the calibration's ngspice traces and added Droop's own mux response as a stand-in
  reference. With that reference, leaving the mux events out of Droop entirely would still pass, at a
  largest ratio of 0.124 to 0.165. If ngspice's mux currents were 3 times Droop's, it would still pass,
  at 0.51 to 0.82.
- Every one of the 444 edges has the same block activity: 3 clkbuf_1, 7 clkbuf_16 and 32 flip-flop
  clock changes. No edge has a flip-flop capture, a mux4_2 or buf_4 output change, or a flip-flop data
  or enable change. So choosing other edges cannot add new kinds of events. This block has one rising
  pattern, already seen in calibration, and one falling pattern, never simulated in ngspice.
- In effect, the run tests one new edge (`edge-0230-fall`). The other three repeat the calibration
  under a perturbation the limits cannot see. A "4 of 4 PASS" would overstate the evidence.

Smallest resolution: the user chooses one of these.
- (a) Keep the four edges. Amend the design note and the approval request to say that the rising edges
  replay the calibration's clock events, that the gate cannot test the mux4_2 events, and that only the
  falling edge is new evidence.
- (b) Refreeze with the falling edge plus one rising edge as a repeat check. This saves about 14 CPU
  hours.
- Adding a gate that can see the mux events would be a new limit. It needs its own design approval
  before any reference exists.

### P2 (fix before the run)

**P2-1. `check` does not detect a failed ngspice run.** The contract rule says "An edge is invalid if
ngspice fails" (`step6_block.py:481`). `check` (`step6_block.py:537-573`) never reads the return codes
in `run.json` and never checks that a trace reaches the end of the window. `ngspice_traces` and
`output_problems` use `np.interp`, which repeats the last value past the trace's end
(`step6_block.py:405`, `:531`). ngspice writes a partial `trace.raw` after a transient failure, because
`write` follows `run` in the control block. So a failure after the peak can still be judged valid. I
confirmed this with a fake ngspice script (no simulator):
- exit code 1 with a full trace gives PASS;
- L0 and L1 stopping at 13 ns with exit code 0 gives PASS;
- L1 stopping at 13 ns with exit code 1 gives PASS.

Fix: in `check`, mark an edge invalid when any return code is not 0, or the trace ends before
`STOP_S` (allow a small tolerance; the calibration's last point is 2e-8 s minus 3e-24 s). Scanning
`run.log` for errors or "timestep too small" would also help. Add a test, then refreeze from the new
commit.

**P2-2. Neither `run` nor `check` enforces the tool identity or untouched folders.** It is cheap to fix
in the same refreeze.
- `run` records `tool_identity()` but does not refuse a commit other than the contract's `tool_commit`,
  or a dirty tree. `check` does not either (`step6_block.py:505`, `:571`).
- `check` takes its limits from the module constants (`step6_block.py:55`) and the fixed 0.1 and 1.0
  (`:560`, `:563`), not from the contract. A changed tool could therefore judge with other limits and
  still name the approved contract hash.
- `run` does not re-check that every frozen L0/L1 folder holds only `deck.cir` before it writes
  `run-started.json`. In a synthetic test, a leftover `run.log` crashed `run` with `FileExistsError`
  after `run-started.json` was written. That consumes the one-time run. The folders are clean today.

Fix: refuse a commit mismatch or a dirty tree in both. Check that the module limits equal the
contract's. Re-check the folders before writing `run-started.json`.

### P3 (notes for the result; no refreeze)

- **Scope of what the block exercises.** Only clock buffers rising and falling, flip-flop clock pins
  with no data capture, and mux4_2 select toggles that do not change the output. buf_4 never switches.
  The result's limits section should say this, along with the design's existing limits.
- **Stand-in capacitance.** On the ngspice side, the node-capacitance stand-in sits on top of the
  transistor cells' own capacitance. Both sides share the stand-in, but the absolute droop is not the
  physical block's.
- **Provenance of the predictions.** `droop-all.log` has no command line. The contract does not name
  the model folder, the tables (`T6/events-2/tables`: tables.json `a7cbceae…`, tables.bin `dbdd6ce9…`),
  `events-2/events.json`, or the step 4 manifest. I identified the manifest by exact re-derivation as
  `fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json`. Record these in the
  result. The table and pulse parts were checked independently (see below).
- **Solver binary.** sha256 `19bd67f2…` equals `W/target/release/cpu_droop`. That binary was built at
  23:42, 8 minutes before commit `4e8a5543c` (23:50). `src/` has not changed since that commit. I did
  not rebuild it (not allowed here). Its outputs are consistent with independent rebuilds, see below.
- **ngspice installation.** Only the ngspice binary is fingerprinted, not its `spinit` and code-model
  files. There is no `~/.spiceinit`, and the logs show "No compatibility mode selected". Low risk.
- **Running it.** Launch `run` detached (for example nohup plus caffeinate), not from a shell that can
  close. If the parent process dies, `run.json` is never written, `check` refuses, and the run cannot
  be resumed. Cost is in the next section.
- The plan to start only after follow-up 2's held-out check passes is procedural; the contract does not
  encode it.

## Cost and risk on the shared Mac

- Calibration CPU time: level 0 used 4,139 s (1.15 h), level 1 used 21,348 s (5.9 h); wall times were
  1.9 h and 8.3 h. Four edges need at least 28 CPU hours. The rising edges with 52 to 70 input changes
  (the calibration had 42) will likely need more.
- Load average was 47 to 68 on 8 cores, swap was 15.1 of 16 GB, and a long solve is running. Eight
  ngspice processes at once will likely take a day or more of wall time, and they will slow the solve.
- Memory per process is modest: 502 saved vectors, the level 1 trace was 13 MB, and about 1,780
  transistors. Disk use is under 100 MB; 211 GB is free.

## What I verified

1. **Design against contract.**
   - Block: 57 cells (32 edfxtp_1, 14 mux4_2, 7 clkbuf_16, 3 clkbuf_1, 1 buf_4), each on its own node.
     Centre (96.14, 424.32) µm, half-width 40 µm, margin 80 µm. No excluded cell attaches inside the
     block.
   - Grid: cut grid of 10,028 nodes, 10,594 resistors and 168 supply points. Reduced grid of 1,653
     resistors with check error 4.9e-15 V. grid.sp has 58 nodes (57 plus the supply node).
   - Edges and calibration edge as in the design. Levels: reltol 1e-5 with 5 ps steps, and 1e-6 with
     2.5 ps steps, with KLU. The two level decks differ only in those two lines. The edge comes at 10
     ns, `.tran` stops at 20 ns, and the output check is at 9 ns and 20 ns.
   - Limits 0.1, 0.1, 0.2 mV and 50 ps. The rules text matches the design.
   - The superseded contract differs only by the 11 added source hashes and its tool commit.
2. **Calibration, recomputed in memory** from block-6's `edge-0355-rise` L0/L1 raws and block-7's
   `droop.json`, using the module's functions.
   - Worst dip: ngspice 6.7934 mV, Droop 6.8507 mV, at the same node, both at 831 ps. Block ratio
     0.084.
   - Node ratios: the largest is 0.124 (`u36` edfxtp_1). `clkload7`: 2.093 mV against 2.102 mV, ratio
     0.043. With the old rough-pulse prediction it was 1.980. The three clkbuf_1 nodes are at 0.000,
     0.003 and 0.046 (they were 0.29 to 0.37).
   - Largest waveform difference 0.106 mV.
   - Level 1 against level 0: ratios 0.0009, 0.0062 and 0.020 (1 ps on the peak time).
   - Pre-edge dip 8.6 nV. No output problems at either level.
   - All of this is identical to `block-7/edge-0355-rise/comparison.json`.
3. **Reproducibility.**
   - I ran `prepare` from the `git archive` of `cfac8bfcd` with the same Liberty file, sources.json,
     extract, step2 and edge list. For the events I used a copy holding only the five windows and the
     capacitance map, decoded from the same bytes of events-2/events.json.
   - All 35 output files matched block-7 byte for byte, and the printed summary matched
     `block-7.prepare.log`. The 35 files are: block.json, grid.sp, grid-cut.sp, nodes.json, 11 staged
     sources, and 10 decks plus droop-events and expected outputs for each of the five edges.
   - All 10 decks and the expected outputs are identical to block-6's.
   - The staged sources' hashes equal sources.json's, and so does the Liberty file's.
   - Events-2: the three table sets' hashes equal merge-record.json, and each set's build report passed.
   - events.json has 444 windows. Its event counts by kind match its summary: m 1,233,818; c 841,894;
     t 179,572 (179,330 rough cells plus 242 extra outputs); 2,255,284 in all.
   - I re-derived the block's events independently, using step4_events logic for the 57 instances, the
     36-class tables and the uneven-refined manifest. They match every edge's `droop-events.json` and
     its node capacitances exactly.
4. **Predictions.**
   - Each `droop.json` holds one window, named for its edge, and traces all 57 nodes in nodes.json
     with 10,001 samples each.
   - Event counts: m/c/t are 38/4/0 (falling edge), 38/32/0, 38/28/0 and 38/14/0. Each is identical to
     its window in `droop-all.json` and `droop-events-all.json`. No frozen edge has a rough event.
   - Independent rebuild of the table events: on the rising edges, the difference from the calibration
     edge equals my own backward-Euler solve of the mux4_2 table events on grid.sp, to within 4e-15 V.
   - Independent rebuild of the change from block-5 (rough pulses) to block-7 (tables) on all five
     edges, from tables.bin and the pulse parameters, also to within 4e-15 V. So the 38 accepted-model
     events are unchanged from block-5's solve.
   - Falling-edge prediction: 2.217 mV at `clkload7`'s node at 1,006 ps. The peak is sharp: within
     0.01 mV only from 1,005 to 1,007 ps. The next node is 31% lower.
5. **Frozen folders.**
   - All 35 contract hashes match, and the file list equals `contract_files()`.
   - Every frozen L0/L1 folder holds only `deck.cir`. There is no `run-started.json`, `run.json` or
     `check-report.json`.
   - The only ngspice outputs in T6 are for `edge-0355-rise` (block-3 and block-6). No falling edge
     has ever been simulated.
   - The ngspice binary's sha256 matches the contract.
6. **Tool logic** (synthetic block with a fake ngspice).
   - `run` refuses a changed deck, a changed staged model, a different ngspice and a second start.
   - `check` gives INVALID for outputs that never switch and for a 1.5% level 1 difference (precision
     ratio 0.148).
   - `check` gives FAIL for a block dip 12% low (ratio 1.2), for a 20% miss at ngspice's worst node
     when Droop's worst node differs (ratio 2.0), for a 0.25 mV miss on a small node (1.25), and for a
     peak 60 ps late (1.2).
   - It does not detect a failed or truncated ngspice run (P2-1).
   - The six step 6 unit tests pass from the archive.

## Simple Explanation

The files for the real test are in order: they rebuild exactly, nothing has run yet, and the fast
method's predictions are what they should be. Two things need attention first. The checking code would
accept a transistor-level run that crashed partway, so that must be fixed and the contract frozen again.
And three of the four test edges are really the same clock activity as the trial edge we already
looked at. The small differences between them are too small for the agreed limits to notice. Only the
falling edge is a new test. The user should know that before approving about 28 or more CPU hours.
