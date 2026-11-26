# EDFXTP1: the eleven remaining attempt 32 failures

Status: diagnosis only. No limit, rule or setting is changed here, and no remedy is
chosen. Attempt 32 stays blocked and sealed.

## What attempt 32 found

[Attempt 32](../benchmarks/results/2026-09-16-cell-current-native-calibration-r2-32/result.md)
ran all 756 conditions: 742 validated, 14 invalid. Offline replay of its retained traces
reproduces all 14 under its own profile. Under the approved but unapplied
[unmatched jump alignment](unmatched-jump-alignment.md) profile `91e1934d…`, a replay of all
756 conditions gives 745 validated and 11 invalid: it fixes CLKBUF16 35/0/2 and EDFXTP1
50/0/1 and 50/1/1, changes no other condition, and applies an alignment in only 6 of the
1,512 level-pair comparisons.

The remaining 11 are all EDFXTP1 (flip-flop), all at the slowest or second-slowest input
slew, and all new evidence: no earlier attempt ran a flip-flop condition.

## Five classification failures

`fast current cluster is not an isolated jump` for 52/0/0, 52/0/1, 56/0/0, 70/0/0 and
70/0/1. The replica detector finds one wide cluster in four of them:

| Condition | Level | Cluster span | Steps | Sign alternation | Largest step | At an input corner |
|---|---|---:|---:|---:|---:|---|
| 52, 0, 0 | 2 | 1.16 fs | 8 | 0.29 | 1.84 µA | yes |
| 52, 0, 1 | 2 | 1.19 fs | 6 | 0.40 | 3.30 µA | yes |
| 56, 0, 0 | 0 and 1 | 1.07 fs | 5 | 0.50 | 2.88 µA | yes |
| 70, 0, 1 | 1 | 7.42 fs | 2 | – | 1.07 µA | no |

These are not attempt 31's trapezoidal ringing, where the current reversed sign on about 95%
of steps. Here the alternation is 0.29–0.50 and the steps mostly advance in one direction:
a fast, monotone transition that takes slightly longer than the 1 fs a jump is allowed. The
three corner cases exceed 1 fs by 7–19%. (70/0/0's cluster is found by the production
aggregate-step supplement, which the replica does not cover.)

## Six shape failures

`smooth current difference` for 55/0/2, 65/0/1, 70/0/2, 78/0/0, 78/1/0 and 82/0/2; 55/0/2
also fails a jump one-sided difference. Each failure is one localized spot, away from the
anchored input corners, where the current changes very fast. Measured on the retained traces,
excluding 200 fs around each input corner:

| Condition | Level pair | Difference there | After the best local shift | Shift |
|---|---|---:|---:|---:|
| 55, 0, 2 | 0/1 | 3.73 µA | 1.13 µA | 0.5 fs |
| 55, 0, 2 | 1/2 | 2.52 µA | 1.72 µA | 0.9 fs |
| 65, 0, 1 | 0/1 | 1.10 µA | 0.39 µA | 0.1 fs |
| 70, 0, 2 | 0/1 | 2.08 µA | 2.08 µA | 0.0 fs |
| 70, 0, 2 | 1/2 | 8.44 µA | 2.22 µA | 0.2 fs |
| 78, 0, 0 | 1/2 | 1.60 µA | 1.09 µA | −2.4 fs |
| 78, 1, 0 | 1/2 | 1.10 µA | 0.92 µA | −4.1 fs |
| 82, 0, 2 | 1/2 | 1.17 µA | 0.76 µA | −1.6 fs |

At every one of these spots all three levels take extremely small steps, 0.01–0.6 fs, far
below each level's maximum step of 62.5–250 fs. The simulator's own error control is driving
them, because the flip-flop's internal switching produces a near-discontinuity. The levels
resolve that feature at times differing by a fraction of a femtosecond to a few femtoseconds,
and its apparent amplitude also differs between levels (for example 70/0/2 has a steepest step
of 5.08, 4.79 and 10.41 µA at levels 0, 1 and 2).

Aligning the feature in time removes most, but not all, of the mismatch: 4 of the 8 level
pairs fall below the 1 µA limit, and 70/0/2 barely moves. So these are not purely timing.

## Why the approved rule does not reach them

Unmatched jump alignment applies when exactly one level classifies the feature as a jump.
At these spots no level does: the transition spans more than the 1 fs jump support at every
level, so it stays raw everywhere and is compared point by point at its unshifted time.

## Common cause

All 11 failures, and the CLKBUF16 case, come from the same thing: the cells contain internal
transitions that are faster than the 1 fs window the comparison treats as instantaneous, but
not instantaneous in the trace. Refining the maximum step does not help, because the step size
there is already set by the simulator's error control, not by the level.

## Tighter solver tolerances are ruled out

The attempt's decks already run far tighter than ngspice's defaults: `reltol` 1e-5 against a
1e-3 default, `chgtol` 5e-22 against 1e-14, and `trtol` 1, which disables the truncation-error
relaxation entirely.

Local diagnostic, September 20, 2026 (`target/flipflop-tolerance-diagnostic`, no attempt label
and no evidence claim): the 33 decks of the eleven failing conditions were re-run with
tightened tolerances.

- Uniform 10x tightening (`reltol` 1e-6, `abstol` 1e-13, `vntol` 1e-7): all 33 aborted with
  `doAnalyses: TRAN: Timestep too small ... trouble with node "v_in_de#branch"` around
  0.6–0.7 ns, long before the 10 ns event. No usable trace.
- Tightening `reltol` alone to 1e-6, leaving `abstol` and `vntol` at the attempt's values: all
  33 aborted the same way.
- Control: one unmodified archived deck re-run through the same harness completes with no
  simulator output and reproduces the archived trace's 88,418 samples exactly, so the harness
  is sound and the aborts come from the tolerance change.

So the current settings are at the edge of what ngspice 47 solves for this flip-flop. A
tighter-tolerance attempt would not converge, and cannot be used to test whether these fast
features converge.

## Open questions for a decision

1. Tighter solver tolerances are ruled out, as measured above.
2. Should time alignment extend to fast features that no level classifies as a jump? That
   would address the shape failures whose aligned residual is already under 1 µA, but not
   70/0/2, and it is a wider change than the approved rule.
3. Should the 1 fs jump support change? A value chosen from these failures would be tuned to
   the errors; any change needs an independent basis.
4. Is 745 of 756, with 11 documented flip-flop failures, an acceptable calibration outcome?
   That is a contract question, not a numerical one.
