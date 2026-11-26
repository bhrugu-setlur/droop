# Revision 8: retain timing of matched raw excursions

This explicit provisional amendment is developed under the continuing
calibration-fix authorization. Actual independent final contract/code review and
a fresh exact version-2 binding are required before native use. Previous profile
semantics, limits, approvals and failed measurements remain unchanged.

[Attempt 22](../benchmarks/results/2026-09-10-cell-current-native-calibration-r2-22/result.md)
validated 279 conditions before MUX2 event 31, minimum slew/load, failed smooth
current comparison. All nine traces and per-level controls pass. Each level has
an independently classified abrupt excursion near 24.3508 ps: its estimated net
amplitude is about 0.9714 microamps, while the sampled dip exceeds 1 microamp.
The finer traces locate it approximately 0.252 fs apart. Revision 7 retains its
raw samples but omits its candidate timing from the comparison map. Mapped
current maxima are 1.280989 and 1.281353 microamps. This is not a reason to raise
the current bound or remove the sampled dip.

Revision 8 retains the revision-7 classifier and every independently constructed
signature unchanged. For pair comparisons that require the existing one-sided
route, preserve the timing information already recorded for raw excursions.
Match these candidate estimation times by the existing inclusive 100 fs bound,
before evaluating waveform differences. Require mutually unique, ordered,
same-direction matches. A resolved jump within the matching neighborhood is a
competing candidate and prevents that raw pairing. Do not search for a time shift
that minimizes current error. Unmatched excursions receive no additional anchor.

The candidate's raw interval brackets an abrupt feature; its midpoint is not an
exact physical timestamp. If the paired intervals overlap, use the midpoint of
their intersection as one common, unshifted anchor. If they are disjoint, retain
the original estimation-time pair. An already prescribed input-corner pair takes
precedence over this overlap rule. Selection uses only the independent detected
intervals and source corners, never observed comparison errors. Keep both the
estimated and applied shifts within the same 100 fs bound.

The first prototype replay caught a regression in condition 190: differing knot
subdivision changes the interval midpoint even though the two intervals overlap.
Forcing those midpoints together displaced an already aligned narrow peak. The
common-anchor rule preserves the shared timing supported by both intervals;
no condition-specific timing value or second comparison attempt is used.

Add each accepted raw-excursion anchor pair to the existing current-jump, prescribed
input-corner and endpoint landmarks. Reject crossed or inconsistent anchors.
Use the existing exact piecewise-linear mapping, including missing mapping knots
and preserving both sides of current jumps. The complete smooth-current maximum
still includes every retained raw excursion and must remain at most 1 microamp.
A missing excursion, mismatched peak or shape, or excessive unmatched timing
shift can therefore still fail. No raw sample is clipped, filtered, excluded or
replaced by an estimated jump. No new reconstruction band is created.

The optional `raw_excursion_timing` report distinguishes matched and unmatched
candidate estimation times, chosen anchor pairs, and maximum estimated/applied
displacements. It describes raw-feature
timing; it does not claim reconstructed-jump limit or amplitude checks for those
features. Existing resolved-jump checks and mixed-comparison diagnostics remain
mandatory and unchanged. Earlier profiles omit the new field and retain their
original time-map behavior. Both equal-count and mixed routes apply the new
policy once, with no fallback to a different mapping after failure.

This explicitly changes revision 5's rule that unresolved candidates receive no
time-map anchor, only for the exact new profile. Raw-first comparison remains
first. All independent reconstruction/resampling, raw charge/energy, voltage,
endpoint, control, timing, model-size and resource gates remain unchanged. All
6,804 native calculations and emitted-input proofs are identical to revision 7.
No condition-specific value or error-dependent threshold is introduced.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursion-timing-provisional.json`.
SHA-256 `c358e4ed7cc306ca6f94d1dff5617c07a025e5b95fc4a1bbc71f87e0fe50afdd`.
Its only byte change is `current_representation: "discontinuous-v8"`. Model
format 2 and prediction remain unchanged. A full calibration pass would support
only that provisional calibration inventory; held-out acceptance remains a
separate frozen and authorized measurement. Held-out, Task 10, R3, Docker,
provisioning and final-4 are excluded.
