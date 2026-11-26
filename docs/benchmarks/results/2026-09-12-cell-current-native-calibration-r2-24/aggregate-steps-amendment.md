# Current classification revision 7: split steps and prescribed timing anchors

This scoped correction is developed under the authorized discontinuity revision
and continuing calibration-fix authority. It uses no condition-specific values,
raised numerical limits or altered native settings. Actual independent final
contract/code review and a fresh exact version-2 binding precede native use.
Earlier profiles, approval bytes and failed measurements retain their meaning.

[Attempt 21](../benchmarks/results/2026-09-10-cell-current-native-calibration-r2-21/result.md)
validated 144 conditions, then failed a coarse/middle smooth-current comparison.
The coarse raw trace splits a sharp falling transition into two increments below
1 microamp, totaling 1.742430 microamps over 0.093372 fs. The finer traces contain
individual above-threshold increments and reconstruct the same feature. The
middle/finest one-sided comparison passes at a smooth maximum of 0.186855
microamps. The revision-6 comparator correctly refuses to exempt the unclassified
coarse feature. This is a sampling-dependent gap in candidate detection, not a
reason to relax the smooth-current bound.

Revision 7 retains all original adjacent-interval candidates and their grouping.
It adds candidate detection for a monotone change split across multiple adjacent
raw intervals. Scan raw knots in order with a moving start index. On a nonzero
current-increment sign reversal, reset the start to the preceding knot. Equal
values do not reverse direction. Advance the start until the total duration is
at most the original 1 fs classification width; then advance it while removing
another leading knot still leaves a net change strictly greater than the original
1 microamp threshold. This selects the shortest qualifying monotone suffix at
each endpoint. It is a bounded scan, not an all-pairs search or tolerance sweep.

Only suffixes containing at least two raw intervals are additional candidates.
Require the same two one-sided local-continuation errors, both strictly above
1 microamp, using the existing 1 fs stencil. Do not sum absolute variation across
a reversal or bridge a gap wider than 1 fs. Nonfinite continuation values and
stencils reaching a window boundary retain their existing refusal behavior.

Do not supplement an interval within the existing 100 fs grouping distance of
an original candidate group. Those groups already have a detection and retain
exactly their previous intervals, widths, anchors and estimates. Group additional
candidates at the same 100 fs distance. The combined original/additional count
must fit the existing 64-group cap. Sort by time, then apply the unchanged 1 fs
maximum group-width, source-corner association, fixed extrapolation stencil,
window/separation, unresolved-excursion and complete residual-charge checks.
A split transition's exact estimated time may vary with its sample knots; the
existing 100 fs comparison bound still applies. No exact sampling-invariant time
claim is made.

Every raw point outside an accepted reconstruction band is retained. Both pair
comparison and independent model-signature construction select this classifier.
The existing revision-6 raw-first/mixed comparison routes and one-sided gates
remain in force. For revision 7, the comparison time map also includes every
independently prescribed input corner, whether or not the current classifier
found a jump there. Pair ordered corners, require matching counts and the
existing 100 fs displacement bound, and combine them with matched current jumps
and window endpoints. Reject crossed or inconsistent anchors. Insert current
knots at any previously unsampled map breakpoint before composing the two
piecewise-linear curves; preserve both sides of any existing current jump.
Reports explicitly retain the prescribed corner pairs. Earlier profiles omit
that field and retain their original anchor policy.

Replaying the first detector prototype caught a regression in previously passing
condition 136: adding an internal current-jump anchor shifted a distant fixed
input onset, creating an artificial smooth-current error. Independently
prescribed source corners must constrain the time map regardless of current
classification. This correction uses those existing input facts, not a search
for the alignment that minimizes current error. It is applied to every revision-7
one-sided comparison, including mixed comparisons; there is no fallback to an
older mapping after failure. Resampling and model caps remain unchanged. All original raw charge, energy,
voltage, endpoint, timing, control and resource checks remain mandatory. No
current/time/residual allowance is widened, and no named event receives an
exception. Model format 2, prediction and the guarded held-out/Task 10 boundary
remain unchanged.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-aggregate-provisional.json`.
SHA-256 `8729784c121f5a7ae8c5a506167cbadc9a26ca1fe6e6cac35a8e511a3a1d439c`.
The only byte change from revision 6 is `current_representation: "discontinuous-v7"`.
All 6,804 native calculations and emitted input proofs are unchanged. New-profile
admission must still bind the actual reviewed build, runner, source/tool inputs
and readiness prerequisite. Held-out references, Task 10, R3, Docker, provisioning
and final-4 are excluded.
