# CPU droop step 6, frozen run 1 (`block-7`): stopped, INVALID (November 14, 2026)

Result: **INVALID**. The falling edge, the run's only new evidence, has no result: its level-1
ngspice reference was stopped at the user's request after 52 hours, at 10.49 of 20 ns. The
rising edge, a repeat check, is valid and passes. Design:
[cpu-droop-step6-design.md](../../../development/cpu-droop-step6-design.md).

## What ran

The frozen contract `84b667fa…` (`frozen/contract.json`), frozen from the clean tree at
`8da6ab338`, with two edges: `edge-0230-fall` and `edge-0159-rise`. Independent contract checks
r1 and r2 (`reviews/`); r2 found nothing blocking. On November 12 the user approved the run, to
start after that re-check and after follow-up 2's held-out check passed
([PASS, 28 of 28](../2026-11-12-cpu-droop-step5-followup-2/result.md)), which it did. `run`
started at 20:48:19 UTC on November 12 from the clean tree at `8da6ab338`, with the four ngspice
decks running at once.

| Deck | Ended (UTC) | Exit |
| --- | --- | --- |
| `edge-0159-rise` level 0 | November 12, 23:01 | 0 |
| `edge-0159-rise` level 1 | November 13, 07:42 | 0 |
| `edge-0230-fall` level 0 | November 13, 16:12 | 0 |
| `edge-0230-fall` level 1 | stopped November 15, 00:42 | −15 (SIGTERM) |

The falling edge's level 1 slowed to about 0.05 ns of simulated time per hour; the estimate to
finish was 5 days to 2 weeks, and the user's laptop cannot stay on that long. Asked whether to
wait or stop, the user chose to stop (November 14). `run/stop.json` records where it stood.
`check` then ran once from the same clean tree and wrote `run/check-report.json`, which names
contract `84b667fa6ec064d2e2ec4e194833a7b0f52d7b9e621b3c0cf06dd00935ded683`.

## Check report

- `edge-0230-fall`: **invalid**, "L1: ngspice exit code -15". Nothing was compared: `check`
  compares an edge only when both levels are complete. Its level-0 trace exists (kept outside
  git, `outside-git.json`) but has not been compared with Droop or looked at.
- `edge-0159-rise`: **pass**. Against the limits, Droop's largest block dip is 0.084, the dip at
  ngspice's worst node 0.0 (same node), every node within 0.124, and the peak time 0.0. Level 1
  agrees with level 0 within 0.02 of every limit (the rule asks 0.1). Both levels' traces cover
  0 to 20 ns and every value is finite; every cell output is at its expected level.

Outcome by the frozen rule: INVALID (no edge fails, one is invalid).

The rising edge is not new evidence. In this block every rising edge has the calibration edge's
42 clock events; `edge-0159-rise` adds 28 `mux4_2` select changes, which move any node's dip by
at most 0.03 mV. Its pass repeats the calibration's agreement (0.08 of the block limit, every node
within 0.12) and shows the select changes do no harm. It is not "1 of 2 edges passed".

## Why the falling edge was slow

In the run, the falling edge's level 0 reached 11.9 ns in about 3 hours, then took 13 hours to
reach 14.7 ns; its level 1 took 17 hours to reach 4.8 ns and 52 to reach 10.49 ns. The rising
edge finished in 2.2 and 10.9 hours. The logs show no warnings.

After the stop, copies of the decks were run outside the frozen folder, each ending before the
edge at 10 ns, so none of them produces anything the comparison uses:

- Both edges at level 0 to 6 ns: 15 seconds of analysis each.
- Level 1 to 9.9 ns: the rising copy passed 3.7 ns within 25 seconds; the falling copy stuck at
  1.54 ns for 5 CPU minutes and was stopped.
- The same falling level-1 copy with ngspice's per-step iteration limit (`itl4`) at 100 instead
  of the decks' 1,000,000: 0 to 9.9 ns in 52 seconds, 6,635 steps (662 rejected and retried
  smaller), no warnings.

Before 4.95 ns the two decks differ only in the ten clock buffers' inputs, which the falling deck
holds high. So the cause is the decks' `.option itl4=1000000`, copied from the single-cell decks:
when the solver does not settle at a time step, ngspice tries up to a million iterations before
cutting the step. At level 1's tolerance some steps of the falling deck do not settle, and each
one costs minutes to an hour. The shared machine was heavily loaded and short of memory during
the run, which may have added to it, but the copies show the limit alone stalls the falling deck.
The limit does not change what is accepted: a step is kept only when it meets the tolerances.

## Next

Proposed, pending a new contract check and the user's approval: run the falling edge again in a
new frozen folder (`block-8`) with the limit at 100, after checking on the calibration edge that
the change leaves the result where it was. The design note's "Frozen run 1 and the redo"
section has the details.

## Notes from the contract checks

- The frozen rules text says an edge is invalid "if ngspice fails"; the code and the design also
  count a trace that does not reach 20 ns. A stopped run is invalid under both readings.
- The design note says `run` and `check` refuse another ngspice; only `run` checks it.
- The capacitance stand-in, the cut grid, the ramp inputs and the use of the same simulator for
  the cell tables all limit what a pass can show, as the design note says.
- The run took far longer than r2's "about 14 CPU hours is a floor" warning expected.

## Files

`frozen/` (contract and the two superseded ones, block summary, nodes, reduced grid, ngspice
identity), `edges/` (both edges' decks and ngspice logs at both levels, Droop's events and the
expected cell outputs), `run/` (start record, exit codes, stop record, driver output, check
report), `calibration/` (the calibration edge's diagnostic comparison with the 36-class tables),
`reviews/` (contract checks r1 and r2), `outside-git.json` (sizes and hashes of the files kept in
`target/cpu-droop-step6-20261112` of the `cell-current-inputs` checkout: Droop's predictions,
the ngspice traces, the cut grid, the cell and device netlists, the solver binary, the events and
tables, and a fingerprint of the accepted model) and `sha256.json`.

## Simple Explanation

We set out to check Droop against a full transistor simulation on two clock edges. The edge that
mattered, the falling one, never finished its careful run, so this attempt gives no answer. The
other edge repeated an earlier check and agreed again. The slowness came from a simulator setting
that let it retry a stuck step up to a million times; with a lower limit, the part we could test
ran in under a minute.
