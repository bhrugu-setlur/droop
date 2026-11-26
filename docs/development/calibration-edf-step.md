# EDF source spacing aligned to the finest step

This calibration-only amendment follows the standing recovery authorization and
October 6 instruction to proceed. It adds an exact profile; every earlier
profile, approval and result keeps its original bytes and meaning. Held-out
reference generation and final acceptance remain separately authorized.

The 40 fs candidate completed all 1,530 native calls but passed 396 of 398
conditions. Failures 50/0/6 and 58/0/5 reproduced exactly through its production
profile without overrides. The 250 fs focused probe passed those two cases but
failed the first data-corner comparison at 56/0/1 and 56/0/2. Both are rejected.
Fixed 62.5 fs spacing then passed all 123 distinct native calls and all 14
focused conditions, including the previous 12 and both broad-screen failures.
This is a focused diagnostic result, not a full calibration or accuracy claim.

The new profile is
`reference-profile-r2-calibration-fine-grid-edf-step-fast-provisional.json`,
SHA-256 `b9d133b2bc84e27f68a26e38f586135fba2f796d6f9e22b663b71e693356524b`.
Its only JSON change from the 40 fs profile is policy
`nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard62p5fs_v10`.
This is a cell-setting revision; the current comparison mathematics are unchanged.

| Cell | CHGTOL, every refinement level | Auxiliary source points |
| --- | --- | --- |
| EDF, switching and both static controls | 4e-20 C | 62.5 fs before/after every original corner |
| Other four cells | Previous clock-buffer precision settings | 80 fs |

62.5 fs equals the finest maximum timestep and divides the middle and coarse
caps by two and four. It tests consistent source-corner step history with a
short guard; the observed passes do not prove this mechanism or predict that
the entire grid will pass. The fixed cell rule applies to all pins, preparation
and event corners, roles, slew/load coordinates and levels. There are no
condition exceptions, retries or settings selected after seeing an outcome.
Missing cell/role context and held-out roles are refused.

Auxiliary points stay on the original PWL segments. Original endpoints, corners,
transition times, supplies, preparation, origins and physical slew/load values
are preserved. Every non-EDF deck remains byte-identical. The exhaustive
software regression checks all 37,044 canonical requests against explicit
62.5 fs diagnostic emission and checks waveform equality on the union of knots.
It also preserves the older 40 fs route and checks runtime settings/admission.

All comparison, reconstruction, alignment, masking, charge/energy, leakage,
settling, endpoint and adjacent-level gates remain unchanged. The 120-second
child, 16 MiB raw and 1 MiB stream caps, four-worker pool, in-attempt deck reuse,
source/tool/readiness identities and full 7 × 7 inventory remain mandatory.

Before an official run, finish the software checks and identify the clean build.
The frozen 398-condition qualification then uses a copied fully checked verifier
and this exact profile directly: no numerical test overrides. It generates fresh
native traces and performs the strict saved-trace production replay as its
verification stage. It must pass every condition and resource check, cover every
distinct EDF control deck, and reproduce the focused diagnostic's deck bytes.
It covers only part of the switching grid. An actual independent final review,
exact version-2 record, readiness/provenance/resource preflight and existing
calibration authority must precede checked official admission under a fresh label.
No official attempt 48 or held-out acceptance is authorized by this document.

## Closed qualification — October 6, 2026

The exact production profile completed all1,530 native calls without failure,
with a maximum child time of53.19 seconds and raw size14,493,674 bytes.
Its single strict replay passed396/398 conditions.58/0/0 failed with a
1.4802569137 microamp smooth-current difference during the data ramp;
78/0/2 failed with a1.0663780687 microamp difference later in the response.
Both exceed the unchanged inclusive1 microamp budget. All14 earlier focused
outcomes and metrics reproduce exactly, after removing only diagnostic override
metadata. This candidate is rejected; no official attempt48 was admitted.

The closed summary SHA-256 is
`2cc12c50a16ab3f3ea8894d3549453b5fa08d6157a9f6f667db13e3f65fbb5ed`;
results SHA-256 is
`829169f3a344d29590fc5a14c6a58d7ac516533f2aed5ea1dc1a08e328273c4a`.
Exact captures and the rejection record remain in the parent's
`target/edf-timeout-diagnosis-20261006/edf-step-profile398` pending archival.
The profile's original semantics, bytes and source commit remain retained.
The next31.25 fs probe is diagnostic only and has no production-profile amendment.
