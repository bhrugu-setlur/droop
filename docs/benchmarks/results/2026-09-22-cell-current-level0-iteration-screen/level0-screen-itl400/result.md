# Level-0 crash screen at ITL4=400, plus event 18 follow-up (September 22, 2026)

Bounded local diagnostic; no label, admission or official result. All 2,268 level-0
decks (756 conditions x event/initial/final control) were generated from attempt 32,
rewriting only CHGTOL (6.25e-23 C) and ITL4 (400). The 288 overlapping attempt-34
decks match apart from ITL4, and their raw numeric data is identical. 6 workers,
same 120 s / 1 MiB / 16 MiB caps; inputs verified unchanged; slowest call 7.2 s.

- 2,267 / 2,268 completed. Only failure: event 18/2/0 level 0, `Timestep too small`
  at 8.75 ns on `v_in_s#branch` (same pattern as event 10).
- Follow-up `target/event18-iterations/`: 18/2/0 level 0 completes at ITL4 600, 800,
  1000, 2000 and 5000; all 81 event-18 decks (3 levels) complete at 1000 and 2000
  (165/165). All 180 cross-limit output pairs are numerically identical, and event-18
  level-0 outputs at 1000 match those at 400.
- Event 10 (target/event10-all-slews) also completes 81/81 at ITL4 1000.

Not covered: levels 1 and 2 of events other than 10 and 18, and current-comparison
validation. Completion is not validation.
