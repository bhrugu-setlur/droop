# Refined model: trying to fix the two known misses (November 9, 2026)

Status: plan, with its rules fixed before any candidate is graded. Calibration only: no
simulator runs and no held-out data is read. On November 9 the user chose: "collaborate
with fable 5.1 to fix the model at those points. if you can't confidently find a solution
then leave them out" (the question in
[uneven-grid-refined-held-out-design.md](uneven-grid-refined-held-out-design.md)).

## The misses

From the [refined model probe](uneven-grid-refined-probe-results.md) and the model check:

- event 40, 1,370 ps: t10 77.6 ps late against 53.6 ps (1.45x), at 2.4 and 77.6 fF;
- event 58, 190 ps: t90 21.85 ps early against 21.79 ps, at the probe point and at 12
  closer-pilot anchors from 2 to 171 fF.

In both, the prediction's mark lies outside the range of its four corners' marks
(event 40: corners -325 and -296 ps, prediction -254 ps; event 58: corners 81 and 118 ps,
prediction 80 ps). Moving the corners' marks directly (transport) would miss by 20.7 and
3.6 ps. The prediction has less activity than the weighted mean of its corners (0.6% and
3%). Why the blend does this is the question.

## Work

- Claude Fable 5.1 diagnoses the misses independently from exported curves
  (test `refined_point_dump`, 189 saved points of events 40, 58, 24 and 0) and proposes
  general blend changes with Python prototypes.
- Claude Opus 5.5 implements candidates in Rust as test-only blends and grades them on all
  the evidence below.
- At most four candidates are graded, and all are reported.

## Evidence

All against the refined model's rows, with each candidate blend in place of production:

1. Probe: the 1,675 graded probe points.
2. Model check: the 1,150 closer-pilot anchors.
3. Hide-one on the refined model's own rows: each node predicted from its neighbours one
   step either side (slew, load and both), as in the
   [timing study](uneven-grid-timing-study.md). Hiding a node doubles its cell, so on the
   refined grid most of these checks have anchors 2x apart. They are reported as close
   (every hidden axis's anchors at most 2.5x apart) and wide. These rows were not used to
   find the misses, so this is the out-of-sample test.

## Rules, fixed now

A candidate is confident only if all of these hold, compared with production on the same
data:

1. The three failed probe points and the 12 event-58 anchors pass.
2. No probe point or model-check anchor that passes now fails.
3. Hide-one, close and wide separately: total failed checks do not rise, timing failures do
   not rise, and no check (averaged current, shape, energies, endpoints, t10, t50, t90)
   fails more than 10% more often, counting a rise of 3 checks or fewer as noise.
4. Stored rows are returned unchanged at nodes, and every existing test passes.
5. The change is general (no rule for one event or cell), and its mechanism is written down.

If more than one candidate qualifies, take the one with the fewest failures over 1 to 3,
then the simpler one.

- A candidate qualifies: it is proposed as the model's blend. That needs a new model format
  (same rows, new blend), code review, and a regrade of the probe and model check. The
  held-out design then uses the new model and leaves nothing out.
- None qualifies: the held-out design leaves both places out and names them as known misses
  (option 1).

## Limits

The probe and model check found these misses, so passing them is not independent
evidence; rule 3 is. Hide-one checks predict rows from rows, so they share the rows'
resampling, and anchors twice as far apart overstate real errors.

## Result (November 9, 2026)

Three candidates were graded; all are reported. Test-only code at `5ceecdbb5` and the
commit after it; outputs in `target/refined-miss-study-20261109` (`eval/`, with
`evaluate.py`). Production regraded byte for byte against the saved probe and model-check
grades. Hide-one has 82,608 checks: 101 touch a fill and are skipped, and the 82,507 graded
are all close.

| Candidate | Rule 1 | Probe failed | Model check failed | Rule 2 (fixed, broken) | Hide-one failed | Timing | Rule 3 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Production | | 3 | 20 | | 1,736 | 342 | |
| Split staircase | pass | 1 | 5 | fail (20, 3) | 2,630 | 109 | fail: shape 117 to 1,310 |
| Lobe-aligned (Fable, A) | pass | 1 | 9 | fail (20, 7) | 1,570 | 114 | pass |
| Run-consistent lobe-aligned (Fable, A4) | pass | 0 | 3 | pass (20, 0) | 1,504 | 147 | pass |

- Mechanism (Fable, rounds 1 and 2, `fable/report.md` and `fable/round-2/report.md`): each
  mark sat beside a baseline crossing that the two slew corners reach at slightly different
  activity fractions. The blend pairs rows by activity fraction, so between those fractions
  one row's positive charge cancels the other's negative charge. Activity is lost there and
  the mark crosses a flat stretch. Aligning the rows' lobe ends before pairing removes the
  cancellation. A's broken points were lobes built from different sign runs (MUX2 event 29:
  a bump in one row against a dip in the other). In each active row (positive weight and
  activity) A4 keeps the sign runs of at least 0.2% of its activity; a smaller run joins the
  kept run before it, or the first kept run when none is before it, and kept runs of one sign
  that then touch merge. When at least two rows are active and every active row has the same
  sign pattern of at least two kept runs, each run's end moves to the rows' timing-weighted
  mean before pairing; otherwise it is production. Fable's
  spec also tried coarser thresholds, but at 0.2% every kept run is major, so the 0.2% step
  always decided (independent review r1, P2); the code states the one rule.
- A4 qualifies. Probe failures 3 to 0, with the largest worsening of any check 0.19 of an
  allowance. The model check's three left are inverter event 0's t90, a separate mechanism
  (tail share), and no worse. Hide-one: 283 checks newly pass and 51 newly fail (42 MUX2
  event 29 averaged current, 7 NAND2 event 2 t90, 2 NAND2 event 3 shape). The 51 were
  mostly marginal before (median 0.97 of an allowance), and the worst is now 1.41. Total
  signed charge and energy equal production's.
- Limits: A4 was designed after seeing where A failed on the same data, so rules 2 and 3 are
  not independent evidence for A4. The held-out set is. The lobe decision is discrete: inside
  a cell it is fixed, but on a cell edge (some weights zero) it can differ from the cell's,
  so predictions can step at edges, which production's do not.

Next, under the rules above: make A4 the refined model's blend (a new model format with the
same rows), regrade the probe and model check through it, then code review. The held-out
design then uses that model and leaves nothing out.

## Adopted (November 9, 2026)

A4 became the refined model's blend as model format 7: the same rows, with fills made by
format 7's own blend. Code `94c7fa86d`, with code review (Claude Opus 5.5) round 1 fixes in
`ce97d618d` and round 2 wording fixes in `ecb3cb66d`, applied exactly as given and not
re-reviewed. Round 1 found that the threshold ladder never acted: every kept run is at least
0.2% of its row's activity, so the 0.2% step always decided. The code and the policy now state
that one rule, with no change in output. `tools/check full` passed.

- Assembled from a clean build of `ecb3cb66d` (executable `5829fddf`), route
  `assemble-refined-aligned-model`, label `uneven-refined-aligned-model-20261109-r2-1`. Model
  `34d48aab` (2,639,451,099 bytes), summary `932c26dd`, policy
  `uneven-refined-aligned-model-assembly.json`. No simulator ran. Every measured row equals
  model `4ed25c8d`'s; 8 of the 11 fill rows differ, refilled with format 7's blend. Records:
  `target/uneven-refined-aligned-model-preparation-20261109-r1`.
- Regrade through the model's own prediction path (`eval/format7`): the same results as the
  A4 grading above. Probe 0 of 1,689 failed; model check 3 of 1,150 (inverter event 0's t90,
  unchanged); hide-one 1,504 failed; rules 1 to 3 hold. It differs from the A4 grading only at
  two probe points next to refilled nodes, which still pass.

The held-out design uses model `34d48aab` and leaves nothing out
([uneven-grid-refined-held-out-design.md](uneven-grid-refined-held-out-design.md)).
