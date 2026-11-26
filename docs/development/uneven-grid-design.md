# Uneven calibration grid and longer settling window (design, October 23, 2026)

Status: direction approved by the user on October 23, 2026 ("ok i approve of
this design decision. proceed"), after the calibration-only experiment in
[outer-cell-interpolation-experiment.md](outer-cell-interpolation-experiment.md).
This document plans a calibration-only pilot. It changes no frozen profile,
model, limit or acceptance evidence. The outer-twelfths held-out results are not
used to choose anything here; the outer-twelfths set is spent for acceptance.

## Decision

1. Replace the evenly spaced 7 x 7 slew/load grid with an uneven grid that puts
   points closer together at fast slew and light load, and further apart at
   slow slew. Every cell's legal slew range is 10 ps to 1.5 ns; loads start at
   0.5 fF and end between 167 fF and 1.53 pF.
2. Lengthen the post-event window so heavy-load currents settle before the
   final-current average is taken (now +7 to +8 ns of a -8 to +8 ns window).
3. Run a small calibration-only pilot first to choose the spacing and window.
   Then freeze a new calibration design, run it, build and freeze a new model,
   save its predictions, and test it on a new, unseen held-out set.

## Evidence (calibration data only)

- Hide-one checks spanning the fastest slew cell (10 to 507 ps, predicting
  258 ps) pass 74/336; the slowest-slew end passes 335/336; light load passes
  274/336. Log-coordinate blend weights made results worse.
- Heavy-load tails at +8 ns: inverter and NAND2 decay with time constants of
  0.5 to 0.75 ns and need about 2 to 4 ns more to fall below 0.1 nA. MUX2 and
  the flip-flop show small, nearly flat offsets of a few hundred pA at heavy
  load that the pilot must measure directly. The clock buffer settles.

## Pilot

Events, first proposal (one or two per cell, ranked by calibration low-end
misses and heavy-load tails): inverter 1, NAND2 3 and 5, MUX2 12 and 10,
flip-flop 42, clock buffer 34. Refined below.

Coordinates per event:

- Slew ladder at ratio sqrt(2): 10, 14.1, 20, 28.3, 40, 56.6, 80, 113, 160,
  226, 320 ps, at minimum load (0.5 fF).
- Load ladder at ratio sqrt(2) from 0.5 fF to 32 fF (13 points) at 10 ps slew.
- Heavy load: the two heaviest current grid loads at 10 ps, 755 ps and 1.5 ns,
  with the window extended to +16 ns.

Each condition keeps the standard protocol (three levels, switching plus both
controls), so references pass the same validity checks as calibration.

Analysis: hide each ladder point and predict it from neighbours at ratio 2
(one step either side) and ratio 4 (two steps), graded by the acceptance
comparison. The largest passing ratio sets the grid spacing at each end.
For heavy loads, record when the tail falls below 0.1 nA; that sets the
window. Expected size: about 7 events x 30 conditions x 9 requests, roughly
1,900 requests, or about 8 hours at the recent native rate. Fewer events can
shorten it.

Scope refinement (October 23): five events (inverter 1, NAND2 3 and 5, MUX2
12, flip-flop 42). The clock buffer settles and has few low-end misses; MUX2 10
repeats MUX2 12's pattern. Every pilot condition uses the longer window, which
avoids per-condition windows and records settling everywhere. Per event: 11
slew-ladder points at 0.5 fF, 12 further load-ladder points at 10 ps, and 6
heavy-load points (two heaviest grid loads at 10 ps, 755 ps and 1.5 ns):
29 conditions, 145 in all, 1,305 requests (three levels, switching and both
controls). Only 795 decks are distinct, so with four workers the run is
expected to take one to two hours.

## Implementation steps

1. Done (`7925d5d04`): macOS returns EPERM when a process group's only member
   is the retained, exited leader. Cleanup now treats that as nothing left to
   signal; any live member still fails closed. A real-process test reproduces
   the recovery run's first stopping error without the fix.
2. Done (`ab7cff84f`): pilot conditions: new case kinds (pilot switching and its two controls)
   with explicit physical slew and load values and indices up to 16, so pilot
   data can never be mistaken for calibration or held-out data. A fixed,
   hash-pinned list of the 145 conditions in order.
3. Done (`ab7cff84f`): pilot profile, derived in code from the candidate54
   calibration profile (not copied, so every hash-keyed recipe still applies
   through the base identity); only the
   five pilot events change, with analysis window -8 to +16 ns on the same
   8 ps grid and the final-state average over +15 to +16 ns. Deck rendering
   and time-grid checks already take the window from the profile. Size the
   per-call raw byte cap from candidate54's largest raw files plus the
   longer tail at each level's maximum step.
4. Done: pilot route `probe-uneven-grid-pilot` (`--profile` is the candidate54
   calibration profile), label `uneven-grid-pilot-20261023-r2-1`, contract
   `245ec633`, deck matrix `1c579838` (1,305 requests, 795 distinct decks,
   510 identical static controls reused within the attempt), 8 h, 48 MiB raw,
   64 GiB storage. Every other admission refuses a pilot profile. Follows the
   fixed-list probe pattern (`five_case_probe`):
   frozen deck matrix, admission bound to the exact profile, matrix and
   contract, the existing runner, supervisor and resource limits, and a
   calibration-only result that never builds or publishes a model.
   Rerun (user choice, October 23): the first label stopped on one 120 s
   stall. Label `uneven-grid-pilot-20261023-r2-2`, contract `437063cf`, same
   deck matrix: 600 s per call and 12 h in total. A call that only exceeded
   its limit (process group verified gone) or failed numerically is recorded
   and the others continue. Later requests for that deck are recorded as
   `not_rerun_failed_deck`, never launched again. Any other failure still
   stops the pilot. Outcomes: `PILOT_COMPLETE`, `PILOT_FINISHED_WITH_FAILURES`
   (every request ran or was recorded, each of the 795 decks launched once)
   or `PILOT_BLOCKED`.
   That rerun stopped at the same point: ngspice exited with "Timestep too
   small" after 143 s, which was neither a timeout nor a numerical trace
   failure. Second rerun (user choice, October 23): label
   `uneven-grid-pilot-20261023-r2-3`, contract `bc2c8111`, same matrix and
   limits. It also records an ngspice exit whose whole stderr is the batch
   transcript of a transient `Timestep too small` abort (that line, then `run
   simulation(s) aborted`, with only blank lines and the fixed batch trailer)
   as `solver_aborted` and continues. Any other stderr line, such as a file or
   resource error or another convergence message, and any other crash still
   stop it. The reported failure detail is now the error that stopped the
   attempt.
5. Done (October 24): read-only analysis at `cf50498df`; results in
   [uneven-grid-pilot-results.md](uneven-grid-pilot-results.md).
6. Done: r2-3 ran to `PILOT_FINISHED_WITH_FAILURES` (142 of 145 validated);
   independent evidence review round 1 required changes (settling baseline,
   unsupported decay claims, factor-2 wording, replay wording), round 2
   approved.
7. Next (user decision): the grid spacing and window for the full
   calibration, given that factor-2 spacing passed where graded, the inverter
   production blend fails on close fast slews, and MUX2 and flip-flop currents
   are unresolved at +16 ns. Then plan the full calibration.
