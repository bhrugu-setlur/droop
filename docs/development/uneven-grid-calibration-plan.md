# Uneven-grid full calibration: implementation plan (October 25, 2026)

Status: plan. Decisions are in [full-calibration-sizing.md](full-calibration-sizing.md)
(storage, failures, window, grid). Nothing here authorizes a run; the frozen
run plan, contract, checkpoint and the user's exact-run approval come last.

## Steps

1. Grid and inputs. A new `CalibrationGrid` selected only by a new exact input
   manifest. Per-cell axes from a fixed rule: factor-2 ladders from each axis
   minimum (6 slews to 320 ps, 7 loads to 32 fF), continued while the next
   doubling stays below the first uniform sixth above the ladder, then the
   uniform sixths above the ladder (the 7 x 7 grid's exact values). Slew 11
   points; load 12, 13 or 15 by cell. The tensor is no longer square, so grid
   shape, canonical cases, invocation inventory (11,418 conditions, 102,762
   keys) and index bounds become per cell.
2. Profile. A calibration profile derived in code from candidate54 with the
   pilot's -8 to +16 ns window and +15 to +16 ns final average, for this grid
   only.
3. Model format 5. Per-event tables with their own axis lengths, the same
   physical-weight blend and inverter phase blend, row and byte caps scaled
   per row.
4. Calibration route. Pilot-style failure recording (contained timeouts, the
   exact solver-abort transcript, numerical failures; failed decks are never
   relaunched), raw deletion after a condition validates and its compact row
   is saved, with `raw-removal-manifest.json`, and resource limits sized from
   the pilot. The launch job runs as launchd `Interactive`.
5. Failed-point rerun with safer simulator settings, for exactly the recorded
   points, reviewed before use.
6. Model build, then a fresh held-out set for this grid, frozen with the model
   and saved predictions before any reference is generated.

Each step gets focused tests; the full check and one independent review come
at the end of each code step that is ready to merge.

## Progress

- Steps 1-3 implemented (October 25): `CalibrationGrid::UnevenFactorTwo`,
  `input-manifest-r2-calibration-uneven-grid.json` (then `df2189c7`), policy
  `uneven-grid-calibration-policy.json` and module `uneven_grid`, model
  format 5. The manifest's calibration limits (600 s per call, 10 days, 48 MiB
  raw, 128 GiB attempt) are provisional until step 4 sizes them. Candidate54's
  event-34 coordinate overrides name other points on this grid, so every role
  keeps its default recipe here; points that fail go to step 5. A complete
  format-5 model takes about 4 GB of memory to parse (32 GB available).
  Review round 1 found that the ordinary calibration admission accepted the
  new profile and that a test-only midpoint diagnostic assumed a square grid;
  both fixed (`d94bdd29d`), round 2 approved.
- Step 4 implemented (October 25): route `calibrate-uneven-grid`
  (`--inputs` uneven manifest, `--base-inputs` fine-grid manifest,
  `--profile` candidate54), admission `try_new_uneven_calibration` (exact
  derived profile, inputs and review; every other admission refuses them).
  - Failures are recorded and the run continues exactly as in the pilot:
    contained timeouts, the exact solver-abort transcript and numerical
    failures; a repeat of a failed deck is recorded, never relaunched. Any
    other failure stops the run. Outcomes: `UNEVEN_CALIBRATION_CANDIDATE`
    (every condition validated; format-5 model), `..._FINISHED_WITH_FAILURES`
    (every request answered, some conditions invalid; no model) or
    `..._BLOCKED`.
  - Rendering all 102,762 decks (`uneven_grid_deck_matrix`) gives 35,448
    distinct decks: 34,254 switching decks, none shared between conditions,
    and 1,194 static-control decks, each shared by up to 77 conditions. So
    after a condition validates, its compact row is saved as
    `rows/condition-NNNNN.bin` and read back from storage and checked, then
    each of its three switching raws is checked against its recorded hash
    through a descriptor anchor on the native output prefix, its removal
    record `raw-removals/call-NNNNNN.json` is written, and the raw is moved
    without replacement into `retired-raws/`, checked again and only then
    removed. A file swapped in is never removed; it stays in `retired-raws`
    and the run stops. Control raws (1,194 files) and failed
    conditions' raws stay. A later request for a deleted deck is a hard stop.
    `raw-removal-manifest.json` beside the raws lists every removal, from a
    prepaid 32 MiB credit, synced and read back; the summary binds its hash.
    A crash leaves at most a record whose raw still exists or sits in
    `retired-raws`, never a removal without a record. A raw removed whose
    directory sync then fails is listed with `removal_sync_failed`, keeps
    its reservation and stops the run. Retirement uses macOS's exclusive
    rename; elsewhere it refuses.
  - Limits (manifest `4ab6dd85`): 600 s per call, 10 days, 48 MiB raw,
    256 KiB per stream and record (measured maxima 21 KB and 3.8 KB; model
    chunks follow the 256 KiB cap), 512 GiB of worst-case reservations.
    Replaying the run through the budget gives 215.6 GiB with no failures.
    An invalid condition keeps its three switching raws (144 MiB), so the cap
    stops the run, blocked, after about 2,100 invalid conditions (18% of
    11,418); a failed control deck can invalidate up to 77 conditions. Actual
    disk use is expected near 60-80 GB.
  - The launch job (preparation, not code) runs as launchd `Interactive`.
- Full run r2-2 finished with failures (October 28): 11,390 validated, 28
  invalid. Step 5 implemented: [failed-point rerun](uneven-grid-failed-point-rerun.md),
  route `rerun-uneven-grid`, three ordered stricter switching recipes over
  exactly those 28 conditions.
- Step 5 ran (October 28): the ladder fixed 22 of 28; comparison revision 15
  and the corner-step rerun fixed three NAND2 points; 11,415 validated.
- Step 6, model: [assembly](uneven-grid-model-assembly.md), route
  `assemble-uneven-model`, rows from the five sources and three neighbour
  fills by a fixed rule. The held-out set for this grid comes next.
