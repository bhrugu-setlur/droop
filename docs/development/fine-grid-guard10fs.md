# Fine-grid calibration: uniform 10 fs corner spacing

The user approved continuing from the successful pilot on September 26, 2026.
The new profile adds only `breakpoint_guard_s: 1e-14` to the fixed-ITL4=1000
fine-grid profile. Fixture:
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-guard10fs-provisional.json`.
SHA-256: `511209026affbaab8f1aac43f1ad92790ab958d92122a46a1c3dd8b351c8fcc9`.
The manifest remains `f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd`.

This exact profile selects auxiliary source knots 10 fs before and after each
input ramp corner. Earlier profiles retain 5 fs. Knot voltages are interpolated
from the same source waveform; no original transition time or level changes.
ITL4=1000, uniform CHGTOL=5e-22 C, timesteps, Gear integration, voltage tolerances,
loads, controls, comparison rules and numerical limits remain unchanged. Keep
two workers, a 120-second child timeout and all existing output/aggregate bounds.
There are no adaptive retries or per-condition settings.

## Evidence and scope

Attempt 39 remained BLOCKED at event 5 / slew 3 / load 2 / level 0. Its failure
reproduced at every tested iteration allowance through 20,000. Smaller steps or
changed source-corner knots let the isolated deck finish; they did not themselves
establish a validated replacement. See the separately sealed attempt-39 diagnosis.

The subsequent uniform-10-fs pilot validated 12/12 complete conditions and all
108 event/control/refinement simulations in 319.544 awake seconds. Both historical
failures, five NAND neighbors and five difficult cases passed unchanged production
checks through explicitly marked test-only replay. All event comparisons used
raw full-window checks. The narrowest current margin was 0.960251 µA against 1 µA
at event 55 / slew 1 / load 5. Full pilot evidence is retained in the original
checkout's `docs/benchmarks/results/2026-09-26-cell-current-guard10fs-pilot/`.

The production regression requires all 37,044 decks under the new profile to
match the pilot's renderer byte for byte, with unchanged non-source lines and
inherited limits. Missing, altered or unrecognized guard fields and stale review
bindings fail admission. Saved pilot traces must also pass under the official
profile with every diagnostic override absent before a new measured run.

The saved 108 pilot traces subsequently passed all 12 complete conditions under
this production profile with every diagnostic override absent. Exact canonical
deck matches and unchanged settings/refinement checks passed without rerunning
ngspice. The operator handoff retains the replay and its verification record.

## Measurement boundary

This implements the tested candidate; it does not authorize another full run.
Prepare a fresh clean build, complete full software checks and independent
exact-build review, package the version-2 record, and repeat source/tool/provenance,
storage and archival preflights. Obtain separate user launch approval and use a
new label. Preserve attempts 38/39 and their diagnoses; never resume or reseal them.
The selected pilot cannot establish full-grid convergence or interpolation accuracy.
Held-out acceptance retains its separate frozen-contract review and approval.

The planning estimate remains approximately 82 awake hours and 283 GB of output;
actual cost can vary. The physical launch threshold remains 433,519,291,434 bytes.
Do not lower the threshold or increase numerical pass limits to start the run.

## Simple Explanation

Wider helper points around each input corner let the selected difficult cases
pass without weakening accuracy checks. The new exact profile preserves that
setting for a reviewable full run, whose success is still unproven.
