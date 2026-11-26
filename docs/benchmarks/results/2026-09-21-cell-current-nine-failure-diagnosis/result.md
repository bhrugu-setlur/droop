# Remaining nine calibration failures — September 21, 2026

## Finding

The 747/756 result is an offline replay of attempt 32 using comparison revision 12,
profile `34203ef00e88c8d4ea9848e86ede04a187f58622a20577894895271f3f8fed5c`.
The original native attempt remains 742/756 and BLOCKED. These are reference
consistency checks, not held-out model accuracy results.

Replayed the nine failed conditions through the production parser, controls and
refinement comparator. All nine failures reproduced. All use `sky130_fd_sc_hd__edfxtp_1`:
data or enable transitions, rather than clock transitions. Eight use minimum slew
(index 0, fastest edge); one uses middle slew (index 1). The earlier eleven-failure
note incorrectly called these the slowest slews.

The main remaining problem is the choice of timing landmarks for very sharp
current features. Six conditions have a strong timing-alignment lead, a seventh
is borderline, and two require separate corner/jump investigation. This is not a
proven ngspice device-model defect or a demonstrated bug in Droop's RC solver.

## Exact production failures

Condition notation is `event/slew-index/load-index`. Levels 0/1/2 are progressively
finer simulator settings. The current limit remains 1 microamp (µA).

| Condition | Failing levels | Production smooth error (µA) | Local shift diagnostic residual (µA) |
|---|---|---:|---:|
| 52/0/0 | 1/2 | 2.100 | about 2.09 across the corner |
| 55/0/2 | 0/1; separate 1/2 jump failure | 1.015 | 0.870; jump failure remains |
| 65/0/1 | 0/1 | 1.104 | 0.339 |
| 70/0/0 | 0/1, 1/2 | 1.017, 1.127 | 0.281, 0.447 |
| 70/0/1 | 0/1 | 1.260 | 0.534 |
| 70/0/2 | 0/1 | 1.222 | 0.419 |
| 78/0/0 | 0/1 | 1.244 | 0.432 |
| 78/1/0 | 1/2 | 1.156 | 0.998 — borderline |
| 82/0/2 | 0/1, 1/2 | 1.060, 1.095 | 0.443, 0.567 |

The shift diagnostic preserves waveform amplitudes and searches a constant shift
of ±30 fs at 0.02 fs spacing within ±2 ps of each actual production error peak.
It evaluates both one-sided values at the union of shifted and unshifted knots.
Offsets that reduce the internal-feature errors range from 0.02 to 7.40 fs in
magnitude. These deliberately error-minimizing shifts are diagnostic only:
they do not respect every production landmark or prove the full condition passes.
In particular, 78/1/0 contains reconstructed jumps in the local window and has
almost no margin. Do not turn the optimized shifts into an acceptance rule.

### Timing landmarks: six strong leads and one borderline case

`discontinuity.rs::pair_raw_excursions` deliberately chooses a shared timestamp
with zero relative shift when the two detected intervals overlap. Otherwise it
uses independently estimated timestamps, often interval midpoints. Neither is
necessarily the physical switching time on an adaptive sample grid.

The captured production maps show zero-shift landmarks immediately beside failures
in 65/0/1, 70/0/0 (levels 1/2), 70/0/1 and 78/0/0. Other failures already receive a
shift but still have residual misalignment. For example, 70/0/2 maps a landmark
from 106.438413 ps to 106.430448 ps; a further local shift of +7.40 fs reduces its
current mismatch from 1.222 to 0.419 µA. A timing landmark exists, but its chosen
time is not sufficiently stable between levels.

This qualifies the earlier raw-trace diagnosis. Revision 12's failing level pairs
and peak locations can differ from raw, unaligned maxima. In particular, the old
8.44 µA raw maximum for 70/0/2 is not its remaining production failure: the latter
is 1.222 µA at about +106.438 ps. Adding landmarks only where none exist would
miss several current failures.

### 52/0/0: a sharp mismatch immediately after a fixed input corner

The 2.100 µA peak occurs just 0.144 fs after the input ramp starts, at -8.333190 ps
relative to the measured input midpoint. Both levels already anchor the source
corner to the same time. The retained curves show brief, differently sampled
current dips/recoveries there. Shifting the entire feature also shifts the fixed
corner and does not resolve the mismatch.

A finer diagnostic sweep (±0.02 fs in 0.00001 fs steps) still leaves about 2.093 µA
over the full local window. Even when the corner is excluded and only the small
post-corner portion is fitted, the best tested residual is about 1.021 µA.
These sweeps are not a proof that every possible solver or representation remedy
fails; they show that the existing simple timing remedy is insufficient.

### 55/0/2: one-sided jump estimate differs

Besides the small smooth error, levels 1/2 differ by 1.255 µA in the estimated
current immediately before a matched jump at about +5.487 ps. Those estimates are
-27.060 and -28.315 µA. The estimated currents immediately after the jump differ
by only 0.053 µA. The jump times differ by 1.333 fs, within the existing 100 fs
timing allowance. More time alignment cannot directly fix this amplitude check.
Investigate whether the one-sided extrapolation samples unresolved recovery or
whether the underlying current really fails to converge.

## Potential fixes, in priority order

1. **Improve the feature timestamp, preserving the limits.** Prototype a timestamp
   defined independently on each waveform, such as a fractional crossing on an
   isolated monotone transition with demonstrably stable sides. Compare it with
   the current midpoint and overlap rules. Preserve fixed source corners, unique
   matching, time ordering, all samples, the 100 fs allowance and the 1 µA shape
   check. Refuse ambiguous or oscillating features. Do not choose timestamps by
   minimizing the pair's observed error. This has the strongest evidence for the
   six clear timing cases; 78/1/0 needs particular care.
2. **Handle the two difficult cases with targeted diagnostics.** For 52/0/0,
   examine the source-corner response and convergence of the brief current
   recovery. For 55/0/2, compare the one-sided estimator against retained raw
   samples outside its recovery region. A better justified estimator may help;
   a changed integration/charge-control experiment may be needed if the raw
   solution itself is unstable. Neither remedy has been demonstrated here.
3. **Check the candidate rule offline before another full native run.** Replay
   all 756 saved conditions, preserve the 747 current passes, and check known
   ringing cases from attempt 31. Revision 12 already permits three previously
   rejected ringing cases under the diagnostic damped profile, so merely making
   alignment more permissive is not enough. Obtain the required independent
   contract review before a fresh official calibration attempt.

Lower-priority routes: further maximum-step refinement might change global solver
history, but local feature steps are already far smaller than the maximum; it is
not an established cure. The two previously tried tolerance tightenings each
aborted all 33 decks with `Timestep too small`; this rules out those specific
settings, not every possible solver adjustment. Switching back to trapezoidal
integration regressed earlier evidence through ringing. Increasing the current
limit, widening the jump support solely to fit these failures, or dropping these
conditions would change the acceptance contract rather than establish convergence.

For the meaning of solver controls, ngspice documents `CHGTOL` and `TRTOL`
separately from integration method and maximum order in its
[transient options reference](https://nmg.gitlab.io/ngspice-manual/analysesandoutputcontrol_batchmode/simulatorvariables__options/transientanalysisoptions.html).
This documentation supports the diagnostic options, not a claim they will fix
these particular traces.

## Verification and retained evidence

- The existing full replay file was recounted: 747 validated and 9 invalid.
- Two focused nine-condition production replays completed successfully as tests
  and reproduced the same numerical failures. A passing replay test means the
  diagnostic ran successfully; it does not mean the conditions passed.
- Additional capture was test-only and restored byte-for-byte afterward,
  preserving the pre-existing diagnostic source edits. No production behavior,
  profile, limit, original archive, or staged change was modified.
- No native simulator, Docker, held-out acceptance or new calibration attempt ran.
- `production-peaks.jsonl` contains the first replay's maxima;
  `production-local.jsonl` contains local curves, mapping anchors and jump limits;
  `analyze.py` reproduces `shift-analysis.json` with Python and NumPy.
  `temporary-instrumentation.patch` records the extra test capture and
  `identity.json` records its inputs and output hashes. The finer corner sweep is
  described above; the default script retains its coarser 2.100 µA result.

## Simple Explanation

Most remaining failures compare the same very sharp current change at slightly
different times. The current alignment chooses a time that is not stable enough.
Two cases also need closer attention to the shape or estimated height of the
change. Better timing may recover several cases, but there is no demonstrated
fix for all nine yet.
