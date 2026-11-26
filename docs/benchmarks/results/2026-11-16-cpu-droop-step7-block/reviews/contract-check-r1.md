# Step 7 block (`block-2`): independent contract check r1

Contract `T7/block-2/contract.json`, sha256 `e271fd0b…64ce8`, commit `e18da2d22`, edges
`edge-0230-fall` and `edge-0159-rise`. The worktree is at that commit with clean tracked files and
no `__pycache__`. I ran no ngspice, `run` or `check`, and wrote nothing in the repo or `target`.
My scripts are in `scratchpad/block-check/`.

## Verdict

No P1. One P2, about order of work. Ready to run once P2-1 is handled.

## Verified

1. **Same block as step 6.** `block.json` cells, `grid.sp`, `grid-cut.sp`, `nodes.json` and the 11
   staged sources match T6 byte for byte. Against block-8 (fall) and block-7 (rise), the decks
   differ only in these places:
   - the title;
   - VGND and VNB in each of the 57 X lines (`0` becomes `gnd_<own VGND node>`);
   - 1,653 `RG` lines, `VGSUP` and 57 `CGG` lines;
   - 57 extra saved vectors;
   - on the rise decks only, `itl4` 1000000→100 (block-7 came before the fix).

   All four decks have `itl4=100` and step 6's levels. The `droop.json` traces, `droop-events.json`
   and `expected-outputs.json` are bit-identical to T6's.
2. **VSS side.**
   - The 57 cells sit on 57 distinct VGND nodes. Each matches the extract's sink, and no other
     instance is on them.
   - The cut box is the VGND span ± 80 µm. The cut keeps all 11,021 resistors inside it and all
     189 supply points, which are at 0 V.
   - My own dense solve of the full cut grid matches `grid-vss.sp` within 6.3e-15 V.
   - The deck's `RG` lines equal `grid-vss.sp`, and `VGSUP` is DC 0. `CGG` equals the events
     file's capacitance and `droop-events-vss.json`'s.
   - The ground events (42 and 70) equal the whole-chip events at the block's VGND nodes. They pair
     one-to-one with the VDD events.
   - The table hashes match the actual `tables.bin` files.
   - My re-solve of the falling edge's VSS with `T6/cpu_droop-step6` (hash `19bd67f2…`, as in the
     contract), `grid-vss.sp`, `tables-vss` and `nodes-vss.json` reproduced `droop-vss.json` bit
     for bit. The rising edge's solve record shows the 58-node grid and the VSS trace nodes.
   - Re-running `prepare` at `e18da2d22` into scratch gave all 28 contract files other than the
     predictions byte-identical.
3. **Comparison code.**
   - Bounce is `v(gnd_node)` against `0 − trace`. Squeeze is VPWR dip plus VGND bounce at the
     same step.
   - The limits apply to all three, and level 1 is the reference, as in step 6. The outcome rules
     match the contract.
   - I recomputed the calibration with my own raw reader. Every peak, worst node, ratio, peak
     time and waveform difference equals `comparison.json` (node ratios: dip 0.131, bounce
     0.277, squeeze 0.203).
   - The signs agree: the largest bounce is 1.543 mV in ngspice and 1.531 mV in Droop. Outputs
     pass at both levels, and the traces are finite.
4. **Contract.**
   - It covers 32 files, including every file the brief named.
   - It records the solver hash, ngspice (`5845b18c…`, the current binary), the levels, limits,
     design path, `ground: true` and the rules.
   - `run` refuses changed files, another commit or dirty tracked files, another ngspice, a
     second start, and any L0/L1 folder holding more than `deck.cir`. All four hold only
     `deck.cir`.
   - `check` refuses changed files and another commit.
   - There is no `~/.spiceinit`, and ngspice links no OpenMP.

## Findings

### P1

None.

### P2

**P2-1. Order with `held-out-1`.** The held-out check of the same VSS tables is running now (200 of
216 jobs) and is not yet checked. Step 6 waited for its tables' held-out pass before its frozen run.

- Check held-out-1 first.
- Start block-2 only if it passes, or after an explicit decision.
- Commit nothing to `cpu-droop-step7` until block-2's `check` is written: not the held-out
  result, not STATUS.md, not this report. `run` and `check` require HEAD `e18da2d22`. A commit
  fails safe, but forces a refreeze or a checkout.

### P3

**P3-1. Launch.** `run` has no timeout and no resume, and it writes `run-started.json` first. If
its parent dies (agent tool timeout, closed terminal, sleep), the run is INVALID. Start it detached
in a new session under `caffeinate`, with a log. The calibration took 80 s (L0) and 157 s (L1).
Don't open the edge folders in Finder: a `.DS_Store` makes `run` refuse.

**P3-2. A concurrent whole-chip solve** does not change ngspice results. ngspice is
single-threaded with built-in KLU and gives the same results every run, so the load only adds
time; the machine has 32 GB. The only real risk is a code fix and commit during the estimate
(P2-1).

**P3-3. What a PASS covers.** Every ground event in both edges is a table curve:

- falling: 32 `edfxtp_1` clock events (accepted-range variant), 7 `clkbuf_16`, 3 `clkbuf_1`;
- rising: the same plus 28 `mux4_2`.

The run does not test rough ground pulses, the 50 left-out classes, or `clkinv_8`, which is not in
the block. The VDD predictions are step 6's, unchanged. The falling edge is the new evidence:
Droop predicts a 5.28 mV bounce there, against a 1.54 mV bounce in the calibration. The write-up
should say this.

**P3-4. Carried over from step 6.** `check` does not compare `contract.json` with the approved
hash, so the report must show `e271fd0b…`. A NaN in a non-worst trace could pass unnoticed, so
confirm the traces are finite.

**P3-5. Record.** The design at `e18da2d22` says only "Step 6's block and edges". It does not
record the block-1 calibration or this freeze. Both edges decide the outcome here, which is
stricter than step 6's redo. Record this after `check`. The brief's "level 1 within 0.02" is
really at most 0.0025.

Verdict: ready to run after the held-out check passes, with no commits until block-2's `check`.

## Simple Explanation

The frozen test is sound. It uses the same 57 parts, power wiring and predictions as step 6, plus
a ground wiring I checked independently. My own recalculation matched every number. Before
running, wait for the ground tables' own check, which is running now, and commit nothing until the
test is checked.
