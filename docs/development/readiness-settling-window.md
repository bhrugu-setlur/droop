# Approved readiness preparation-settling window amendment

Status: **implemented and software-tested**. The user explicitly approved this
exact window change on September 5, 2026. That approval covers the
software/profile change; it does not authorize another simulator attempt.

The [fifth attempt](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-5/result.md)
failed an actual output-settling requirement after 33 successful invocation
proofs. Its NAND2 final control changes by 34.3069 mV in the current preparation
window, exceeding the unchanged 1 mV spread limit. This is a scientific readiness
blocker, not a display/parser error. The original attempt remains BLOCKED.

## Exact approved change

For all 84 event grids, move only `preparation_settling_window` from relative
[-7 ns, -6 ns] to [-5 ns, -4 ns]. With the unchanged 10 ns nominal origin, this
moves the check from absolute [3 ns, 4 ns] to [5 ns, 6 ns]. Apply the same window
uniformly to measured events and their static controls, before any next attempt.

The [approved profile](../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json)
has SHA-256 `2e06f8f415cc1fa9b9452ff4fe1450ce1892c8491c46e91bdd4cf7f241e292c8`.
It changes exactly those 84 window blocks and preserves all other bytes. Its
unchanged input manifest has SHA-256
`3305537660fca7c84cbfbb3ad9e040891ebc27393614b5139f3e8f5b8d3579e4`.
The preceding amended profile, original profile, specification and approval files
retain their bytes and semantics. This profile is a separate provisional
readiness profile; it is not a held-out acceptance freeze.

Keep 1 mV output spread/drift and 1 microampere current spread/drift limits,
logic levels, all other observation windows, signature grid, input sequence,
measured slew/origin, source/tool identities, solver settings, phase inventory
and resource budgets unchanged. No simulation is lengthened. The approved data
parses against the unchanged manifest; all 756 generated readiness decks are
byte-identical under the old and proposed windows.

## Evidence and limits

The saved failed waveform's spread in 5–6 ns is 0.000335153 mV. Across all
34 saved calls, the largest later-window voltage spread is 0.00684513 mV
and current spread is 1.93917 nA, below the unchanged limits. The
[offline audit](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-5/offline-settling-windows.json)
records all original/later-window metrics and raw identities. This uses readiness
and static-control data only; no held-out output exists or is requested.

These data support testing the approved window. They do not prove that all
remaining cells/event conditions will settle, establish convergence or accuracy,
or retroactively accept the failed call. Preserve the failed result and its
consumed run label. Do not tune limits to test errors or reuse these observations
as a replacement for a new checked readiness result.

## Implementation outcome

Exact-pair support is complete through the checked R2 route, including the
corrected diagnostic/raw format and version-2 run identity. The preceding
approved pair and legacy behavior remain supported. Tests cover exact selection,
rejection of altered profiles, all 756 byte-identical decks and complete replay
of the saved failed output under both windows. Focused and full software checks
passed, and a clean release build is available in the isolated settling-window
build worktree.

That exact commit still needs one independent final review and a matching
version-2 record. A further simulator attempt also requires separate explicit
authorization, a fresh issue observation and an unused label. R3 G/H remain
guarded; calibration, held-out references, Task 10, Docker and final-4 remain
outside this amendment.
