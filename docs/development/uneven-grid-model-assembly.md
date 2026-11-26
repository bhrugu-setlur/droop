# Uneven-grid model assembly (plan step 6, October 28, 2026)

The full calibration and its reruns validated 11,415 of 11,418 conditions.
The user decided (October 28) to fill the three conditions no recipe
validated, (23,2,4), (34,5,9) and (34,6,14), from neighbours when building the
model. This note fixes how, before any held-out data for this grid exists.

## Sources and selection

`fixtures/cell-current/uneven-grid-model-assembly.json` names five terminal
summaries by label and hash, in order: the full calibration
`uneven-calibration-20261025-r2-2` (`a4ca9acf`), ladder rungs `-a`, `-b`,
`-c` of `uneven-rerun-20261028-r2-1` (`45a77638`, `1d85550e`, `117a4bc2`)
and the corner-step rung `uneven-corner-rerun-20261028-r2-1-d` (`431d5f86`).
Each condition takes its row from the first source, in that order, that
validated it. Rows are each source's `rows/condition-NNNNN.bin`, read only
through its summary's hash binding and parsed under that source's own profile
identity. A row holds only the finest trace's resampled current, endpoints
and raw hash, so rows from rerun recipes enter the same table unchanged.

## Fill rule

A condition no source validated is filled from its two measured neighbours on
one axis of its event's grid: the adjacent loads at the same slew, or, when it
sits on the first or last load, the adjacent slews at the same load. Both
neighbours must be measured rows, never fills. The fill is the model's own
format-5 blend (quantile transport) of the two rows with the physical axis
fraction as weight, which is the model's prediction at that point from a
table without the node. That blend is a staircase of thousands of small
steps, more knots than a row may hold, so the row stores exactly the event's
grid times, each with the blend's average over its cell (halfway to each
neighbouring grid time). The summary records each fill's weight and the
stored row's difference from the blend. Its raw hash field is a fill identity
hashed from the case and both neighbours' raw hashes. The policy states the
three fills; code derives them from the rule and refuses any other list:

| Condition | Axis | Neighbours |
| --- | --- | --- |
| MUX2 (23,2,4) | load | (23,2,3), (23,2,5) |
| clock buffer (34,5,9) | load | (34,5,8), (34,5,10) |
| clock buffer (34,6,14), last load | slew | (34,5,14), (34,7,14) |

Method check (calibration rows only, before any held-out data): rebuilding
measured nodes next to the three fills from their own two neighbours
(ignored test `fill_methods_leave_one_out_on_measured_neighbours`), the
quantile blend missed the clock buffer's measured current by 3-13% of peak
and 0.6-8% of charge, against 6-35% and 0.8-35% for a pointwise average. For
the MUX2 it missed the peak by more (20-57% against 11-21%) and the charge by
slightly less (2-5% against 2-5.5%). The model's own blend is used for all
three. These figures are the expected size of a fill's error.

## Output

Route `assemble-uneven-model` runs no simulator. It writes the format-5 model
(profile identity: the uneven-grid calibration profile) as 1 MiB chunks under
`scratch/cell-current-models/<label>/library/`, and a summary binding the
policy, the five source summaries, each condition's source, each fill's
neighbours and weight, the model hash and every chunk. Filled rows are
interpolations, not references; the held-out design states how predictions
near them are reported. No accuracy or held-out claim follows from assembly.

A dry run of the route's code on the retained records (ignored test
`the_retained_sources_assemble_into_a_model_with_three_fills`) took 11,390
rows from r2-2, 18, 2, 2 and 3 from rungs a-d and filled three; model
`3cc94429`, 947.5 MB, about 50 s and 5 GB of memory. Stored fills differ
from their blends by at most 7.9 µA (MUX2, 0.1% of charge) and 12-16 µA
(clock buffer, under 1% of peak).

Assembled October 28 as `uneven-model-20261028-r2-1` from a clean build of
`0fea8ff7f`: model `3cc94429` (947,526,737 bytes, 904 chunks), summary
`3c726c32`, identical to the dry run.
