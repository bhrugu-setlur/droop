# Settling probe for MUX2 and flip-flop events (October 24, 2026)

Status: implemented, not run. Calibration-only design evidence for the full
calibration's window ([full-calibration-sizing.md](full-calibration-sizing.md)).
It builds no model and says nothing about held-out accuracy.

## Why

In the uneven-grid pilot ([results](uneven-grid-pilot-results.md)), MUX2
(event 12) and flip-flop (event 42) switching currents stayed 0.40 and
0.91 nA above their matched final controls at +16 ns, at every sampled load
and slew, and the flip-flop control itself was still drifting. The user chose
(October 24) to measure their settling before fixing the full calibration's
window.

## Design

- Every MUX2 event (10-33) and flip-flop event (36-83): 72 events, one
  condition each at the legal minimum slew (10 ps) and load (0.5 fF), the
  calibration grid's corner. The pilot's slow tails were similar at every
  sampled load and slew; other conditions are not measured.
- Same pilot case kinds and derivation: the candidate54 calibration recipe of
  each event and role, the window extended from +8 to +48 ns on the same 8 ps
  grid, and the final-state average over +47 to +48 ns. Probe decks equal the
  calibration corner decks apart from the stop time, comments and each
  source's final hold.
- 648 requests (switching and both controls at three levels), 288 distinct
  decks; identical static-control decks are reused within the attempt.
- Limits: the finest level's 62.5 fs maximum step on the 67 ns stop gives about
  1.12 million samples (about 54 MB), so the probe's parser and run limits are
  1.5 million samples and 64 MiB per call. Its time grid (about 9,200 points)
  stays below the 11,096-point row cap; +64 ns would not. 30 minutes per call,
  24 hours in total, 32 GiB of storage. Expected about 4-8 hours and
  8-10 GB (the pilot averaged 26.6 s per simulation on a 35 ns stop).
- Failures are recorded and the run continues exactly as in the pilot's r2-3
  rule (contained timeouts, the exact "Timestep too small" abort transcript,
  numerical trace failures; repeats of a failed deck are never rerun). Any
  other failure stops it.
- Route `probe-settling`, label `settling-probe-20261024-r2-1`, policy
  `fixtures/cell-current/settling-probe-policy.json`, contract `826326b9`,
  deck matrix `64bf4ce2`. Every other route refuses the probe profile, the
  pilot profile refuses probe-only events and the probe profile refuses pilot
  ladder points.

## Analysis (read-only, after the run)

Per condition: the switching current minus its matched finest final control
at the same time, the time it last enters and then stays within 0.1 nA
(unresolved if still outside at +48 ns), absolute currents and their drift
over the last nanosecond. No fitted asymptote or extrapolated window.
