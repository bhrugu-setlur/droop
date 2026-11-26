# Step 8 frozen check 3: the council's contract check (November 26, 2026, before the run)

Three independent members, each read-only, given the design, the frozen folder (`T8/block-4`; `T8`
is `target/cpu-droop-step8-20261125` of the `cell-current-inputs` checkout), `block-3`, the earlier
calibrations, the tool and step 8's first council check. Contract
`54217bb68052d350a3d0f71d88982477acffe0b437886ec188f89444dca8435f`, tool commit `d6897b7ed`.

| Member | Verdict | Score |
| --- | --- | --- |
| Claude Opus 5.5 (high) | ready, no blocker | 9/10 |
| GPT 6.2 Sol (high) | ready, no blocker | 8/10 |
| Claude Fable 5.2 (high) | ready, no blocker | 8/10 |

What they verified, together: the contract hash and all 26 fingerprinted files; L0 and L1 holding
only `deck.cir`, no run record, no `.DS_Store`, no `~/.spiceinit`; levels, limits, rules, ground
flag, solver (`19bd67f2…`, the binary on disk) and ngspice (`5845b18c…`, the one on PATH) equal to
`block-3`'s; grids, node lists and staged sources byte-identical to `block-3`'s, `block.json`
differing only in its edges; the checkout clean at `d6897b7ed`, with `step6_block.py`, `deck.py`,
`raw.py`, `liberty.py` and `pulses.py` unchanged since `f9acec451`; the predictions (`droop.json`,
`droop-vss.json`) byte copies of their solves, finite, and equal to estimate 6's events filtered to
the block (block bounce 15.404 mV at `place2595`, 1,877 ps, the chip's figure); the order of
events (decks, predictions, commit, contract); and that this edge's event lists differ from every
edge simulated in this block before (`0261`, `0253`, `0245`, `0230`).

Points raised (recorded in the design before the run):

- What is new: the decks differ from `block-3`'s `edge-0253-rise` only in the inputs of
  `place2585` and `place2589`, which fall here (rough on both rails) and rise there (tabled). The
  other 15 events per rail already ran on 0253.
- What a PASS covers: the total at the spot within the limits. The 10% limit at `place2595`
  tolerates an error of roughly a quarter to a third in the two rough pulses' contribution; it
  covers one class (`buf_4` falling) at one slew (141 ps) and loads of 172 and 186 fF, not the rough
  rule across the chip.
- Check that both reference traces are finite with increasing time before accepting a PASS.
- `edge-0269-rise` belongs to the same group; the step 6 and 7 folders named `edge-0237-rise` belong
  to the block around the worst dip and hold none of these cells; the contract's calibration edge
  (`edge-0261-rise`) lives in `block-1` and `block-3`; the deck title still says step 7 (frozen).
- One member expected a FAIL could be fair: a real `buf_4` discharge is likely shorter and earlier
  than a 0.54 to 0.57 ns triangle.
