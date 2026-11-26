# Native calibration attempt 14: BLOCKED

Attempt `calibration-20260909-r2-14` used independently reviewed clean build
`f89c207090169feaf27fbc0580d58450806c37e5`, runner SHA-256
`71b8a2d703611961b016afef54206a2ac58a7ef66b64932cad7bcee3500b1444`,
with preparation-guard profile SHA-256
`53fc943aeb22f9ea58834677ecbc23a1c89276a0ed0145877f03d4c47d226962`.
It started at 2026-09-09 15:02:36 UTC and completed at 17:17:30 UTC. The runner
recorded 3,415.75 seconds of monotonic elapsed time; this is not the longer UTC
interval, which includes pauses apparent in the progress observations.

The coordinator validated 117 of 756 conditions and retained proofs for all
1,062 launched native calls. Every slew/load combination of the event-11 MUX2
case that stopped attempt 13 passed. No temporary-file process error recurred.
The next condition (event 13, MUX2 A0 rise with A1 high and S high, minimum
slew/load) failed refinement: `fast current cluster is not an isolated jump`.
The remaining 638 conditions were not run. No model or accuracy result exists.

Offline replay of all nine raw/diagnostic sets (1053–1061) reproduces this exact
failure through unchanged production code. Parsing, reference validation,
measurements and per-level controls pass. Event levels 0 and 1 reconstruct two
input-corner jumps. The finest event trace (1055) additionally produces two
adjacent local-slope jump candidates around relative -42 fs: intervals of
approximately 0.608 and 0.641 fs, with current increments 1.293 and 1.984 microamps.
Together they span 1.249953 fs, above the fixed 1 fs isolated-jump bound.
The production replay check passed (`focused-ncwe78_o`); its temporary test was
removed by restoring the original file bytes.

Original full-window raw pair maxima are 6.727506 and 6.653121 microamps, above
the 1 microamp limit. A diagnostic that excludes only 1 fs input-corner bands
still finds maxima 1.571985 and 1.226183 microamps near the internal transition.
Those exclusions are diagnostic only and cannot substitute for required checks.
Thus loosening the cluster-width rejection alone would not establish numerical
convergence or justify a passed reference. No raw samples, current/timing/charge
limits or representation rules were changed for this attempt.

The exact inspected terminal diagnostic contains no sensitive text or local
absolute path and is retained with its original hash/size record. All 1,062
raw traces are losslessly compressed and bound to their proofs, along with all
decks, bound artifacts, actual review and operator/identity records. Summary
SHA-256 is `64c13f63fb97f745bf8c2ea82d41e882f93dfca7f0008ff3d916e07c6ccaf67b`.
The final SHA index seals all files except itself. This label and measured build
are consumed and immutable.

Next: assess numerical charge/time resolution at the unresolved internal
transition before changing any classification contract. Preserve every pass
limit and use a separately reviewed exact profile/build and unused label for
any fresh measurement. No held-out reference, Task 10, R3, Docker, provisioning
or final-4 work occurred.
