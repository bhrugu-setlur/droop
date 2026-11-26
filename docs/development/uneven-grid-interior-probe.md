# Fast-slew interior probe (calibration only, November 2026)

Status: done, and the [result](uneven-grid-interior-probe-results.md) is rule 3. This
plan was fixed before any point was simulated. Independent code review passed on
round 3 at `450acdb8b`, and the user approved the exact run. The user chose this step
on November 1 after the [timing study](uneven-grid-timing-study.md). This probe
changes no model, limit or held-out record, and its points are not held-out data.

## Question

How often does model `3cc94429` fail between its nodes where the grid is a factor 2
apart in slew? Calibration rows cannot say: hiding a node makes the gap 4x, and no
close check hides a slew below 507 ps. The pilot's 96 of 96 passes lie on grid lines
of five events, so they say nothing about a point inside a cell in both axes.

## Design

Each point sits at the geometric centre of one model cell, on both axes.

- Slew cells: 10-20, 20-40, 40-80, 80-160 and 160-320 ps, so 14.1, 28.3, 56.6, 113.1
  and 226.3 ps.
- Load cells: every load cell of that cell type, 11 to 14 of them.
- Coverage: about 12 events at each position (one slew cell and one load cell),
  so each cell type gets the same power. Inverter, NAND2 and clock buffer use all
  their events (2, 8, 2). MUX2 uses every second and the flip-flop every fourth, by
  the fixed rule `(i + s + l) mod m == 0`: `i` is the event's place within its cell
  type, `s` and `l` are the cell positions, and `m` is 2 or 4.

| Cell type | Events per position | Load cells | Points |
| --- | --- | --- | --- |
| Inverter | 2 | 11 | 110 |
| NAND2 | 8 | 11 | 440 |
| MUX2 | 12 | 12 | 720 |
| Clock buffer | 2 | 14 | 140 |
| Flip-flop | 12 | 11 | 660 |
| All | | | 2,070 |

The rule uses no held-out error, and every event is sampled. The choice of fast
slews does follow the blind spot above, which is a fact about the grid. The three
held-out failures raised the question, and that is disclosed here. Geometric centres
differ from every consumed held-out coordinate, and a test enforces this.

## Run

Same recipes, window, checks and limits as the uneven calibration, with two changes:

- Comparison revision 15 from the main pass, the decision the
  [timing study](uneven-grid-timing-study.md) reached for future reference runs.
- Each case record keeps how far the row lies from the raw trace, as held-out
  references do. This adds one check: a point whose row and raw fall on opposite
  sides of the timing noise floor is invalid.

Failed conditions are recorded and not retried. Each validated condition saves its
row and then removes its three switching raws. Control raws stay.

Size, from the full calibration's recorded call times, which barely change with
slew or load: 18,630 requests, 7,308 distinct simulations, about 6.7 h on four
workers, or about 8.2 h with that run's measured overhead. The job must run as
`Interactive`, on AC power, lid open. Control raws and records should use about
17 GiB, so no evidence has to be removed first. The launch floor is 56 GiB free, with
a 16 GiB reserve instead of the standard 32 GiB.

That floor is an estimate, not a bound. Nothing in the code limits invalid conditions,
whose switching raws stay, and the run's 512 GiB cap exceeds the disk. So a separate
guard checks free space every minute and sends this run's exact process SIGTERM, the
clean stop, below 8 GiB free. That ends the run early and consumes its label. A large
write between two checks could still leave an incomplete summary.

## Grading

Predict each point with the production model and grade it with the acceptance
comparison and allowances. A test holds the grader to `Model::predict`: activity and
every timing mark agree to the bit at 336 points of the real model.

The reference is the saved row, not the raw trace, because keeping raws would need
about 90 GiB. So every rate here describes comparisons with saved rows. Each case
record keeps the point's row-to-raw residuals at the finest level, the one the row
holds: `discontinuous_signatures[2]`, with timing residuals `r` for t10, t50 and t90
and the integrated residual `q`. A raw reference would move both a metric's error and
its allowance, so a graded point is near the limit if the gap between error and
allowance is at most:

| Metric | Largest move in error plus allowance |
| --- | --- |
| Integrated shape | `1.2 q` |
| Total or excess energy | `1.98 q` |
| Averaged current | `1.2 q / 10 ps` |
| Timing mark `k` | `r[k] + 0.1 (r[t10] + r[t90])` |

Endpoints have none, because rows keep them. A point is also near the limit if its
row's activity is within `q` of the 0.02 fC noise floor or of the baseline-dominated
threshold, because its timing class could differ on the raw trace. As a scale, the
largest timing residual in the fresh set was 4.1% of an allowance (1,005 marks).

Each point takes one of three results:

- Failed: the comparison says mismatch, or the model gives no prediction (a blend
  error). A mismatch includes a quiet prediction of an active reference, which fails
  with no metric over its allowance.
- Passed: the comparison says pass.
- Not graded: the condition was invalid in the run, the comparison reports an invalid
  reference, or the comparison returns an error.

Points touching a filled model node are reported separately and left out of the rate
and the coverage. Four points do, so 2,066 count.

Timing failures also get the timing study's breakdown (exposed, straddled,
cancellation). If at least 20 fail, its rules apply here: plateaus need 80% exposed,
the blend needs 50% straddled with transport alone missing.

## Decision rules, fixed now

A cell type is covered if at least 90% of its counted points are graded and at least
half of the counted points in each of its slew cells and load cells are graded. A slew
or load cell with no counted point is a gap. If any cell type is not covered, the
result is inconclusive: rules 1 to 3 do not apply, and the gaps go to the user by event
and position.

Otherwise the rate `r` is each cell type's failed share of graded points, weighted by
its share of the 84 events.

1. `r` up to 0.2%: no evidence the fast cells need more nodes. At that rate 336 points
   have about a 50% chance of a clean set. A new held-out set then becomes a fair
   question for the user, on this probe's rate and the fresh set's.
2. `r` over 0.2% and concentrated: more nodes are worth sizing where the failures sit.
   Concentrated means that in every cell type with a failure, at least 60% of its
   failures sit in one slew cell or one load cell.
3. `r` over 0.2% and spread out: more nodes in a few places will not fix it. Stop and
   take that to the user.

Apply the rules at two extremes as well: every near-limit failure counted as a pass,
and every near-limit pass counted as a failure. If either gives a different rule from
the saved-row result, report that rule's outcome as not settled. The near-limit points
can then be re-simulated with raws kept, under a new approval.

## Limits

- The points cannot enter the model as they stand. The model is a tensor grid, so a
  new slew needs every load. Adding all five new slews would take about 5,190
  conditions and about 23 h, plus a fresh held-out set.
- Slow-slew, light-load cells are out of scope, and that is where held-out case 110
  sat (630.83 ps, 3 fF). The probe does not measure them.
- One point per cell measures near the middle only.
- Failures may cluster by event, so the rate is a description and not a precise
  estimate.
