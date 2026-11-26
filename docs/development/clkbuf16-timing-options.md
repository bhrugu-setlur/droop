# CLKBUF16 falling, minimum slew, maximum load: rule options

Status: proposal for a user decision. Nothing here changes a limit or a
comparison. Any chosen option needs an amendment, an offline replay of retained
traces and a new calibration attempt.

## What fails

Condition 318 (event 35, slew 0, load 2) failed attempt 28 (Gear-2) with
`smooth current difference exceeds its inclusive budget`: 1.7554 µA between the
middle and finest levels against the 1 µA limit
([failure diagnostic](../benchmarks/results/2026-09-13-cell-current-native-calibration-r2-28/failure-diagnostic.json)).
Attempt 31 (damped trapezoidal) also failed this condition. Attempt 32 uses the
same decks as attempt 28 and is expected to fail it again.

The cause is a small bump about 79.89 ps after the event origin: the current
(about −248.4 µA) rises by about 2 µA and relaxes over roughly 10 fs. The
simulator's own error control sets the step sizes here (0.4–1.5 fs), not the
level's maximum step (62.5–250 fs), so the three levels do not converge
on its sub-femtosecond timing:

| Level (maximum step) | Bump onset after origin | First rising interval | Peak rise |
|---|---:|---:|---:|
| 0 (250 fs) | 79.8938 ps | 0.556 fs | 2.64 µA |
| 1 (125 fs) | 79.8948 ps | 0.673 fs | 2.33 µA |
| 2 (62.5 fs) | 79.8956 ps | 1.531 fs | 1.59 µA |

Levels 0 and 1 resolve the rise within the 1 fs jump support and record a jump.
Level 2 takes one 1.531 fs step, so it records none. The unmatched feature then
falls to the pointwise shape check, which compares a rise at two times about
1 fs apart.

Measured on the retained level 1 and level 2 traces (window 79.80–80.00 ps;
the raw values reproduce the production figures):

| Measure | Level 1 vs 2 | Level 0 vs 1 |
|---|---:|---:|
| Raw pointwise difference | 1.755 µA | 2.633 µA |
| After the best single shift (±3 fs search) | 0.490 µA at 1.15 fs | 0.381 µA at 1.14 fs |
| Absolute charge difference | 6.0e-21 C | 6.9e-21 C |

The existing residual-charge limit is 1e-19 C, and the existing jump time
tolerance is 100 fs. Timing accounts for most of the mismatch, and the charge
involved is about 17 times below the existing charge limit.

## Options

1. **Align unmatched fast features in time (recommended).** When one level
   records a jump that the paired level does not, align that single feature by
   the best shift within the existing 100 fs jump time limit, then apply the
   unchanged 1 µA pointwise shape check. This extends the existing timing
   alignment (revision 8 raw-excursion timing) to features wider than the 1 fs
   support. It adds no new number, and a jump is already held to the same time
   and amplitude limits. This case would pass at 0.49 µA. Risk: a real shape
   error near a timing landmark could be shifted away. The unchanged amplitude
   check and the 100 fs bound limit that.

2. **Local charge test.** Accept a pointwise excess confined to at most 100 fs
   if its absolute charge difference is within the existing 1e-19 C limit.
   This is justified because the power grid responds to charge on picosecond
   scales. Risk: short alternating ringing (about 2.4 µA over 20 fs is about
   5e-20 C) would also pass this check if the cluster classifier, which is
   unchanged, did not reject it first. That makes this option looser than
   option 1.

3. **Widen the jump support from 1 fs to 2 fs.** This is the simplest code
   change, but the value would be chosen from this failure (1.531 fs). That is
   tuning a limit to an error. Not recommended.

4. **Keep the rule.** Record this condition as a known calibration failure.
   Calibration then cannot report all 756 conditions validated.

## After a decision

Implement the chosen option under a new exact profile. Replay the retained
attempt 28, 31 and 32 traces offline and report every condition whose outcome
changes: cases that newly pass, and confirmation that the known trapezoidal
failures stay rejected. Then review it and run a new full calibration attempt.
Held-out acceptance stays separate and unchanged.
