# Revision 10: detect smaller raw timing landmarks independently

This scoped provisional amendment is developed under the standing calibration-fix
authorization. Native use requires the actual independent final contract/code
review and a fresh version-2 binding. Earlier profiles, frozen limits, approval
bytes and failed results retain their meaning.

[Attempt 26](../benchmarks/results/2026-09-12-cell-current-native-calibration-r2-26/result.md)
stopped at MUX2 rising select, middle slew and minimum load, after 246 validated
conditions. Unchanged production replay reproduces the coarse/middle smooth
maximum of 1.064690575126648 microamps. The middle trace records a raw excursion
near 31.1565 ps whose estimated net amplitude is about 0.736 microamps. The
coarse trace has a corresponding abrupt feature about 1 fs later, but none of
its independently tested increments exceeds the 1 microamp candidate floor.
Revision 9 therefore provides no matching coarse landmark. Every sample remains
raw; this is a candidate-detection gap, not permission to remove the dip or raise
the comparison budget. The timestep experiment did not establish convergence.

Revision 10 keeps the complete revision-9 reconstruction first, including every
resolved-jump classification, limit, refusal, stencil and residual calculation.
It then supplements only the raw timing metadata. Search independently in each
trace for previously unclassified monotone increments greater than half the
pair's current budget (0.5 microamps) within the existing 1 fs interval. Both
fixed outer smooth continuations must miss that increment by more than the same
0.5 microamps. Half the pair budget is a general per-trace candidate floor;
it is not a new acceptance budget or a promise to match every small feature.
There is no search over candidate thresholds or comparison errors.

Reuse the linear-time shortest-suffix scan, including single-interval increments
and split increments. Never sum absolute changes across a reversal or gap.
Exclude the existing reported jumps/raw excursions and their 100 fs neighborhoods.
Group additional qualifying intervals with the existing 100 fs grouping rule;
the total existing-plus-candidate count must remain at most 64. Only an entire
additional group fitting the existing 1 fs width and interior outer stencil is
eligible for a timing landmark. Keep the prescribed source-corner association
and require that the group fit its single fixed corner band. An unsupported
smaller group remains raw without an additional landmark; it cannot become a
reconstructed jump or extend any band. The original revision-9 failures still
fail before this supplemental scan.

Use the unchanged cluster-edge stencil to estimate the candidate's signed net
amplitude. Retain additional landmarks only for finite nonzero amplitudes at
most 1 microamp. A larger estimate is not eligible for this raw-only supplement;
nonfinite estimates fail. Sort the resulting raw timing metadata independently.
The reconstructed curve, every represented value and resolved jump, and all
signed/absolute reconstruction residuals remain identical to revision 9.
The same independent construction serves pair comparison and model signatures.

Apply revision 8's existing mutually unique, ordered, same-direction pairing,
100 fs timing bound, competing-jump refusal, prescribed-corner priority and
common-anchor rule for overlapping intervals. No timing shift is selected by
minimizing an error. Unmatched features remain raw and unanchored. The full
smooth comparison still includes every retained sample and must remain at most
1 microamp. Missing peaks, mismatched shapes and excessive shifts still fail.
No filtering, clipping, wider band, pair-dependent candidate floor or retry
with another representation is introduced.

The initial development replay exposed a supplemental eligibility bug near
prescribed source corners: unsupported small candidate bands were incorrectly
propagated as reconstruction failures. The correction leaves these optional
landmarks raw and unanchored, as the rule above requires. A focused regression
covers this and wide smaller groups. The original resolved-jump corner and width
refusals remain intact. Partial prototype records and failed test logs are kept
separately; they are not successful verification results.

All 1 microamp smooth/one-sided/amplitude/resampling limits, 100 fs timing,
1e-19 C absolute reconstruction charge, raw integrated current/energy, voltage,
control, endpoint, activity, model-size and resource gates remain unchanged.
Raw-first comparison remains first. Model format 2 and prediction are unchanged.
Native calculations, all 6,804 decks, input waveforms and binary decoder are
identical to attempt 26. This profile changes only the representation marker
from `discontinuous-v9` to `discontinuous-v10`.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-supplemental-timing-provisional.json`.
SHA-256 `1d3c4a6b37931ac16ba7f3702793fb4c6610494fa6864a468b0c0dc65baa0895`,
4,151,353 bytes. Counterfactual saved-trace replays are development checks only;
original failed measurements remain BLOCKED. A completely fresh native attempt
must pass the full inventory. Held-out acceptance remains separate, frozen and
explicitly authorized; no held-out, Task 10, R3, Docker, provisioning or final-4
execution is included.
