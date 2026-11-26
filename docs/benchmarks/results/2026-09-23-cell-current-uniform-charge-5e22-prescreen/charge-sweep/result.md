# Uniform charge-tolerance sweep on seven key conditions (September 23, 2026)

Bounded local diagnostic; no label or official record. 189 ngspice calls: attempt-36
decks (ITL4 1000) with only CHGTOL rewritten, uniform at all three levels, for
13/0/2, 35/0/1, 42/0/0, 64/0/2, 81/1/0, 52/0/0 and 55/0/2 (event + both controls x 3
levels). All calls completed. Judged by the production comparator through
`saved_replay.rs` with the new test-only `POWERSCOPE_REPLAY_CHARGE_OVERRIDE`; sanity
checks: the override at 6.25e-23 reproduces the attempt-36 replay exactly, and a
mismatched value is refused as "saved deck differs".

Worst compared current difference (limit 1 µA); FAIL shows the failed check:

| Condition | 6.25e-23 (attempt 36) | 1.25e-22 | 2.5e-22 | 5e-22 |
| --- | --- | --- | --- | --- |
| 13/0/2 | FAIL smooth 1.62 | 0.55 | 0.26 | 0.07 |
| 35/0/1 | FAIL jump amplitude | FAIL jump amplitude | FAIL 1.53 smooth + one-sided | 0.29 |
| 42/0/0 | FAIL jump one-sided | 0.63 | 0.58 | 0.45 |
| 52/0/0 | 0.30 | 0.95 | 0.94 | 0.42 |
| 55/0/2 | 0.78 | 0.88 | FAIL jump one-sided | 0.83 |
| 64/0/2 | FAIL smooth 1.07 | 0.92 | 0.87 | 0.30 |
| 81/1/0 | FAIL smooth 1.07 | 0.27 | 0.62 | 0.89 |

Only uniform 5e-22 passes all seven. Attempt 32's per-level 5e-22/5e-22/2.5e-22 failed
52/0/0 and 55/0/2, so equal charge tolerance across levels appears to matter more
than tightness. Not tested: the other 749 conditions under uniform 5e-22.
