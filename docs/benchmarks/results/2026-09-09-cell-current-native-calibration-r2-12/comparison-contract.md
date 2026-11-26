# Discontinuous current comparison, revision 1

Status: development under the [September 8 authorization](calibration-discontinuity-proposal.md).
Not an approved measurement contract until the independent boundary review.
Earlier profiles, approvals and failed measurements retain their original meaning.

## Claim and fixed limits

This route describes signed supply current as smooth linear segments separated by
explicit jumps, plus a measured reconstruction residual. It does not assert
pointwise accuracy inside a reconstructed transition. Raw current, its original
full-window maximum discrepancy, signed/absolute charge and output timing/state
checks remain available and checked. Input voltage sources are unchanged.

The intended temporal resolution is one percent of the fastest legal 10 ps
20–80% input slew: **100 fs**. This is a proposed resolution claim, not an estimate
of silicon accuracy. The original **1 microamp** current limit applies to smooth
segments, both one-sided jump limits, and signed jump amplitude differences.
The new total absolute reconstruction-charge allowance is their product:
**1e-19 C per trace**, over all reconstructed features together. Signed residual
charge cannot cancel absolute residual charge. Existing raw pairwise integrated
current, energy, endpoint and activity-timing budgets remain mandatory.

## Deterministic representation

A jump candidate is a raw interval with a current change strictly greater than
1 microamp and duration at most **1 fs** (one hundredth of the declared temporal
resolution). Group successive candidates separated by at most 100 fs. Reject
rather than merge a group spanning more than 1 fs, overlapping estimation bands,
a boundary feature, more than 64 groups, or a reconstructed jump no greater than
1 microamp. These are conservative classification failures, not discarded data.

The jump time is the midpoint of the group's first and last times. Sample raw
current at offsets −1, −0.5, +0.5 and +1 fs. Extrapolate the two one-sided limits
from the respective pairs to the jump time. Preserve every raw segment outside
±0.5 fs; inside it use the extrapolated left/right lines. The jump has zero
duration and no impulse charge. Integrate the absolute and signed difference
between this representation and the raw curve exactly on their union of knots,
using separate left/right limits. Report the residual maximum as well. Reject
if total absolute reconstruction charge exceeds 1e-19 C. Thus overshoot is
explicit residual evidence subject to a charge gate, even when its height is
large. No feature outside these bounded intervals receives an exemption.

These estimation rules are selected during development using calibration-only
saved traces. The first wider-band prototype was rejected for smearing finite
curvature; it is not measurement evidence. Numerical limits must not subsequently
be raised to fit a failed experiment.

## Comparisons and storage

Match jumps by time order, requiring equal counts and directions. Gate each jump's
time discrepancy at 100 fs, each left/right current discrepancy at 1 microamp,
and each signed amplitude discrepancy at 1 microamp. For the smooth comparison,
map corresponding jump times and the fixed analysis-window endpoints with a
monotone piecewise-linear time map. Gate the maximum difference on every mapped
smooth segment at 1 microamp. The displacement everywhere is bounded by the
largest landmark displacement. Compare raw integrated differences without this
map. Report the original unaligned full-window maximum and whether it exceeded
the original 1 microamp limit; a revised pass is never an original-contract pass.

The signature representation must retain duplicate-time left/right jump knots.
Refine smooth sampling deterministically against its original segments until
maximum resampling error is at most the existing 1 microamp bound, or fail the
existing point/byte caps. Serialize an explicitly versioned model with each row's
own knot times; legacy model bytes keep their interpretation. Weighted prediction
retains the original bilinear rule on the union of every contributing curve
and its one-sided knots. It does not merge or move their jumps; extra predicted
features can therefore fail a later jump comparison. Later held-out
comparison must use this definition and retain its distinct, reviewed acceptance
limits; it must not silently fall back to the old continuous comparison. The
legacy Task 10 acceptance entry rejects this profile because its evidence schema
cannot express jump/residual checks. Extending that separately approved acceptance
contract remains outside this calibration task. The shared jump comparator is
implemented and tested; no held-out reference is generated here.

No held-out references, acceptance, physical stimulus change, filtering of the
observable, provisioning, Docker or final-4 run is authorized by this document.

## Exact development profile

`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-provisional.json`
adds `current_representation: "discontinuous-v1"` to the charge-tolerance profile.
Its SHA-256 is `fea7d239d7b6f74a647d716311cca7194dcdab490a7e6b30b6be803cc301f677`
(4,151,184 bytes). Native options, voltage stimulus, sources, windows and resource
caps are unchanged. Only this exact profile selects the revised representation;
a changed or unknown representation fails parsing/admission. The independent
version-2 review binds the final implementation and executable before any run.
