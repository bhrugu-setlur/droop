# Sizing a full calibration on the uneven grid (October 24, 2026)

Status: proposal for a user decision. Nothing here authorizes a run or a
retention change. Evidence: [uneven-grid-pilot-results.md](uneven-grid-pilot-results.md).

## Grid the pilot supports

On each cell's axes, neighbours a factor 2 apart from the minimum slew up to
about 320 ps and from the minimum load up to about 32 fF, then the existing
uniform-sixths points above. A factor 4 failed at NAND2 slews 20-160 ps and
flip-flop loads 8-16 fF. With the inverter blend fix (`8bb0e61d1`, below)
every graded factor-2 check passed: 96 of 96, six skipped. For the frozen
10 ps-1.5 ns slew range this gives about 10, 20, 40, 80, 160, 320, 507, 755,
1003, 1252, 1500 ps (11 points); the load axis is similar, about 11 points
per cell. The model is a tensor grid,
so this is about 11 x 11 = 121 conditions per event instead of 49.

## Size

| | Calibration 54 (7 x 7, +8 ns) | Uneven grid (about 11 x 11, +16 ns), estimate |
| --- | --- | --- |
| Conditions | 4,116 | about 10,200 |
| Requests | 37,044 | about 91,500 |
| Distinct simulations | 13,020 | about 32,000 |
| Raw traces | 148.9 GiB (12.3 MB each) | about 410-450 GiB (pilot: 13.9 MB each) |
| Wall time, 4 workers | 13.4 h (3.7 s per simulation) | about 2-10 days |

The time range runs from calibration 54's average per simulation, scaled for
the longer window, to the pilot's 26.6 s per simulation; the pilot sat in the
hard fast-slew, light-load corner, which is where most added points are.
Free space is about 55 GiB.

## What has to change first (no runs)

- Code: a new calibration-grid type with these axes, longer axis limits
  (currently 7), library size caps and a new model format version. Prediction
  already weights by physical position between grid points, so the blend rule
  itself is unchanged.
- Inverter phase blend: fixed for knots that round onto a phase end
  (`8bb0e61d1`); all 336 saved outer-twelfths predictions regenerate
  byte-identically; independent code review approved.
- Storage, one of:
  1. Amend the retention rule for this calibration: once a condition
     validates and its compact model row is saved, delete its raw traces but
     keep decks, streams, proofs, raw hashes and records (ngspice is
     deterministic, so raws can be regenerated under an approved run).
  2. An external drive large enough for about 500 GB of evidence.
- Failures: the pilot lost 3 of 145 conditions at fast, light corners (one
  solver abort, two precision failures). A tensor model needs every
  condition, so a full run needs a reviewed plan for such points, for example
  a recorded, approved recovery recipe for exactly those coordinates.
- Window: +16 ns covers the inverter and NAND2. MUX2 and flip-flop currents
  stay 0.40 and 0.91 nA above their matched controls at +16 ns. Either a
  small long-window probe on those cells sizes their window first, or the
  calibration documents their final current as unsettled.

## Recommended order

1. Done: the inverter blend fix.
2. User decisions: storage (1 or 2), the failure policy, and the MUX2 and
   flip-flop window.
3. Implement the new grid type and model format with tests, then a frozen
   full-calibration plan with resources, contract and checkpoint, before any
   run approval.

## User decisions (October 24, 2026)

- Storage: delete a condition's raw traces after it validates and its compact
  row is saved, keeping decks, streams, proofs, hashes and records (recorded
  as a retention amendment in AGENTS.md).
- Failures: the full run records failures and continues; a separate, reviewed
  rerun with more careful simulator settings then covers only those points
  before the model is built.
- Window: measure MUX2 and flip-flop settling first with a calibration-only
  long-window probe on those cells, under the pilot's review and approval
  steps.

## Window decision (October 25, 2026)

After the [settling probe](settling-probe-results.md), the user chose to keep
the +16 ns window for every cell ("Keep +16 ns"). No window up to +48 ns
settles every MUX2 and flip-flop event, and +48 ns made the same simulations
about 2.5-3 times as long. The pilot's anchors 2x apart passed every graded
check at +16 ns, including MUX2 and the flip-flop. Calibration and held-out
references use the same window, so the MUX2 and flip-flop final current is
the measured current at the end of that window; the calibration documents it
as not fully settled and claims nothing about the settled static current.

## Run speed (October 25, 2026)

The pilot's slow simulations were mostly an environment effect, not the
decks. 177 pilot decks are byte-identical to calibration 54 decks apart from
the stop time (35 instead of 27 ns); they took a median 11.2 times as long
(7.3-19.4). Calibration 54 ran as a launchd `Interactive` job; every job since
October 19, including the pilot and the probe, ran as `Background`, which
macOS keeps on this M1 Pro's two efficiency cores, shared by four workers.
Concurrent development checks may have added to it. Results are unaffected
(ngspice is deterministic); only times are.

So the 2-10 day range above is too pessimistic at its upper end: at
calibration 54's speed, scaled for the +16 ns window, 32,000-36,000 distinct
simulations (the upper figure with 12-13 load points per cell) need about
two days on four workers. The full calibration's job
should run as `Interactive`, like calibration 54, and its estimate should be
confirmed by the run's own early progress. The probe's 2.5-3 times longer
simulations at +48 ns were measured under the same `Background` setting as
the pilot, so that comparison stands.

## Grid decision (October 25, 2026)

The user chose the pilot-supported grid with two extra clock-buffer loads
("Add 64, 128 fF for clock buffer"), so no neighbouring points are more than
a factor 2 apart where the pilot measured spacing:

- Slew, every cell (11 points): 10, 20, 40, 80, 160, 320 ps, then the existing
  uniform-sixths points 507, 755, 1003, 1252, 1500 ps (rounded here).
- Load, every cell: 0.5, 1, 2, 4, 8, 16, 32 fF, then the existing
  uniform-sixths points of that cell above 32 fF; the clock buffer adds 64 and
  128 fF before its first sixth (255 fF). Inverter, NAND2 and flip-flop have
  12 load points, MUX2 13 and the clock buffer 15.
- 11,418 conditions (inverter 264, NAND2 1,056, MUX2 3,432, clock buffer 330,
  flip-flop 6,336), 102,762 requests.
