# Fine-grid calibration recovery

This calibration-only amendment is covered by the user's October 2 instruction
to continue diagnosis, reclaim storage and start the next full calibration once
ready. It does not authorize held-out references or change their approval gate.
The exact new profile is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-recovery-charge4-provisional.json`,
SHA-256 `f66ffb6d3a154a6ca490f5904e451a27516f606ddfbdd3b38ef5829126cad3ca`.
The 7 × 7 input manifest and all 4,116 calibration conditions are unchanged.

## Solver settings

Compared with attempt 41's guard20fs profile, use RELTOL 1e-6 at every
level, CHGTOL 4e-22 C at every level, ITL4 1,000,000 and auxiliary
source-knot spacing 40 fs. Keep Gear, maximum timesteps 250/125/62.5 fs,
voltage tolerances 1e-6/5e-7/2.5e-7 V, ABSTOL 1e-12 A and TRTOL 1.
Source voltage ramps are unchanged; auxiliary knots remain on those ramps.
The child timeout, output limits, two workers, total attempt bounds and
collect-numerical-failures policy stay fixed. There are no automatic retries.
A larger iteration ceiling does not relax convergence tolerances.

The earlier recovery profile, SHA-256
`6a6f10a9c3b5630a3b1bb401ca009894bc3d30978cd91cc68ba7de47b9e7a7b8`,
used CHGTOL 2.5e-22. It passed three difficult conditions but aborted at
1/3/3, event level 2, in the broader screen. Its profile and behavior remain
available for exact replay. This successor changes only CHGTOL to 4e-22.

The 4e-22 candidate passed all four difficult conditions (36 simulations):
1/3/3, 27/2/5, 34/1/3 and 47/3/0. A smaller 3e-22 change passed those four
but aborted at 5/3/3, event level 2, in its broader screen; that screen was
stopped and its partial evidence retained. The 4e-22 candidate must also pass
the complete 5/3/3 condition and a fresh 159-condition screen before launch.
Other trials with 1e-22 and wider 80 fs spacing each failed.

The 159-condition screen covers all 74 attempt-41 failures, all 84 event
centers and regression 75/0/2. Old-setting traces do not count toward
successor coverage. Pilot traces are calibration diagnostics, not a complete
checked calibration. Failed settings and their outcomes remain in the evidence.

## Raw samples at a prescribed corner

The existing independently detected current cluster may overlap exactly one
prescribed corner's fixed ±0.5 fs band yet extend beyond that band while still
being no wider than 1 fs. Under the new profile only, keep this cluster's
complete raw curve and use the original prescribed corner as its timing anchor.
Do not reconstruct a jump, move the corner, expand the band, smooth samples or
choose the rule based on a pair's measured error. Report activation as
`retained_corner_overrun: true` on the raw feature.

A cluster touching multiple corner bands remains refused. Clusters already
fitting a valid jump band keep the previous representation. Wider features
retain their previous separate rule. Existing feature crossing and subfeature
rules, raw physical-time charge/energy checks, smooth-current limit 1 µA,
timing limit 100 fs, endpoints, controls and reconstruction checks remain.
Earlier profile hashes retain their behavior and serialized diagnostics.

Synthetic checks cover raw sample and charge preservation, the fixed anchor,
ambiguous support, shape errors, shifted corners, activation diagnostics and
unchanged valid jumps. Canonical deck checks bind the production settings to
the successful diagnostic renderer. Saved-trace replay must confirm the
production route without test-only overrides before launch.

## Official measurement boundary

Use a clean identified build with a fresh target directory, full software
checks, the actual independent final code/contract review and the version-2
record bound to that exact build, runner, profile and inputs. Preserve readiness
prerequisites and admission checks. Launch detached with persistent Mac alerts
and an awake assertion. Storage preflight remains 1.5 × measured estimated
footprint plus 8 GiB reserve and the existing 64 MiB margin.

No earlier failure becomes a pass retroactively. No old-setting trace becomes a
new-setting reference. Only the full run can establish complete grid coverage;
held-out acceptance remains a separate future decision.
