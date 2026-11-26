# Settling probe results (October 25, 2026)

Status: calibration-only design evidence for the full calibration's window
([settling-probe.md](settling-probe.md), [sizing](full-calibration-sizing.md)).
It sets no limit, builds no model and says nothing about held-out accuracy.

## What ran

`settling-probe-20261024-r2-1` (commit `2e8ba8688`, contract `826326b9`)
ran 18:48 October 24 to 03:51 UTC October 25 and ended `PROBE_COMPLETE`: all
72 conditions validated (every MUX2 event 10-33 and flip-flop event 36-83 at
10 ps / 0.5 fF), 648 requests returned, 288 distinct simulations launched
once, 360 reused, no failure or retry. The longest single simulation took
about 18 minutes against the 30-minute limit.

## Method

Read-only replay at commit `eabbc694e` (`uneven_grid_pilot_analysis` with
`POWERSCOPE_PILOT_DESIGN=settling_probe`). It checks deck and raw hashes,
parses all nine traces of every condition with the probe profile, repeats the
control and refinement checks (all 72 verdicts reproduce) and resamples each
reference like a calibration row. For each condition it compares the switching
current with its matched finest final-control current at the same time. The
settling time is when that residual last enters and then stays within 0.1 nA;
a residual still outside at +48 ns is unresolved. Nothing is fitted or
extrapolated. Outputs: `target/settling-probe-analysis-20261025-eabbc694`
(`settling.jsonl` `99fe579d`, `conditions.jsonl` `03abe058`, `summary.json`
`e02735a0`). The earlier folder `-04424e7e` used pilot-only sample times and a
mislabelled drift; its settling states are the same.

## Results

| Cell | Settled by +8 ns | Settled by +48 ns | Unresolved at +48 ns | Settling times (settled events) |
| --- | --- | --- | --- | --- |
| MUX2, 24 events | 5 | 14 more | 5 (12, 15, 16, 30, 33) | median 28.7 ns, latest 43.2 ns |
| Flip-flop, 48 events | 4 | 27 more | 17 | median 31.0 ns, latest 47.0 ns |

Events within 0.1 nA of their control at a given window end (instantaneous):

| Cell | +8 ns | +16 ns | +32 ns | +48 ns |
| --- | --- | --- | --- | --- |
| MUX2 | 5 / 24 | 6 / 24 | 10 / 24 | 19 / 24 |
| Flip-flop | 4 / 48 | 4 / 48 | 16 / 48 | 31 / 48 |
| Largest residual, MUX2 | 1.57 nA | 0.71 nA | 0.33 nA | 0.21 nA |
| Largest residual, flip-flop | 3.78 nA | 1.55 nA | 0.68 nA | 0.44 nA |

- Unresolved MUX2 residual magnitudes at +48 ns are about 0.109-0.215 nA;
  flip-flop ones reach 0.44 nA. Most are still shrinking slowly (for example
  event 62: 0.54 nA at +40 ns, 0.44 nA at +48 ns). Over the last nanosecond
  switching currents change by at most about 0.0062 nA (MUX2) and 0.015 nA
  (flip-flop), their controls by at most about 0.0031 and 0.0084 nA.
- Six unresolved events have the switching current below its control
  (MUX2 event 15; flip-flop events 48, 52, 53, 57 and 64), for example event
  48 at -0.30 nA and almost unchanged over the last nanosecond. The switching
  run may end in a slightly different internal state from the static control;
  this probe does not establish why.

## What this supports

- At the calibration corner, MUX2 and flip-flop switching currents commonly
  need 25-47 ns to come within 0.1 nA of their matched static controls, and
  about a third of them do not within +48 ns.
- No window up to +48 ns settles every MUX2 and flip-flop event to 0.1 nA.
  Lengthening the window shrinks the largest final-current residual (3.8 nA
  at +8 ns, 1.6 nA at +16 ns, 0.7 nA at +32 ns, 0.4 nA at +48 ns) but does
  not remove it.

Not supported: other slews or loads (one condition per event), the cause of
the persistent below-control offsets, any settling time beyond +48 ns, held-out
accuracy, or any limit or comparison-rule change.
