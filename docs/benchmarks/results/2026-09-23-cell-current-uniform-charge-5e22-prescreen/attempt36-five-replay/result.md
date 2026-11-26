# Attempt 36 five-failure replay (September 23, 2026)

Offline replay with `saved_replay.rs` (no ngspice). Limit for every check: 1 µA.

| Condition | Attempt 36 (CHGTOL 6.25e-23 uniform, ITL4 1000) | Attempt 32 traces (CHGTOL 5e-22/5e-22/2.5e-22), revision-14 comparator |
| --- | --- | --- |
| 13/0/2 | smooth 1.624 µA (levels 1/2) | valid; smooth 0.068 / 0.212 µA |
| 35/0/1 | jump amplitude 1.299 µA (levels 0/1); one-sided 0.866 | valid; jump amplitude 0.288 / 0.852 µA |
| 42/0/0 | one-sided 1.409 / 1.412 µA, amplitude 1.706 / 1.707 µA | valid; smooth 0.451 / 0.293 µA, jumps < 0.01 µA |
| 64/0/2 | smooth 1.075 µA (levels 1/2) | valid; raw 0.300, smooth 0.133 µA |
| 81/1/0 | smooth 1.018 / 1.066 µA | valid; smooth 0.312 / 0.219 µA |

52/0/0 and 55/0/2 validate in attempt 36 (worst 0.297 µA raw; 0.627 µA smooth).
Jump values came from temporary test-only instrumentation
(`temporary-jump-instrumentation.patch`), removed afterwards; the source file was
restored byte-identically. Replay outputs: `replay.jsonl`, `jump-replay.jsonl`,
`attempt32-replay.jsonl`.
