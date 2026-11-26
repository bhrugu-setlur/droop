# Grid-delivery check 1 (November 10, 2026)

Result: PASS. Droop matched converged ngspice on all 42 gated nodes of the frozen grid-delivery
deck, within week-one's droop tolerance for both the peak droop and every 1 ps waveform sample.
Design and frozen rules: [grid-delivery-design.md](../../../development/grid-delivery-design.md).

## Run

- Deck `fixtures/grid-delivery/deck-1.cir` (`7049eef9805d015db8b51b724e798781887084c9ec22c9cedc663c91ac11dc2c`):
  an 8 × 8 RC mesh with 16 current sources taken from saved predictions of the accepted
  cell-current model `34d48aab`, covering all five cells.
- The deck, rules and comparison test were committed first (`791fcc749`, test disabled). The
  reference was then made once from that commit, 16:22–16:24 UTC. The run command refused to
  start unless git showed no tracked changes; untracked local test inputs were present (see
  STATUS.md). `run-record.json` does not itself record that check.
- Reference `fixtures/grid-delivery/reference-1.json`
  (`50363a288f64623275ed736f0a2024f6677c2a81373b73f0e80be446129fdef6`): ngspice 47, 862,966
  computed points (52.8 s). The half-step run (962,728 points) agreed within 2.4e-10 V at every
  sample and 8.9e-11 V at every minimum, against a 1 µV limit, so the reference is valid. No
  warnings; empty error output.
- Droop: backward Euler, 1 ps steps, 3,001 samples. The only change to the test after the
  reference existed was removing its `ignore` line.

## Outcome

- 42 of 64 nodes are gated (droop at least 10% of the largest). The largest droop is 14.58 mV at
  `n7_3`; the smallest gated droop is 1.51 mV.
- Peak droop: largest error 52 µV, against a 292 µV tolerance at the same node; at most 0.21 of
  the tolerance on any gated node.
- Waveform: largest error 71 µV at `n7_3` (1,371 ps); at most 0.243 of the tolerance on any gated
  node. Before the reference existed, Droop-only runs had estimated 0.20 and 0.24.
- Peak time, reported only: median error 0.3 ps, largest 1.2 ps; 40 of 42 gated nodes are within
  1 ps. Week-one's stricter 1 ps timing rule, which this check does not use, would fail the other
  two.

Files: `report.txt` (every node), `run-record.json` (identities, run times, raw-file hashes),
and ngspice's output for both runs. The 949 MB of raw files stay outside git, in
`target/grid-delivery-reference-20261110/raw` of the `cell-current-inputs` checkout.

## What this supports

Droop delivers the accepted model's current curves into its RC solver and matches converged
ngspice within week-one's droop tolerance on this synthetic grid and these 16 sources. The deck
follows the model's curves within small time shifts from spreading instant jumps (at most
0.13 ps, in one source; see the design note). It does
not show accuracy on a real chip grid, with package inductance, for other cells or activity
patterns, or the speed of large runs.

## Simple Explanation

Droop and a trusted circuit simulator solved the same test grid, loaded by 16 real cell-current
curves. Droop's voltages matched at every checked point, using at most a quarter of the allowed
error. The limits were fixed before the simulator's answer existed.
