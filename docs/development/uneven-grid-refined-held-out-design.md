# Refined model held-out set (design, November 9, 2026)

Result (November 10): PASS, 336 of 336; model `34d48aab` promoted; see
[uneven-grid-refined-held-out-results.md](uneven-grid-refined-held-out-results.md).

Status: design. The user asked for it on November 9 ("yes") after the
[refined model probe](uneven-grid-refined-probe-results.md) gave rule 1. On the two known
misses below the user chose a fix first ("collaborate with fable 5.1 to fix the model at those
points. if you can't confidently find a solution then leave them out"). A fix qualified and
was adopted as model format 7 ([uneven-grid-refined-miss-fix.md](uneven-grid-refined-miss-fix.md)),
so nothing is left out. Nothing here authorizes a run. The run still needs the draw, code, the
pre-check, saved predictions, code review, its contract, the independent contract check and
the user's approval of the exact run.

## Fixed

- Model `34d48aab` (`uneven-refined-aligned-model-20261109-r2-1`, format 7: the rows of
  `4ed25c8d` with the run-consistent lobe-aligned blend), refined inputs `8182cf60`, their
  recipes and window (-8 to +16 ns).
- Model accuracy allowances in `compare_curves`.
- Reference checks: those of the October 30 set (the October 21 precision rule, the
  1.25 nA control limit, the 2 ps timing gate, the held-out floors and budgets), derived
  from the refined calibration profile. Corner steps are compared by revision 15 in the
  main pass and in every retry rung, as decided on November 1; the October 30 set's
  invalid point came from leaving it out. Retry ladder `a`, `b`, `c`, at most 16 conditions.
- Shape: 336 conditions, two slews by two loads per event, each at the centre of one
  refined model cell. Predictions are saved with a hash index before any reference.

## Points

Each event gets its own cells. Using the same cells for every event, as the four earlier
sets did, cannot keep away from the probe: at best 6 MUX2 and 12 flip-flop points would sit
in a cell the probe or the closer pilots already measured for that event.

For each event, pick one fast slew cell (10 to 320 ps, cells 0 to 9) and one slow slew cell
(320 to 1,500 ps, cells 10 to 14), and one light load cell (below 32 fF, cells 0 to 11) and
one heavy load cell (32 fF up). All four cells of the rectangle must be clean:

- no probe point or closer-pilot anchor of that event inside the cell or on its edge;
- no point of the four consumed held-out sets inside the cell or on its edge;
- no corner that is a filled node or validated only on a rerun rung (78 such nodes).

Each point sits at the cell's geometric centre on both axes, as in the probe, so the probe's
rate is the forecast. Each event has 1,432 to 4,406 clean rectangles.

The draw: list an event's clean rectangles in (fast, slow, light, heavy) cell order and take
the one at index `SHA-256("droop refined held-out v1|34d48aab3d368452573ddc7c3e896345eff35f7c656a1be352108642c0d42764|<event id>")`,
read as a big-endian integer, modulo their count. The text first named model `4ed25c8d`; it
names the adopted model since the model changed, before any draw was computed. This rule is
fixed before the draw is computed, so no one picks the points. The draw has not been
computed. Format 7 keeps every measured row, so the clean rule's hard nodes are unchanged.

### Draw (November 9)

Computed after the rule above was committed (`28f20754c`), by `draw.py` in
`target/uneven-refined-held-out-design-20261109-r1`: `draw.json` `afe6deb1`, 336 points.
Every slew cell is used, 4 to 11 events in each fast cell and 13 to 24 in each slow cell, at
15 distinct slews. Load cells 0 to 23 except 22 appear. The script re-checks that no point's
cell holds a probe point or closer-pilot anchor of its event, and that no corner is a hard
node. (Its pre-check list uses the first draft's corners; the policy's list is the
odd-load corners below, from `make_precheck.py`.) Events 40 and 58 fell outside their former miss
regions (40: 34 and 1,121 ps; 58: 12 and 1,121 ps). That is chance, not a choice.

## The known misses

Calibration showed two places where model `4ed25c8d` missed at every load: event 40 at 1,252
to 1,500 ps (t10, 1.45 times its allowance) and event 58 at about 190 ps (t90, at its limit).
A fair draw would have put one of them in the set about 23% of the time. The user chose to try
a fix first. Format 7 passes both, and the plan's fixed rules, so the draw covers every cell.

Still known, and not left out:

- Inverter event 0's t90 at three closer-pilot anchors (190 and 269 ps, up to 1.18 times), a
  different mechanism that format 7 does not change. Those cells are already out under the
  clean rule.
- Hide-one checks that format 7 newly fails, 51 of 82,507: 42 MUX2 event 29 averaged currents,
  7 NAND2 event 2 t90s and 2 NAND2 event 3 shapes. Most were near their limits before. These
  predict nodes from neighbours twice as far apart as the model's, so they overstate real errors.
- The fix was designed after seeing these calibration points, so this held-out set is its
  first independent test.

## Pre-check

As on October 30, but on this grid: one calibration node per event at a corner of its
cells, simulated with every raw kept and replayed through every reference check the run
will apply, revision 15 included. Each node is the corner with an odd load index, so a new
refined node that validated in the new-node run, which is the policy's source: even events on
the lower slew node of their fast, light cell, odd events on the upper slew node of their
slow, heavy cell. (The first draft named the lower and upper corners; those can be October
nodes, which that source does not hold.) Policy `uneven-refined-precision-check-policy.json`,
rung `p`: the refined calibration recipe and revision 15, every raw kept. A check on the real
new-node run confirms all 84 validated there. 756 requests but 621 simulations (identical decks
run once), about 40 to 55 minutes, about 9 GiB kept. If any fails, the failures go to the user
before any held-out point is used.

### Pre-check result (November 9)

Run `uneven-refined-precheck-20261109-r2-1`, attempt `-p`, contract `6e3e857d`, executable
`334ab56b` built clean from `be6373886`. Launched 21:07 UTC, complete at 21:54 UTC: summary
`cacf3e7b`, 84 of 84 validated, 621 simulations, 2,436 bound files and 621 raws (9.03 GiB)
match their hashes, nothing deleted. The replay through the refined held-out policy
(`69f8d166`, revision 15 included) passed all 84 (`replay.jsonl` `975bc1a7`), so the rule gives
`rule_frozen_unchanged`: the policy is kept as it is. Largest gated share 1.09% (averaged
current); largest adjacent timing difference 5.1 fs, 0.26% of 2 ps; largest static control
0.73 of its 3e-17 C limit. 15 reported-only static activity checks exceed their ceilings (at
most 1.87 times, events 53, 57 and 65); they are not gated. Evidence review r1 (Opus 5.5):
accepted, replay and both scripts reproduced byte for byte. Records:
`target/uneven-refined-precheck-preparation-20261109-r1` and
`target/uneven-refined-precheck-analysis-20261109-r1`. This is calibration evidence about the
reference checks only; it says nothing about model accuracy.

## Size

- 336 conditions, 3,024 simulations (the event and both controls at three levels), about
  6 to 7 h; the October sets took 6.1 h.
- Every raw is kept: about 44 GiB. Launch floor 117.0 GB (109.0 GiB): October's
  arithmetic with the refined runs' largest raw (28,547,354 bytes) and these predictions.
  About 91 GB is free after the pre-check, so space must be freed before launch.
- Code: a held-out set for the refined model, its prediction export, reference policy,
  contract kind and preparation route, then code review and the contract check.

## Odds

Under model `4ed25c8d` the probe's rate was 0.179%, at which a set of 336 has no failure about
55% of the time. Under format 7 the probe has no failure in 1,675 graded points, but those
points were used to design the fix, so they overstate it; hide-one failures fell from 1,736 to
1,504. The chance of a clean set is probably better than 55%, by an amount these data cannot
measure. A reference that stays invalid after retries would also stop a pass.
