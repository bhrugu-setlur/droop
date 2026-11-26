# Tighter EDF charge precision at fixed source spacing

This calibration-only amendment follows the standing recovery authorization and
October 6 instruction to proceed. It adds a separate exact profile; every older
profile and approval keeps its bytes and meaning. Held-out references and final
acceptance remain separately authorized.

The exact CHGTOL 4e-20 C, 31.25 fs production candidate completed all 1,530
native calls but passed only 397/398 accuracy checks. Condition 71/1/5 failed
inside a slow DE-ramp switching transition at 1.161810751 microamps against the
unchanged inclusive 1 microamp limit. It is rejected. Different source spacings
have not shown monotone improvement in this internal transition.

The next focused diagnostic therefore halved the fixed EDF charge-error floor
to 2e-20 C, keeping 31.25 fs spacing and every other setting unchanged. The
selection was frozen before execution: the previous 32 conditions union all ten
family-71 coordinates in the unchanged 398-condition inventory, 41 total.
All 303 distinct native calls and 41 strict curve checks passed. Maximum child
time was 23.27 seconds; raw output was at most 14,592,170 bytes. Independent
review checked actual native hashes, sources, bounds, complete condition keys
and metrics. The worst gated current difference was 0.904573753 microamps at
71/3/3; 71/1/5 passed both adjacent comparisons. This supports a candidate for
broader qualification; it is not a full calibration or held-out result.

The new profile is
`reference-profile-r2-calibration-fine-grid-edf-charge2e20-fast-provisional.json`,
SHA-256 `22a7b9678085084a0bbbc58277deaba0e32a2f73a47cac2e1310650cb145cb21`.
Its only JSON change from the rejected half-step profile is policy
`nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge2e20_guard31p25fs_v12`.

| Cell | CHGTOL, every refinement level | Auxiliary source points |
| --- | --- | --- |
| EDF, switching and both static controls | 2e-20 C | 31.25 fs before/after every original corner |
| Other four cells | Previous clock-buffer precision settings | 80 fs |

The fixed rule applies uniformly to every EDF role, level and slew/load
coordinate, with no per-case exceptions or retries. The charge floor is tighter
than the rejected 4e-20 C profile but remains 100 times the old 2e-22 C floor
that stalled. The focused outcome does not establish the mechanism or predict
a broader pass. A run's settings remain fixed regardless of its results.

Physical inputs, source segments, endpoints, original corners and transition
times remain unchanged. Every non-EDF deck is byte-identical. Exhaustive
software checks cover all 37,044 requests, equality with explicit fixed
charge/spacing diagnostic decks, complete waveform equality on the union of
knots, 13,020 unique decks and canonical runtime context/settings/refusals.
The old 40 fs, 62.5 fs and 31.25 fs charge4e-20 profiles keep their meaning.

Comparison, reconstruction, alignment, masking, leakage, charge/energy,
settling, endpoint and adjacent-level gates are unchanged. The 120-second child,
16 MiB raw and 1 MiB stream caps, four workers, in-attempt deck reuse, pinned
source/tool/readiness identities and complete 7 × 7 inventory remain mandatory.

Before official calibration, finish software checks and identify a clean build.
The frozen 398-condition production screen uses a copied fully checked verifier
and this exact profile, with no numerical overrides, fresh native traces and one
strict saved-trace replay as its verification stage. Every condition and resource
check must pass. All 3,582 production decks must match the PREPARED fixed
2e-20 C / 31.25 fs diagnostic export. Only 369 older diagnostic requests were
EXECUTED, covering the 41 focused conditions; their outcomes and metrics must
match exactly after removing only charge/guard override metadata. Deck equality
does not imply a broader executed diagnostic. The screen covers every distinct
EDF control deck but only part of the switching grid.

Actual independent final review, an exact version-2 record, fresh
readiness/provenance/resource preflight and existing calibration authority must
precede checked official admission under a fresh label. This document creates
no official attempt, admission approval or held-out authorization.
