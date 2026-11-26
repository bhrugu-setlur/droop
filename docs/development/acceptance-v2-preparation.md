# Discontinuous-current acceptance preparation

Status: development proposal, not a frozen contract or native-run approval.
The `accept` command requires the separate [native approval route](native-acceptance.md).
This document adds no authority to run
held-out references, revise a candidate, or change accuracy limits.

The September 25 [combined proposal](acceptance-contract/combined-proposal.md)
supplies the limits approved in principle. The existing
[acceptance workflow](acceptance-workflow.md) preserves the final independent
contract check and exact-run user approval. Its legacy synthetic coordinator
continues to reject discontinuous models; preparation does not weaken that
guard.

## Comparison arithmetic

The new private metric modules implement pure represented-curve comparisons.
Their reports say `development_curve_comparison_only`. They neither validate a
native reference nor construct an approval capability. Existing calibration,
interpolation and legacy acceptance behavior are unchanged.

For an observation window [a,b], the proposed current average has fixed width
w=10 ps. Its legal centers are [a+w/2,b-w/2], so no extrapolation is needed:

`J(t) = integral(I(u), u=t-w/2..t+w/2) / w`.

The current-error numerator is the maximum of `abs(J_prediction-J_reference)`
over every legal center. Its denominator is the maximum of
`abs(J_reference(t)-B_reference(t))`, where the baseline uses the initial
endpoint before zero and the final endpoint at and after zero. This is a
center-time baseline, not the average of a baseline step. If negative legal
centers approach zero, their left baseline limit contributes to the supremum;
if the legal center domain starts at zero, that outside limit is excluded.

One-sided jumps have zero integration area. A moving average of a
piecewise-linear curve is continuous and quadratic between knots shifted by
plus/minus w/2. The implementation checks those boundaries and interior
derivative roots for both the difference and reference excursion. This replaces
a center sampling grid for the proposed metric. It remains floating-point
arithmetic and does not prove reference/reconstruction precision.

All other comparisons retain the proposed formulas: total/excess energy use
10% of 1.8 V times max(activity,0.1 fC); integrated shape uses 20% of that charge
normalizer; current error uses max(10 microamperes,20% of the reference averaged
excursion); endpoints use max(1 nA,10% of the absolute reference endpoint).
Each activity timing uses max(20 ps,10% of the reference t90-t10 interval).
Checks are inclusive, with no average across cases.

Reference activity at or below 0.02 fC has no timing gate; the other gates still
apply. Greater activity at or below ten times the endpoint-baseline charge is
an invalid reference. An eligible active reference and quiescent prediction
produce a mismatch without inserting infinite errors into the report. These
are proposed classifications, not native reference admission.

## Separate reference policy and precision

`reference-profile-r2-held-out-full53-proposed.json` is a distinct proposed
reference policy. Its parser recognizes the exact checked bytes, original
manifest, candidate53 and original calibration profile. A new profile object
inherits the original windows, grids, source preparation and default cell
recipes, while trace provenance uses the new policy identity. The original
profile and model identities are unchanged. Calibration-coordinate exceptions
are not selected with held-out indices. The inherited settings include NAND
RELTOL 1e-6 and the existing cell/role charge, voltage and truncation settings.

The proposed profile accepts only held-out event and matching control roles.
Original calibration profiles continue to reject those roles, and calibration
admission rejects the new profile. Profile parsing alone supplies neither a
validated reference nor native approval.

The proposed precision assessment retains all three event traces, both static
controls at each level, original settling/control/provenance checks, one-sided
comparisons, reconstruction and resampling checks. It uses these additional
fixed ceilings, at least ten times tighter than the smallest model allowances:

| Quantity | Reference precision ceiling |
| --- | --- |
| Integrated shape | 2 aC |
| Total and excess energy | 1.8 aJ each |
| 10 ps averaged current | 1 microampere |
| Initial/final endpoint current | 0.1 nA each |
| Each activity time | 2 ps |
| Excess activity in each static control | 2 aC |

For adjacent event levels, the shape bound adds raw L1 difference and both
levels' maximum raw-to-reconstructed/raw-to-resampled L1 residuals. Energy uses
the raw signed-energy difference plus 1.8 V times those residuals; excess energy
also includes both baseline endpoint terms. The shape bound divided by 10 ps
bounds any fully contained averaging window. Timing adds the raw adjacent error
and both levels' maximum reconstruction/resampling timing errors. These are
combined bounds, not independent component allowances that can be added later.

The new profile's raw adjacent activity-timing ceiling is 2 ps; this separately
identified acceptance policy does not change calibration's finer-timestep
timing rule. The combined bound must still fit 2 ps. Quiet/active classification
must agree across levels and their representations; active baseline-dominated
references remain invalid. The finest raw current is the comparison reference;
coarser levels cannot substitute for it.

Failed additional precision numbers remain available, but only a fully passing
assessment can issue the private precision-validated reference type. The legacy
refinement entry points refuse the new profile so the extra checks cannot be
accidentally omitted. The new diagnostic fields are absent from original
profile reports. Numerical software checks do not establish that future native
held-out references will meet these ceilings.

## Remaining native boundary

### Candidate54 preparation

`prepare-acceptance54` is a separate read-only command for the reviewed format4
candidate `38737f18`, calibration seal `5f9b21d8`, original summary `83a72fe8`
and saved prediction index `5d1ae813`. It takes the same five path arguments as
`prepare-acceptance`, which continues to bind candidate53. Each command checks
its own exact summary, ordered chunks and original prediction bytes before
exporting a proposed 3,024-deck index. Neither command reserves an attempt or
launches a simulator.

`reference-profile-r2-held-out-full54-proposed.json` separately binds candidate54
to the unchanged default recipes from the original base profile. Its historical
recipe name still identifies those full53 defaults. All 3,024 deck byte sequences must match
the earlier proposal exactly; the invocation metadata separately carries each
proposal's policy identity. The two policy parsers reject each other's bytes; calibration admission rejects both.

The numeric metric proposal is shared unchanged. Candidate54's separate resource
proposal uses its actual 129,348,409 prediction bytes and the independently
inspected 22,085,114-byte calibration raw maximum. The paired planning estimate
is 84,161,711,193 bytes. The earlier proposed free-space floor of
134,832,527,971 bytes and all caps/reservations stay unchanged despite the
slightly smaller predictions. A fresh storage check is still required at launch.

This remains preparation only. The candidate54 contract parser and guarded
native route are separate from the unchanged candidate53 parser. An actual
candidate54 contract still needs its independent checkpoint and exact-run user
approval. No held-out reference may be generated by either preparation command.

The native implementation must bind the candidate's original input and
calibration-profile identities and the separate reference policy. Saved
prediction bytes and their ordered index must be checked before any reference
and around dispatch as specified by the existing workflow.

Reference validation needs all three event levels and both matching controls
at every level, the original one-sided/reconstruction checks, and acceptance
precision checks at least ten times tighter than the applicable model
allowances, including timing. Calibration observations alone do not establish
these per-reference checks. The complete settings, jump/residual checks,
identities and workflow still need their actual native contract freeze and
independent checkpoint.

Resource amendments must explicitly cover all 336 conditions/3,024 requests,
raw traces, two streams and a deck per fresh request, predictions, source
staging, temporary files, case/invocation reports, terminal/index reservations,
workers, child/outer timeouts, storage margin and the fixed launch reserve.
Native controls may not be reused across attempts. Predictions and original
evidence remain protected if dispatch or publication fails.

Only a complete reviewed native route with actual clean-source/build/tool
measurement, authenticated exact-run review/user record loading, bounded
execution, source/raw/diagnostic closure and synthetic failure checks can enable
dispatch. A caller-supplied hash or boolean approval is insufficient. Freeze the
entire contract and obtain its actual independent check and exact-run user
approval before producing a single held-out reference.

## Simple Explanation

The code defines how to compare current curves, including sharp jumps and
short peaks. The final test requires its reviewed exact setup and a separate
user approval. Preparation commands never run that test.
