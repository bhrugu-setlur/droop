# Isolated-crossing timing calibration revision

This combines the multiplexer charge setting with the timing fix requested after
run 44's diagnosis. The charge-only candidate is insufficient: its wider screen
failed case 27/2/4, with a smooth-current difference of 1.028254 microamps against
the unchanged 1 microamp limit. Its rejected result remains recorded in
[the charge revision](calibration-mux-charge.md).

The original select-input failure at 27/2/0 and the newly exposed 27/2/4 failure
share a timing problem. Both traces independently identify a unique half-amplitude
crossing, but the existing subfeature rule replaces it with the current minimum.
The minimum moves with sampling of a shallow undershoot. For 27/2/4, aligning
those existing crossings reduces the local mismatch to 0.132284 microamps;
minimum alignment reproduces the failure. This local diagnostic motivated the
rule below; it is not itself an acceptance result.

Under the new exact profile, preserve an independently resolved crossing pair
when each trace has exactly one eligible turning point within the existing
100 fs timing window, those turns form one matched pair, and no other baseline
anchor overlaps either window. Otherwise retain the existing turning-point rule.
Multiple features, unmatched nearby turns, estimated midpoints, and ambiguous
crossings do not receive this preference. The choice depends only on independently
identified landmarks, never on which alignment reduces the measured error.

Only the redundant turning-point anchor is suppressed. Every raw sample, current
value, source corner, jump check, maximum timing allowance, integration check,
endpoint check, control check and numerical limit remains. The earlier finite-corner
reconstruction is unchanged. The new timing rule applies to eligible features
across the five cells under this profile; older profile hashes keep their behavior.

The new fixture is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-mux-timing-provisional.json`,
SHA-256 `ac65277c420207e6bf7f10c1eee9113c453acf77d0b021402a6ecba1d9b02026`.
It changes only `raw_subfeature_timing` to
`isolated_crossing_then_mutual_nearest_turning_points` relative to the charge-only
candidate. Native decks are identical to that candidate: multiplexer CHGTOL
8e-22 C, NAND 4e-20 C/KLU, flip-flop 2e-22 C, and other cells 4e-22 C. No numerical
or held-out acceptance limit is relaxed. An old profile review cannot authorize
this new hash.

A synthetic regression first failed under minimum alignment and now passes with
the isolated crossing. Additional tests preserve multiple-feature behavior and
reject amplitude errors, missing features, excessive shifts and corner crossings.
The 882-deck fixture test checks the exact policy, unchanged decks and limits,
legacy behavior selection, mutation rejection and review binding.

The exact new profile, with all diagnostic overrides disabled, passed four saved
conditions: both original failures (13/0/4 and 27/2/0) and both discovered regression
points (13/0/0 and 27/2/4). No new simulation was needed for those checks. The full
software check passed: 1,107 Rust tests and 30 Python tests, with 13 Rust tests
ignored and three Python tests skipped; formatting and whitespace checks passed.
The completed exact-profile replay passed all 603 conditions: 83 multiplexer
conditions and 520 previously screened conditions from other cells. All diagnostic
overrides were disabled. The 747 native calls supplying the 83 multiplexer cases
have verified deck, stream and raw hashes. The other cells retain identical raw
current, charge, energy, endpoint and event-timing metrics; 15 discontinuity timing
reports change and still pass. The independent software review found no actionable
issues. Full evidence, rejected candidates and limitations are retained in the
[recovery archive](../benchmarks/results/2026-10-04-cell-current-mux-charge8/README.md).

This is calibration evidence only. No held-out references have been generated.
The user's requested combined restart remains deferred until this fix and the
separate runtime changes are integrated, checked and admitted using the required
clean build and independent measurement review. A sampled screen cannot establish
success across the full 4,116-condition calibration grid.
