# Event 10 all-slew convergence diagnostic (September 22, 2026)

Bounded local diagnostic; no label, admission or official result. All 81 event-10
decks (9 conditions x event/initial/final control x 3 levels) were generated from
attempt 32 by rewriting only CHGTOL (6.25e-23 C at all levels) and ITL4. The ITL4=200
decks reproduced all 54 attempt-34 decks that ran byte-for-byte. 243 ngspice calls,
4 workers, 120 s / 1 MiB stream / 16 MiB raw caps; inputs verified unchanged after.

- ITL4=200 (current profile): 80/81 completed. Only failure: event 10/2/0 level 0,
  `Timestep too small` at 8.75 ns on `v_in_s#branch`, reproducing attempt 34 exactly.
  10/2/1 and 10/2/2 complete (10/2/1 was only canceled in attempt 34).
- ITL4=400: 81/81 completed. ITL4=1000: 81/81 completed.
- Every call that completed at more than one setting has identical numeric raw data;
  all 54 slew 0/1 decks at 400 and 1000 are identical to attempt 34's raw data.
  Slowest call 8.5 s.

Completion is not validation: current refinement comparisons for 10/2/x under the
new setting were not run, and events 11-83 were not screened.
