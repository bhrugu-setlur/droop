# CPU droop step 5, follow-up 2: unloaded clock buffers and `mux4_2` select changes (November 12, 2026)

Result: the held-out check PASSED, 28 of 28 points. Design: "Follow-up 2" in
[cpu-droop-step5-design.md](../../../development/cpu-droop-step5-design.md); follow-up 1 is in
[2026-11-12-cpu-droop-step5-followup-1](../2026-11-12-cpu-droop-step5-followup-1/result.md).

## Why

Step 6's calibration edge ([design](../../../development/cpu-droop-step6-design.md)) agreed with
transistor-level ngspice wherever the block's cells use the accepted model, and missed only at
rough pulses: the unloaded clock-load `clkbuf_16` `clkload7` (20% low) and three unloaded
`clkbuf_1`. Step 6's frozen edges also carry rough `mux4_2` select changes. Asked how to proceed,
the user chose "Model rough parts first".

## What was made

Twelve classes with the same tool, deck rules and limits as the earlier tables:

- `clkbuf_1` and `clkbuf_16`, rising and falling input, no load (every CPU event of these
  classes; the `clkbuf_16` ones are the accepted model's out-of-range events): 17 slew points.
- `mux4_2`: the eight select-change classes with at least 100 CPU events (`S0` or `S1` rising
  or falling with all data inputs low; the output does not change), 33 slew × 3 load points.
  The other 114 `mux4_2` classes (under 70 events and 0.7 pC each, 6.5 pC together) stay rough.

In the merged 36-class set used by step 6 (`merge-tables` of step 5's build-3, follow-up 1's
build-2 and this build-3) they are classes 24–35, in this build's order. Together they replace
74,529 rough CPU events.

## Checks

- Netlists for `clkbuf_1`, `clkbuf_16` and `mux4_2` from the same upstream commit as the other
  cells (`fixtures/cell-char/sources.json`; its notes are out of date, see below).
- Calibration: attempt 1 (5 × 5) and attempt 2 (9 × 9) failed the density check only for
  `mux4_2`, between slew points (worst 2.15, then 1.55); their build reports are kept. Attempt 3
  (`plan` takes separate slew and load counts since `a808a0521`): 900 simulations, all valid;
  halving the step changes curves by at most 0.0001 of any allowance; storage loses at most
  0.032; density at doubled spacing at most 0.56.
- The tabled `mux4_2` classes draw 3.4 to 4.8 fC per falling select (their rough pulses gave 5.6
  and 10.4 fC) and −0.9 to −0.1 fC per rising one; `clkbuf_16` 34 to 40 fC, `clkbuf_1` 1.1 to
  4.3 fC.
- Held-out check (`held-out/`): contract `b8c165cf`, frozen from commit `34a894ec4` with seed
  2026111202; 28 points, two per class and four for each `clkbuf_16` class (they set step 6's
  falling-edge worst and `clkload7`), at least 0.25 of a step from grid values. Independent
  contract check r1: ready, no P1 or P2 (`reviews/`). Asked on November 12 whether to approve
  this run, the user chose to run it ("Both, step 6 after re-check"). It ran once, 20:06:19 to
  20:35:40 UTC on November 12, from the clean tree at `3f2981094`: 56 simulations, no failures.
  The `cell_char` tool is unchanged from `34a894ec4`; the commits between changed only step 6's
  tool, tests and design note.

## Held-out result

PASS: 28 pass, 0 fail, 0 invalid. Worst 0.223 of an allowance (`mux4_2` `S0` rising with `S1`
high, 290 ps into 23 fF, timing); the clock-buffer classes at most 0.058; `clkbuf_16` at most
0.046. The two step sizes agreed within 0.0001 of every allowance.

## Notes from the contract check

- Two of the four points of each `clkbuf_16` class fell about 1 ps apart in the same grid
  interval, so each class is really tested at three slews. They were not redrawn: choosing a new
  seed after seeing the draw is what the frozen seed prevents.
- The `mux4_2` load axis does little (the output does not change; the density ratios at
  different loads agree within 3%), so the drawn loads test little.
- A PASS does not by itself show that step 6's `clkload7` miss is fixed: the table carries about
  18% less charge than the rough pulse but a 12–24% higher 10 ps peak. Step 6's comparison
  shows the effect on the dip.
- `fixtures/cell-char/sources.json` still says "six new netlists" (there are ten) and that the
  `clkbuf_16` netlist is used only for the tool check. It was not edited, since its hash is
  bound into the plans.
- Step 6 already uses these tables, so its result must quote this outcome.

## What this supports

As for the earlier tables: agreement with fresh ngspice within the accepted model's allowances
at these points, for these classes over this CPU's ranges, at typical process, 1.8 V and 25 C.
The check compares the tool with itself, so the deck rules rest on the tool check against the
accepted model. Nothing here is compared with silicon.

## Files

`inputs/` (the three grid files), `calibration/` (attempt 3's plan, all three build reports,
table index, ngspice identity), `held-out/` (contract, decks with status and log, run records,
check report), `reviews/`, `outside-git.json` (sizes and hashes of `tables.bin`, every attempt-3
deck, log, status and raw trace, the held-out raw traces and predictions, kept in
`target/cpu-droop-step5-20261111/followup-2` of the `cell-current-inputs` checkout) and
`sha256.json`.

## Simple Explanation

We made careful current curves for the last guessed parts in step 6's test area: two kinds of
unloaded clock buffers and a selector part. A test at 28 new points passed easily; the worst used
under a quarter of its allowed error.
