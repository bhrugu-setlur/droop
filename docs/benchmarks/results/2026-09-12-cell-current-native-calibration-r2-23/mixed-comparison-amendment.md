# Calibration comparison revision 6: retain unmatched features as raw data

This explicit scoped amendment is developed under the September 8 discontinuity
revision and standing calibration-fix authorization. An actual independent final
contract/code review and fresh version-2 build/profile binding precede native use.
Earlier profiles, approvals and failed attempts retain their original meaning.

[Attempt 20](../benchmarks/results/2026-09-10-cell-current-native-calibration-r2-20/result.md)
validated 136 conditions before MUX2 event 15 at minimum slew/middle load failed
unequal jump topology. Coarse and finest classify a feature close to the existing
1 microamp threshold that the middle trace leaves raw. Coarse/middle raw comparison
already passes; middle/finest raw comparison exceeds 1 microamp at a separate
source-corner jump. Offline selective reconstruction is diagnostic motivation,
not a passing measurement under the old contract.

Revision 6 preserves the raw-first route and every equal-count comparison exactly.
Only unequal detected jump counts enable a mixed comparison. Independently detect
and reconstruct each trace using all revision-5 rules first. Reject classification,
estimation, boundary, residual or other failures before considering this route.
Create candidate pairs by time alone at the inclusive 100 fs bound. Reject any
jump with more than one candidate partner, reversed pair order, or a paired
opposite direction. Do not choose partners by current errors or by which pairing
passes. All unpaired detected jumps remain raw.

Rebuild both comparison curves from their original raw knots using only the
matched jumps' original reconstruction bands and estimates. Preserve every
unmatched feature's complete raw knots, without a reconstruction band or new
mapping anchor. Recompute signed and absolute residual charge against the entire
raw curve, retaining the 1e-19 C bound and reporting the residual maximum. Run the
existing matched-jump 100 fs time, 1 microamp one-sided-current and signed-amplitude
checks. Apply the existing endpoint/matched-jump piecewise-linear time map and
check every resulting smooth segment, including all unmatched raw features, at
1 microamp. No unmatched spike is clipped, filtered or omitted.

Reports label this basis `mixed_raw_and_one_sided`. They retain the original raw
maximum, matched jump times on both traces, unmatched raw jump times on each
trace, and both pair-reconstruction residual reports. Array lengths give the
matched/unmatched counts. Jump-limit, amplitude and timing maxima describe only
matched jumps. Unmatched jump-amplitude and timing checks are not performed; the
raw-segment criterion replaces them. As with revision 3's full raw fallback,
pointwise agreement does not prove jump-amplitude agreement: opposite errors
below 1 microamp on the two sides can yield almost 2 microamps amplitude difference.
This is an explicit alternative comparison claim, not full one-sided agreement.

All raw integrated-current, energy, voltage, endpoint, timing, control, resampling,
model-size and resource bounds remain mandatory. Every level's stored model
signature independently retains the complete revision-5 reconstruction and
resampling checks. The mixed pair curves are comparison-only and never replace
those signatures. Model format 2 and bilinear prediction remain unchanged. The
separate held-out/Task 10 acceptance route stays guarded; a future reviewed
acceptance extension must explicitly implement and report its comparison basis.

The exact provisional profile is
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-mixed-provisional.json`,
SHA-256 `70b624bf189b2eba8ac2d2feaddaa579363c07cd7d2ae69523d29c0832c7650c`.
Its sole byte change from revision 5 is `current_representation: "discontinuous-v6"`.
Only this exact profile selects the new comparison. All 6,804 native decks,
emitted waveforms, solver options and resource caps remain unchanged.
No held-out references, Task 10, R3, Docker, provisioning or final-4 are included.
