# Current reconstruction revision 5: retain unresolved raw excursions

This explicit scoped amendment is developed under the authorized discontinuity
revision and standing calibration-fix authority. An actual independent affected
contract/code review and fresh version-2 build/profile binding precede any new
measurement. Earlier profiles, failed results and approval bytes retain their meaning.

[Attempt 19](../benchmarks/results/2026-09-10-cell-current-native-calibration-r2-19/result.md)
validated 126 conditions before the coarse MUX2 falling-edge reconstruction
rejected a candidate near 9.432722 ps. The fixed estimator gives only 0.705205
microamps net amplitude, below the resolved-jump threshold. Neither finer trace
classifies a jump there. Raw pair maxima still exceed 1 microamp at a separate
internal transition near 110.035 ps, so the existing raw-first route alone cannot
accept this case. Diagnostic adaptive resampling shows the full raw excursion
can be represented within existing point and error bounds; convergence under a
new interpretation still requires explicit verification.

Revision 5 leaves unresolved finite excursions as raw piecewise-linear data.
Candidate selection, grouping, the 64-group cap, 1 fs maximum group width,
source-corner association, fixed stencil and boundary/separation checks remain
unchanged. After those checks, when both estimated one-sided values are finite
and their absolute difference is at most the existing 1 microamp resolved-jump
threshold, retain the complete original samples instead of returning the previous
unresolved-jump error. Do not emit a reconstructed jump, reconstruction band or
time-mapping anchor for that group. Nonfinite estimates still fail. Resolved
jumps keep exactly the previous estimator and reconstruction rules.

The retained excursion remains in the complete smooth-segment comparison,
including its existing piecewise time mapping, and in the adaptive signature
resampling check. A large unmatched spike therefore still fails the 1 microamp
maximum; matching spikes must be stored within the same resampling and size
limits. No sample is clipped, averaged, filtered or excluded from comparison.
Raw charge/energy metrics remain unchanged. Reconstruction residuals are still
integrated against the complete raw curve; retained samples have zero residual
because their values are unchanged, not because a region is omitted.

Both refinement and every independently checked model signature use this same
rule. All 1 microamp smooth/limit/amplitude/resampling bounds, 100 fs jump-time
bound, 1e-19 C absolute reconstruction bound, raw integrated-current/energy,
voltage, timing, endpoint, control and resource/model caps remain unchanged.
The optional raw_excursions diagnostic records the candidate interval, estimation
time and estimated net amplitude only for revision 5. Older reports omit this
field and retain their exact serialization. The model remains format version 2;
its existing explicit times represent both continuous raw excursions and jumps.
Bilinear prediction is unchanged and held-out acceptance remains guarded.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursions-provisional.json`.
SHA-256 `469246cc6c27c9f0fd7e889d95b57aae90b1490f7ad9dfd6d90c888123d74083`
(4,151,305 bytes). Its sole byte change from revision 4 is the marker
`current_representation: "discontinuous-v5"`. Only this exact hash enables raw
excursion retention. All 6,804 native decks, emitted waveforms and solver settings
remain identical. No held-out, Task 10, R3, Docker, provisioning or final-4 work
is included.
