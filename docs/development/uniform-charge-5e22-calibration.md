# Equal 5e-22 C charge tolerance at all levels

The provisional profile
`fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-5e22-provisional.json`
has SHA-256 `bf58a418e406354edee1ca189162d59d109c83b180a211f741c507ac1fcfc151`.
Its sole JSON change from the uniform-charge profile (`95f407c1…`) is:

```json
"charge_tolerances_c": [5e-22, 5e-22, 5e-22]
```

Against attempt 32's subfeature profile (`ef39acd1…`, 5e-22 / 5e-22 / 2.5e-22 C),
only the finest level's charge tolerance changes. Levels 0 and 1 render
byte-identical decks. ITL4 stays at the default 100, as in attempt 32. The
revision-14 comparison, timestep and voltage levels, Gear integration, inputs,
models, recording, numerical pass limits, two workers, the 120-second child
limit and all byte/sample/call caps are unchanged.

## Evidence

- Attempt 36 (uniform 6.25e-23, ITL4 1000) validated 751/756. It failed 13/0/2,
  35/0/1, 42/0/0, 64/0/2 and 81/1/0 by 1.02–1.71 µA. All five pass under attempt
  32's traces (worst 0.07–0.85 µA).
- A seven-condition sweep of uniform charge tolerance (1.25e-22, 2.5e-22 and
  5e-22) passed all seven only at 5e-22. The seven were those five plus 52/0/0
  and 55/0/2, which attempt 32's unequal schedule failed.
- A full-inventory prescreen re-simulated all 2,268 level-2 decks at 5e-22; all
  completed. It reused attempt 32's unchanged level-0/1 traces. The production
  comparator validated **756/756**. The closest margin is 0.999 µA at 18/0/1,
  and 22 conditions exceed 0.9 µA.

See the [retained diagnostic record](../benchmarks/results/2026-09-23-cell-current-uniform-charge-5e22-prescreen/).
Judgements used the test-only `POWERSCOPE_REPLAY_CHARGE_OVERRIDE`. It was checked
two ways: it exactly reproduces the attempt-36 replay, and it refuses mismatched
decks. The runner is unaffected. This is a prediction, not an official result:
the full native calibration remains the measurement, and held-out accuracy is
not established.
