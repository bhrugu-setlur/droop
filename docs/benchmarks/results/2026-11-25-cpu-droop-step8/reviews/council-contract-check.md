# Step 8: the council's contract check (November 25, 2026, before either run)

Three independent members, each read-only (no edits, builds, tests or simulator runs), given the
design, the frozen folders (`T8/held-out-1`, `T8/block-3`; `T8` is `target/cpu-droop-step8-20261125`
of the `cell-current-inputs` checkout), the tools and step 7's contract check, but not each other's
reports. Tool commit `f9acec451`. One round: no member found a blocker, and their points agree.

| Member | Held-out check | Block check |
| --- | --- | --- |
| Claude Opus 5.5 (high) | ready, 9/10 | ready after the held-out pass, 8/10 |
| GPT 6.2 Sol (high) | ready, 9/10 | ready after the held-out pass, 8/10 |
| Claude Fable 5.2 (high) | ready, 9/10 | ready after the held-out pass, 8/10 |

What each verified independently, in short:

- Opus: all 12 predictions, 16 decks and 22 staged sources match the held-out contract, as do the
  plan, both build reports and both tables' files; it redrew the 8 points from seed 20261125 and
  rebuilt every prediction from the build tables bit for bit. All 40 block files match its
  contract; the solver and ngspice binaries match; the block's levels, limits and rules equal step
  7's frozen contract and `step6_block.py` is unchanged since; each frozen edge's events equal the
  whole-chip `events-8` files; the frozen edges have no rough event.
- Sol: the frozen file hashes, pinned sources, solver and ngspice; both prediction sets saved before
  any reference job started; all 12 held-out rail predictions reproduced; none of the 8 points match
  the calibration or earlier held-out points; 12 distinct event lists on each rail; the merged sets
  keep earlier curves byte for byte; the ground rule corrects the signed load charge by C*V with the
  pulse timing still approximate.
- Fable: the same hashes; no `.spiceinit`; frozen L0/L1 folders hold only `deck.cir`; the limits,
  rules and deck rules equal steps 5 and 7; the ground rule conserves charge under the supply
  triangles' half-C*V^2 reading, has one triangle per changing output, and leaves VDD unchanged;
  calibration traces have outputs at their expected levels and precision 0.0018 of a limit.

## Points raised (all recorded in the design before the runs)

- **`edge-0245-rise` repeats the calibration edge** (Opus, Fable; Sol asked for the same wording).
  Its 15 events on each rail are the calibration's 16 less one `mux2_2` select change 6.7 ns after
  the edge; the decks differ only in that input and the idle level of the two `buf_4` inputs; its
  deciding event is the one calibration 2 missed and calibration 3 matched. Keep it frozen (it can
  still fail, and keeping it cannot make the other edges look better) but do not count it as new
  evidence. No unseen edge exists where `place2595` rises. New evidence: `edge-0253-rise` and
  `edge-0230-fall`; for `buf_12`'s rising ground side, only the held-out points.
- **Order and commits** (all three). Run held-out first and the block only if it passes; run both
  from the clean `.worktrees/cpu-droop` checkout at `f9acec451` and commit nothing there until both
  checks are written. The held-out `simulate` and `check` record the tool commit but do not enforce
  it (`tools/cell_char/run.py`), so confirm it from the run records. Put both contract hashes in
  the result.
- **Trace sanity** (Sol). The block check tests only a trace's end points; confirm all six reference
  traces are finite with increasing time before accepting a PASS.
- **What a PASS covers** (Opus, Fable). The tables span 0.73 to 1.375 times the block's slew and
  load (the tool widens the tally's range by 1.1) and the held-out points come from that box, so it
  is a local check, not a chip-wide validation of `buf_4` or `buf_12` rising (239 and 17 events use
  the tables; 1,903 `buf_4` rising events stay rough). No frozen edge has a rough event, so neither
  check tests the new rough ground rule. No `mux2_2` or flip-flop output switches on a frozen edge.
  The held-out check has 8 points.
- **Nits** (kept as they are): the block deck title says step 7 (frozen); `hotspot-tally.json` is
  hand-made (it sets only ranges and order and is fingerprinted by the plan); the merged VDD set lists
  `buf_12` rising as left out while tabling it (harmless: the VDD path ignores the list and the
  ground path tries the table first); about 70,000 of the 193,000 rough ground triangles are
  negative, as about 74,000 were in estimate 5; `buf_4`'s VDD grid density reaches 0.71 on timing;
  VDD minus VSS against C*V was checked for `buf_4` only; the block summary's count of one rough
  ground event on the calibration edge refers to a `mux2_2`; don't open edge folders in Finder (a
  `.DS_Store` makes `run` refuse).

## How they were handled

All followed: the design note was updated and committed on the work branch (not in the frozen
checkout) before either run; held-out ran first from the frozen checkout and passed; the block
then ran; the run and check records name `f9acec451` with clean tracked files; all six block traces
are finite with increasing time; the result counts only `edge-0253-rise` and `edge-0230-fall` as new
evidence and states what the PASS does not cover.
