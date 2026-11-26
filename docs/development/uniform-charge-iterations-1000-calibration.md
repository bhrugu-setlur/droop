# Iteration limit 1000 at the uniform charge tolerance

The provisional profile
`fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-iterations-1000-provisional.json`
has SHA-256 `ed5cfdedaa8de9a6919bf36a8851a8000f8cbf93376fa9612a13c69a30ac9e26`.
Its sole JSON change from the ITL4=200 profile (`850388e7…`) is:

```json
"transient_iteration_limit": 1000
```

Charge tolerance stays 6.25e-23 C at all levels. Timestep and voltage levels,
Gear integration, inputs, models, recording, revision-14 comparison, numerical
pass limits, two workers, the 120-second child limit, the total attempt ceiling
and all byte/sample/call caps are unchanged.

## Evidence

Attempt 34 (ITL4=200) stopped at event 10 / slew 2 / load 0, level 0, with
`Timestep too small` at 8.75 ns on `v_in_s#branch`. Bounded local diagnostics
([record](../benchmarks/results/2026-09-22-cell-current-level0-iteration-screen/)),
built from attempt-32 decks with only CHGTOL and ITL4 rewritten (byte-identical to
every overlapping attempt-34 deck apart from ITL4):

- All 81 event-10 decks (three levels, event and both controls): ITL4=200 fails
  only 10/2/0 level 0; 400 and 1000 complete 81/81.
- All 2,268 level-0 decks at ITL4=400: 2,267 complete. The only failure is event
  18 / slew 2 / load 0 with the same message, time and node.
- Event 18: 18/2/0 level 0 completes at 600, 800, 1000, 2000 and 5000; all 81
  event-18 decks complete at 1000 and 2000.
- Wherever a deck completed under more than one limit, the numeric raw data is
  identical (including all 288 overlapping attempt-34 level-0 traces), so the
  larger limit only rescues stalled steps. 1000 leaves margin above the observed
  600 minimum. The slowest diagnostic call took 14.6 s.

Not covered: levels 1 and 2 for events other than 10 and 18, and current
comparisons for the rescued conditions. Completion is not validation; the full
calibration remains the measurement.

## Binding

The exact profile has its own parser, runtime and admission binding, inherits the
preceding comparison flags and charge tolerances, and requires the simulator to
report `itl4 = 1000`. All 6,804 rendered decks differ from the ITL4=200 profile
only at `itl4=200` versus `itl4=1000`; the preceding review record does not admit it.
