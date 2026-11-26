# Fixed flip-flop recipe settings for calibration

This explicit calibration-only amendment follows the standing recovery
authorization and October 6 instruction to proceed. It introduces a new exact
profile; it does not reinterpret older profiles or approval records. Held-out
reference generation and acceptance keep their separate approval boundary.

Attempt 47's static final control timed out at CHGTOL 2e-22 C. Uniform 4e-22
cleared all 1,530 distinct native calls in the recovery screen, but six of 398
conditions failed the unchanged smooth-current budget. Quarter-voltage retained
those six failures. Legacy 2e-22 passed all six. Intermediate fixed values
3e-22, 2.5e-22 and 2.25e-22 cleared the original timeout but each retained
one or more curve failures. All diagnostic candidates remain evidence.

The new provisional profile is
`reference-profile-r2-calibration-fine-grid-edf-role-fast-provisional.json`,
SHA-256 `172988506466f8bb58043ae08c35096bdd37113b2e688193638d3ea908e1c9b2`.
Its sole JSON change from the clock-buffer precision fast profile is the exact
policy `nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_eventcharge2_controlcharge4_v8`.

| Flip-flop recipe role | CHGTOL at every level |
| --- | --- |
| Switching calibration | 2e-22 C |
| Initial and final static controls | 4e-22 C |

The canonical invocation fixes the role before simulation. No setting depends
on slew, load, observed errors or previous failures; there are no retries.
Other cells, solvers, voltage tolerances, relative and absolute tolerances,
timesteps, source waveforms, comparison algorithms, accuracy limits, resource
bounds and deck reuse remain unchanged. Older profiles retain their behavior.

The canonical renderer and native diagnostic validator use the invocation's
validated event cell and recipe role. Missing roles, held-out roles and reported
settings from the opposite flip-flop role must be refused for this profile.
Existing invocation keys, canonical deck hashes and trace binding retain the
role; no serialized evidence format changes.

Qualification must evaluate the combined switching and control traces with
the original subtraction, leakage, settling, endpoint, charge, energy and
adjacent-level checks. Separate passing traces do not establish a passing
combined condition. The 398-condition screen covers every distinct flip-flop
control deck and earlier regression points, but only part of the switching grid.
Include the original timeout 37/0/0 and regression 71/2/6 in focused verification.

Before official restart: full software checks, exact production-profile replay
without test overrides, a clean identified release build, one independent
code/contract review and its actual version-2 record, readiness/provenance and
resource checks, recorded standing authorization and a fresh attempt label.
No full calibration or held-out accuracy pass is established by this amendment.

## Qualification outcome — October 6, 2026

This provisional profile is rejected. All eight focused conditions passed with
no overrides, but the broader screen hit 120-second switching timeouts at
42/0/0 levels 0 and 2. It was stopped with 438 of 1,530 native executions
completed and all outputs retained; all 53 complete conditions passed strict
partial replay. Those partial results do not qualify the profile. No official
attempt was admitted with it. A KLU diagnostic also timed out in its first case.
Subsequent numerical probes require explicit diagnostic labels and a new exact
production profile before any restart; the original limits remain unchanged.
