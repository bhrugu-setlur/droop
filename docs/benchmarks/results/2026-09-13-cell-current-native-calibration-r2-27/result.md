# Calibration attempt 27: BLOCKED

Attempt `calibration-20260913-r2-27` stopped after **247 validated conditions**, one invalid condition and 508 not run. All **2,232 started native calls returned proofs**. No model was created and no complete calibration or accuracy claim is established.

Condition 248 (case index 247), MUX2 rising select S with A0 low/A1 high, middle slew and middle load, failed refinement: `smooth current difference exceeds its inclusive budget`. Unchanged offline production replay reproduces the coarse/middle maximum of **1.1273623313758144 microamps**, above the unchanged 1 microamp limit. All nine per-reference/measurement checks and three controls pass. The coarse small dip spans an initial 1.469514 fs interval and has no supplemental timing landmark under the unchanged 1 fs support rule. The finer raw dip remains unmatched; no samples are removed or limits relaxed.

Clean commit: `e006e7419bd8f72fb4b09f944775abb55443ed82`. Runner SHA-256: `1c8829b280f6b1125dd527956de0eefa6b773c097747f7da9c1eb52c3061a817`. Profile SHA-256: `1d3c4a6b37931ac16ba7f3702793fb4c6610494fa6864a468b0c0dc65baa0895`. Actual independent review SHA-256: `49049a7eb8efb697eb00909acee30459cb840b1ad252a95cacb55eb55d526432`.

The run completed on September 13, 2026 at 16:33:40 UTC in 12,310.51 seconds. Wrapper exit 0 means a terminal BLOCKED result was published. Native summary SHA-256: `667e0bffb406d8d50042de792df19fc63b08eb2c59d747452a604737295bfbb5`. All returned raw/deck proofs, original binary raw bytes, summary artifacts and operator/review records are preserved. The offline diagnostic is development evidence only. The consumed label and output prefixes must never be reused.

## Simple Explanation

A differently sampled small current dip still exceeds the comparison limit. This attempt failed; its evidence remains intact while a general remedy is investigated. Held-out acceptance remains separate and unvalidated.
