# CPU droop step 5: transistor-level current tables (November 11, 2026)

Result: the held-out check PASSED, 48 of 48 points. Design and every change made while
building: [cpu-droop-step5-design.md](../../../development/cpu-droop-step5-design.md).

## What was made

Transistor-level supply-current tables for 20 event classes of five SKY130 HD cells, over the
CPU's own slew and load ranges: `dfrtp_1` (12 classes), `bufinv_16`, `clkinv_16`, `inv_6` and
`clkbuf_8` (rise and fall each). The tool, `tools/cell_char`, builds ngspice decks from each
cell's Liberty function and transistor netlist with the accepted five-cell model's deck rules,
stores each curve as 0.25 ps mean currents from −2 to +10 ns, and blends neighbouring grid
curves linearly. `buf_4` and three tiny `dfrtp_1` classes failed the grid-density check and stay
rough.

## Checks

- Tool against the accepted model (`tool-check/`): at the accepted grid's corner the tool
  reproduces `clkbuf_16`'s stored simulations exactly (every ratio 0.000) and `edfxtp_1`'s clock
  rise within 0.13 of every allowance. At five CPU points charge agrees within 0.96% and every
  energy, shape and timing ratio is at most 0.24; the accepted model's blended standby current
  (−9.2 to +4.8 nA, against 0.05 nA simulated) fails its 1 nA limit at the three `clkbuf_16`
  points.
- Calibration attempt 3 (`calibration/`): 388 grid simulations plus 64 at half the step, all
  valid. It was made with the tool as committed in `867583fe8` apart from a later file-handling
  tidy-up; rebuilding it from commit `aa5b294df` reproduces `tables.bin`, `tables.json` and the
  build report byte for byte (`build-3-rebuild-aa5b294df`, listed in `outside-git.json`). Halving the step changes curves by at most 0.0003 of any
  allowance; 0.25 ps storage loses at most 0.016; every inner grid point predicted from points
  twice as far apart passes (324 points, median 0.25, worst 0.96). Attempts 1 and 2 failed the
  density check; their build reports are kept.
- Held-out check (`held-out/`): contract `ccd7ba8a` frozen from commit `0754e4d2a` with seed
  20261111, 48 points drawn inside each class's grid at least a quarter step from grid values
  (two per class, four for each of `dfrtp_1`'s four main clock classes). Predictions were saved
  before any reference. Independent contract checks r1 (found a point-drawing error in the first
  freeze, `superseded-held-out-1-contract.json`, which was never run) and r2 (ready). Asked on
  November 11 whether to approve this one run, the user chose "Approve the run (Recommended)".
  It then ran once, 18:49:39 to 18:58:06 UTC, from the clean tree at `d75277cf9`: 96
  simulations, no failures, no retries.
- Independent evidence review r1 (`reviews/`) recomputed every point with its own code from the
  raw traces and reproduced the check report byte for byte with the committed code: the evidence
  supports the PASS.

## Held-out result

PASS: 48 pass, 0 fail, 0 invalid. Each figure is the largest error over its allowance (1.0 is
the limit):

| Cell | Points | Worst |
| --- | --- | --- |
| `dfrtp_1` | 32 | 0.250 |
| `bufinv_16` | 4 | 0.050 |
| `clkbuf_8` | 4 | 0.121 |
| `clkinv_16` | 4 | 0.282 |
| `inv_6` | 4 | 0.401 |

Median point 0.118, 90% within 0.25. The worst is the 10 ps-averaged current of an `inv_6`
rising input at 186 ps slew. The two step sizes agreed within 0.00024 of every allowance at
every point.

## What this supports

The tables match fresh ngspice simulations within the accepted model's allowances at these 48
points, for these classes and the CPU's ranges, at typical process, 1.8 V and 25 C. It is weaker
than the five-cell acceptance: the ranges cover only this CPU, only the step size was varied for
precision, the held-out set is smaller, and the check compares the tool with itself, so an error
shared by its deck rules would not show; that rests on the tool check against the accepted model.
"Quiescent" here is the mean current of the window's first and last nanosecond, not settled
leakage, and the quiet check before the event uses −3 to −2 ns while the initial level uses −2 to
−1 ns. Nothing here is compared with silicon.

## Files

`inputs/` (the step-4 tally and the grid choices), `calibration/` (plan, build reports of all
three attempts, the table index, ngspice identity), `tool-check/`, `held-out/` (contract, decks
with their run status and simulator log, run records, check report, the superseded first
contract),
`experiments/` (the alignment and simulator-setting experiments), `reviews/` (contract checks r1
and r2, evidence review r1), `outside-git.json` (size and hash of the 142 MB `tables.bin`, the
saved predictions, every held-out raw trace, and every calibration and tool-check deck, log,
status and raw trace, all kept in `target/cpu-droop-step5-20261111` of the `cell-current-inputs`
checkout) and `sha256.json`.

## Simple Explanation

We simulated five more kinds of chip parts transistor by transistor, over the conditions this
CPU uses, and stored their current curves. A test at 48 new points the curves had never seen
passed with plenty of room: the worst point used 40% of its allowed error. One more part
(`buf_4`) varies too much to store this simply and keeps its rough estimate.
