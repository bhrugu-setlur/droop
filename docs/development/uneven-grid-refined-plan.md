# Refined grid: plan (November 3, 2026)

Status: plan, fixed before any simulation. The user chose option A of the
[sizing note](uneven-grid-refined-sizing.md) ("ok go wth option A"): closer slews and
loads across the whole grid, as the [closer-load pilot](uneven-grid-closer-load-pilot-results.md)
measured. Calibration only; no held-out data is made or read here.

## Grid

- `CalibrationGrid::UnevenRefined`, selected only by
  `input-manifest-r2-calibration-uneven-refined.json` (`8182cf60`). That file is the
  uneven-grid manifest with two changes: the grid name `uneven_refined_v1` and the request
  limit 286,848 (31,872 conditions x 9).
- Axes: the uneven axes with the geometric midpoint `sqrt(x_i x_(i+1))` added in each of
  the five factor-2 slew cells (10 to 320 ps) and in every load cell. 16 slews; 23 loads
  (inverter, NAND2, flip-flop), 25 (MUX2), 29 (clock buffer). 31,872 conditions.
- Uneven nodes keep their exact values. Old slew index `s` becomes `2 s` up to 320 ps and
  `s + 5` above; old load index `l` becomes `2 l`. 20,454 nodes are new: an odd slew
  index below 10, or an odd load index. The new fast slews are the interior probe's slews.
- Profile: the uneven-grid calibration profile, derived the same way on the new inputs
  (`uneven-refined-calibration-policy.json`). Same recipes, window, limits and time grids.
  Tests require every request of an uneven node to render a byte-identical deck on both
  grids (all 84 events at five nodes, and every node of one event per cell type; all
  102,762 in the ignored test `every_uneven_node_renders_the_same_decks_on_the_refined_grid`),
  and the same time grid for every event.
- No new node is within 0.1% on both axes of any point of the four consumed held-out sets
  (test).

## Run

- Route `calibrate-refined-grid`, policy `uneven-refined-new-node-policy.json`, rung `n`:
  exactly the 20,454 new nodes, each with its nine requests. The 11,418 uneven rows are
  not rerun; they join at assembly.
- Recipe: the calibration recipe, with events compared by revision 15 (corner step ends),
  as in the interior probe, both closer pilots and the November 1 decision for future
  sets. Revision 15 changes only which conditions validate, not the saved rows.
- As in October: failures are recorded and the run goes on; each validated condition's
  row is saved and read back, then its three switching raws are removed with a
  removal record. Control raws stay.
- Size, from rendering every request (ignored test `refined_new_node_deck_counts`):
  184,086 requests, 61,362 switching decks (none shared) and 2,292 distinct control
  decks, so 63,654 simulations. At 4.07 to 4.95 s each, 72 to 88 h: 3.0 to 3.7 days.
- Storage: about 36.5 GiB kept with no failures (2,292 control raws at October's 14.4
  MiB each, plus about 4.3 GiB of records and rows at October's 0.215 MiB per condition).
  Each invalid condition also keeps its three switching raws, about 40 MB; 150 invalid
  conditions, above October's and the probe's rates (50 to 120 expected), add 6 GiB.
  Launch floor 66 GiB: 42 for the run, the disk guard's 8, 12 for other use of the shared
  disk over 3.7 days, 4 of margin. The guard stops the run at 8 GiB free.
- The run's storage budget reserves about 407 GiB of its 512 GiB cap with no failures,
  so it stops, blocked, after about 750 scattered invalid conditions (3.7%), against about
  2,100 (18%) in October (test `refined_reservations_leave_room_for_about_750_invalid_conditions`).
- Protocol: launchd job `Interactive`, `caffeinate -i -s`, on AC power with the lid open
  for the whole run; clean sparse build checkout; review record, contract, run checkpoint
  and the user's approval of the exact run first.
- If it stops early, the saved rows are kept. Running the rest needs a small remainder
  policy and assembly support for a stopped source, made only if that happens.

## After the run

1. Failed-point reruns: the October ladder's recipes (rungs a, b, c), each compared by
   revision 15, on the run's invalid conditions. The list exists only after the run, so
   that policy is a separate small change with its own review. It reads this run's
   summary (about 157 MB) with the refined cap, not the uneven grid's 128 MiB.
2. Assembly: route for the refined model (format 6), written during the run. Each of the
   11,415 measured uneven rows is read under the uneven inputs and its own source profile,
   then enters unchanged at its mapped node, after a check that its event, slew and load
   are bit-identical there; the summary keeps each row's source. New rows come from the
   run and its reruns. Any condition still unmeasured, including the three October fills,
   is filled by the October 28 rule (adjacent loads at the same slew; on the first or last
   load, adjacent slews), now from closer neighbours. Format 6 needs a wider per-event row
   count than the one byte formats 1 to 5 use (refined events have 368 to 464 rows), with
   a round-trip test. The October main pass was compared by revision 14 and the new rows
   by revision 15; the summary states this. The new-node policy names the October model
   (`3c726c32`) as its source; nothing checks that at run time, and assembly checks every
   source by hash.
3. Model checks, calibration rows only, no simulator:
   - Node check: at each of the interior probe's 2,058 validated points, now new nodes
     with byte-identical decks (test), the new row has the probe row's current and
     endpoints.
   - Off-node check: the refined model at the closer-load pilot's 581 validated anchors,
     each at the centre of a refined fast cell, and at the closer-slew pilot's 569
     validated anchors, mid-slew on load nodes, graded as the probe was. Their node checks
     are now uneven nodes and are left out.
   - Rule, fixed now: if the node check is exact and at most 3% of the graded anchors fail
     (the closer-load pilot's 2.1% at its targets, plus one point in a hundred), the next
     step is a short slow-slew probe (320 to 1,500 ps cells, still unmeasured), then a new
     held-out design. Otherwise the failures are brought to the user first.
4. A new held-out set comes only after the model is frozen, with its own design, the
   independent contract check and the user's approval of the exact run. For scale: even
   at the pilot's estimate of about 0.1% per point, all 336 points of a set pass only about
   70% of the time (0.999^336).

## Limits

- The pilots measured the fast-slew cells only. Nothing here measures slow-slew cells.
- The model check reuses pilot rows that sit next to hard points, so it is a check of the
  build and of those spots, not a grid-wide rate.
