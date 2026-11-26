# EDF source spacing at half the finest step

This calibration-only amendment follows the standing recovery authorization and
October 6 instruction to proceed. It adds a separate exact profile. Earlier
profile and approval bytes and semantics are preserved; held-out references and
final acceptance remain separately authorized.

The 62.5 fs production candidate completed all 1,530 native calls but passed
only 396/398 strict curve checks. 58/0/0 failed during the data ramp and 78/0/2
failed later in the response. It is rejected. Fixed 31.25 fs spacing then passed
all 240 distinct native calls and all 32 focused conditions: the prior 14 plus all
seven fast-slew loads for events 50, 58, 78. The worst gated current difference was
0.958792324 microamps, below the unchanged inclusive 1 microamp budget. This is
a focused result with limited margin, not a broader or full calibration pass.

The new exact profile is
`reference-profile-r2-calibration-fine-grid-edf-half-step-fast-provisional.json`,
SHA-256 `8ae904f47b46ab245d6b475ae9ef90f80b260ffcf677e2e7e7244d3719076e82`.
Its only JSON change from the 62.5 fs profile is policy
`nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard31p25fs_v11`.
This is a cell-setting revision; comparison mathematics are unchanged.

| Cell | CHGTOL, every refinement level | Auxiliary source points |
| --- | --- | --- |
| EDF, switching and both static controls | 4e-20 C | 31.25 fs before/after each original corner |
| Other four cells | Previous clock-buffer precision settings | 80 fs |

31.25 fs is half the finest maximum timestep. The 250/125/62.5 fs caps are
respectively eight, four and two times this spacing. This tests finer source
step history without tightening the global timestep, which would risk the fixed
raw-file cap. The focused result does not establish the mechanism or predict a
broader pass. The fixed rule applies uniformly to every EDF pin, preparation
and event corner, role, slew/load coordinate and level. No per-case exceptions or
retries are introduced. A run's settings remain fixed regardless of its results.

Auxiliary points remain on the original PWL segments. Endpoints, original
corners, transition times, supplies, origins, preparation and physical slew/load
values remain unchanged. Every non-EDF deck is byte-identical. Exhaustive
software checks cover all 37,044 requests, compare explicit 31.25 fs diagnostic
emission, validate waveform equality on the union of knots, preserve 13,020
unique decks and verify canonical runtime context/settings and refusals.
Older 40 fs and 62.5 fs routes keep their original meaning.

Comparison, reconstruction, alignment, masking, leakage, charge/energy,
settling, endpoint and adjacent-level gates are unchanged. The 120-second child,
16 MiB raw and 1 MiB stream caps, four-worker pool, in-attempt deck reuse,
source/tool/readiness identities and complete 7 × 7 inventory remain mandatory.

Before official calibration, complete software checks and identify a clean
build. The frozen 398-condition qualification uses a copied fully checked
verifier and this exact production profile, with no numerical test overrides.
It generates fresh native traces and performs one strict saved-trace replay as
its verification stage. Every condition and resource check must pass. All 3,582
production decks must match the PREPARED 31.25 fs diagnostic export; only 288
older diagnostic requests were EXECUTED, covering 32 focused conditions.
Those 32 outcomes and metrics must reproduce exactly after removing only the
explicit charge/guard override metadata. No broader executed diagnostic is
inferred from deck equality. The screen covers every distinct EDF control deck
but only part of the switching grid.

An actual independent final review, exact version-2 record, fresh
readiness/provenance/resource preflight and existing calibration authority
must precede checked official admission under a fresh label. This document
creates no official attempt or admission approval and authorizes no held-out run.

## Actual qualification outcome — October 7, 2026 UTC

The clean release build and refusal checks passed. The fresh exact-profile
production screen completed all 1,530 native calls within the original bounds
(maximum 19.70 seconds), but passed only 397 of 398 accuracy checks. Condition
71/1/5 failed the levels-1/2 smooth-current comparison at 1.161810751 microamps
against the unchanged inclusive 1 microamp limit. The transition is internal
to the slow DE ramp. All 32 earlier focused outcomes matched exactly.

This profile is rejected for admission. The actual summary, results and explicit
rejection record remain retained in the private recovery diagnostic tree.
No official attempt 48, approval or candidate library was created. Subsequent
precision candidates require separate qualification; this outcome changes
neither the profile's numerical meaning nor the original limits.
