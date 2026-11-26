# CPU droop step 5, follow-up 1: `buf_12` and `inv_16` tables (November 11–12, 2026)

Result: the held-out check PASSED, 10 of 10 points. Design: "Follow-up 1" in
[cpu-droop-step5-design.md](../../../development/cpu-droop-step5-design.md); the main step 5
tables are in [2026-11-11-cpu-droop-step5-tables](../2026-11-11-cpu-droop-step5-tables/result.md).

## Why

Estimate 2 left its highest rough spot at `place2563`, a `buf_12` data buffer (84% of the worst
dip), and its falling-edge worst at a rough `inv_16` clock-balancing inverter. The user said
"ok proceed" to modelling them next.

## What was made

Four classes with the same tool, deck rules and limits as the main step 5 tables: `buf_12`
rising and falling input (5 × 5 and 9 × 9 slew–load grids over the CPU's range; rising input
312–680 ps into 348–439 fF) and `inv_16` rising and falling input (17 slews, no load). They are
classes 20–23 of estimate 3's merged table set (`merge-tables`, build-3 then this build).

## Checks

- Netlists from the same upstream commit as the other cells (`fixtures/cell-char/sources.json`;
  its note still says "six new netlists" because its hash is bound into both plans).
- Calibration attempt 2 (`calibration/`): 140 grid simulations plus 12 at half the step, all
  valid; halving the step changes curves by at most 0.00025 of any allowance; storage loses at
  most 0.013; grid density at doubled spacing at most 0.84. Attempt 1 gave `buf_12`'s falling
  class five points per axis and failed the density check (worst 1.63, between slew points); its
  build report is kept.
- Held-out check (`held-out/`): contract `8ea680ed`, frozen from commit `7f04c7219` with seed
  20261112; ten points, two per class and four for `buf_12`'s rising class (the one that matters
  for `place2563`; the class with the least margin, `buf_12` falling at 0.84, has two), at least
  0.267 of a step from grid values. Independent contract check r1: ready (`reviews/`). Asked on
  November 11 whether to approve this one run, the user chose "Approve the run (Recommended)".
  It ran once, 04:32:33 to 04:33:49 UTC on November 12, from the clean tree at `7f04c7219`: 20
  simulations, no failures.

## Held-out result

PASS: 10 pass, 0 fail, 0 invalid. Worst 0.357 of an allowance (`buf_12` falling input, 200 ps
into 325 fF, 10 ps-averaged current); `buf_12` rising at most 0.157; `inv_16` at most 0.294.
The two step sizes agreed within 0.00024 of every allowance.

## What this supports

As for the main tables: agreement with fresh ngspice within the accepted model's allowances at
these points, for these classes over this CPU's ranges, at typical process, 1.8 V and 25 C; the
check compares the tool with itself, so the deck rules rest on the tool check against the
accepted model. Nothing here is compared with silicon.

## Files

`inputs/`, `calibration/` (plan, both attempts' build reports, table index, ngspice identity),
`held-out/` (contract, decks with status and log, run records, check report), `reviews/`,
`outside-git.json` (sizes and hashes of `tables.bin`, every calibration deck, log, status and raw
trace, the held-out raw traces and predictions, kept in
`target/cpu-droop-step5-20261111/followup-1` of the `cell-current-inputs` checkout) and
`sha256.json`.

## Simple Explanation

We added careful current curves for two more parts: the data buffer that came close to the worst
spot and a clock inverter. A test at 10 new points passed easily; the worst used about a third
of its allowed error.
