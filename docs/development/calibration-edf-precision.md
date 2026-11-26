# Fixed EDF charge and source-point settings

This calibration-only amendment follows the standing recovery authorization
and October 6 instruction to proceed. It introduces a new exact profile and
preserves older profile bytes and approval records. Held-out reference generation
and acceptance retain their separate approval boundary.

Attempt 47 exceeded the child timeout in an EDF static control. The uniform
4e-22 C and recipe-role replacements were rejected by broader qualification.
Uniform EDF CHGTOL 4e-20 C cleared the focused native calls but failed one
curve check with the original 80 fs source-point spacing. Quarter-voltage
convergence produced identical raw binary payloads in that failing case.
Independent trace inspection found different first post-corner time points;
the original comparison correctly rejected their current disagreement.
Wider 160 fs spacing failed three curve checks. Narrower 40 fs spacing passed
all 108 native calls and all 12 combined conditions in the focused screen.
The broader 398-condition screen remains pending; no official run is admitted.

The provisional profile is
`reference-profile-r2-calibration-fine-grid-edf-precision-fast-provisional.json`,
SHA-256 `c7236df2bc20fcc470b6cbe57a176178f3be4339857a1bc48b0fc589cccf6926`.
Its sole JSON change from the clock-buffer precision profile is policy
`nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard40fs_v9`.
The profile's common `breakpoint_guard_s` remains 80 fs; this exact cell policy
selects 40 fs for EDF invocations.

| Cell | CHGTOL at every level | Auxiliary point spacing |
| --- | --- | --- |
| EDF flip-flop, switching and both controls | 4e-20 C | 40 fs |
| Other four cells | Existing clock-buffer precision settings | 80 fs |

The validated event cell fixes both settings before simulation, for every
slew/load and refinement level. There are no outcome-dependent exceptions or
retries. Missing cell or recipe context and held-out roles are refused.
Auxiliary points stay on the existing piecewise-linear input segments.
Original endpoints, corners, physical transition times, slew/load values,
preparation, supplies and nominal origins are preserved. No comparison,
reconstruction, masking, alignment rule or numerical accuracy limit changes.
The original combined control subtraction, leakage, settling, endpoint,
charge, energy, resampling and adjacent-level gates remain mandatory.

All other solver options and the 120-second child, 16 MiB raw and 1 MiB stream
bounds remain unchanged. Four-worker pooled execution and byte-identical deck
reuse remain within one attempt. The exhaustive software regression checks all
37,044 requests, preserves every non-EDF deck, compares EDF emission with the
explicit diagnostic settings and checks physical waveform equality at the
union of both sets of knots, including preservation of original corners.

Qualification requires the complete 398-condition screen and exact production
replay without diagnostic overrides, followed by full software checks, a clean
identified build, one independent code/contract review with its actual version-2
record, readiness/provenance and resource checks, standing authorization and a
fresh run label. The screen covers every distinct EDF static control deck and
earlier regression points; it covers only part of the switching grid. Passing
it does not establish a full calibration or held-out accuracy result.

## Qualification outcome — October 6, 2026

The completed diagnostic passed all 1,530 native calls but only 396/398 curve
checks. Conditions 50/0/6 and 58/0/5 failed the unchanged smooth-current limit;
both reproduced exactly through the production profile without overrides.
The 40 fs candidate is rejected and was never officially admitted. The earlier
pending-screen text above records the original amendment state. The
[next fixed-spacing amendment](calibration-edf-step.md) preserves this profile.
