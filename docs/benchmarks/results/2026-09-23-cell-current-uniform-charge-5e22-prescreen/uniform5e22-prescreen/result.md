# Uniform CHGTOL 5e-22 full-inventory prescreen (September 23, 2026)

Bounded local diagnostic; no label or official record. All 2,268 level-2 decks (756
conditions x event/initial/final control) were re-simulated from attempt 32 with only
level-2 CHGTOL changed 2.5e-22 -> 5e-22 (ITL4 100 unchanged): 2,268/2,268 completed,
slowest 76.6 s. Levels 0 and 1 reuse attempt-32 traces, whose decks are identical under
uniform 5e-22. Judged by the production comparator (`saved_replay.rs`, subfeature profile
with the test-only `POWERSCOPE_REPLAY_CHARGE_OVERRIDE=5e-22`; every saved deck matched its
rendered deck byte-for-byte).

**Result: 756 / 756 validated.** Closest to the 1 µA limit: 18/0/1 0.999, 42/0/2 0.984,
47/2/0 0.981, 27/1/0 0.980, 65/0/2 0.972. 22 conditions exceed 0.9 µA; 55 exceed 0.8 µA.

Prediction, not an official result: an official run needs a bound profile, clean build,
review and checked admission. It assumes the runner's traces reproduce these diagnostic
traces exactly, as all earlier exact-reproduction checks did. Level-2 raw traces were
deleted after this analysis; `execution.json` and `replay-all.jsonl` are retained.
