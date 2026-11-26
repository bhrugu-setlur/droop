# Extra iterations at the uniform charge tolerance

The provisional profile
`fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-iterations-provisional.json`
has SHA-256 `850388e70f4358749bfdeacaae24aa751c5e3639765f92febeb79ea4212bc04a`.
Its sole JSON change from the uniform-charge profile is:

```json
"transient_iteration_limit": 200
```

This increases ngspice's Newton iteration allowance per transient step from 100
to 200. Uniform CHGTOL remains 6.25e-23 C, with the original timestep and voltage
tolerance levels, Gear integration, inputs, models, recording and revision-14
comparison. All numerical pass limits, two-worker scheduling, 120-second child
limit, total attempt ceiling and byte/sample/call caps remain unchanged. The
iteration allowance itself is deliberately increased; older profiles retain 100.

## Diagnosis and evidence

Official attempt 33 stopped at event 10 / slew 1 / load 0, level 0, with ngspice
reporting `Timestep too small`. The other invalid case was canceled by the runner.
The first 92 conditions validated; the remaining 662 were not run.

A frozen fifteen-run diagnostic reproduced the old successful raw baseline and
the failed baseline twice, with exactly matching numerical arrays. At the failed
250 fs / 1e-6 V settings, charge tolerances at or below 6.25e-23 C failed with
ITL4=100. Tighter voltage tolerances did not help. A 125 fs step completed, while
62.5 fs failed, so simply reducing the timestep was not a reliable remedy.
Increasing only ITL4 to 200 or 400 completed the original failed deck; their raw
numerical arrays were identical. The saved failure occurs at the first input
corner, with the attempted step smaller than one representable time increment.

The pinned ngspice-47 release source was checked against the installed formula's
source archive hash. Its transient driver reduces the timestep after Newton
nonconvergence and stops below its minimum step. This supports the observed
iteration-limit interaction; internal solver iterations were not instrumented.

The confirmation matrix contains all event, initial-control and final-control
runs at three levels for 10/1/0, 52/0/0 and 55/0/2, at ITL4=200 and 400, plus the
six event baselines for the latter two conditions at ITL4=100: 60 native calls.
Every call completed within the existing diagnostic limits. All 27 comparisons
of 200 against 400 have identical raw numerical arrays. The six 100-iteration
event baselines also match their 200-iteration counterparts exactly, preserving
the earlier two-condition current evidence.

See [the retained diagnostic](../benchmarks/results/2026-09-22-cell-current-iteration-diagnostic/result.md)
for current comparisons, verification and the actual independent review.
These focused diagnostic/component results do not establish a complete native
calibration, signature-resampling success across all conditions or held-out
accuracy. No automatic retry or condition-specific solver setting is introduced.

## Binding and next measurement

The exact new profile has its own parser, runtime and admission binding. It
inherits the preceding comparison flags and uses the same charge tolerances.
All 6,804 rendered decks must differ only at `itl4=100` versus `itl4=200`, and
the preceding profile's review record must not admit the new profile. Runtime
verification of the simulator's reported iteration option remains mandatory.

Before another official full calibration, create the required clean identified
build and independent review bound to this exact profile and runner. Preserve
READY, provenance and resource prerequisites, and use a fresh run label. Attempt
33 remains blocked and immutable; it cannot be resumed or combined with earlier
passes. Held-out acceptance remains separate.

## Simple Explanation

The tighter charge setting sometimes needs more solver iterations at an input
corner. Allowing 200 iterations fixes the reproduced failure without changing
the accuracy limits. The complete calibration still has to test every condition.
