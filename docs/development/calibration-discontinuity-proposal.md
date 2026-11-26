# Proposed discontinuity-comparison amendment

Status: **DEVELOPMENT AUTHORIZED on September 8, 2026.** The user answered
“Yes” to “Do you authorize the proposed revision to how current jumps are
compared?” This authorizes the scoped contract design and implementation below;
it does not assert implementation, review, or a passing measurement. Historical
results remain unchanged.

## Authorized decision

Authorize a separate scientific-contract revision that represents and compares
abrupt current transitions explicitly. Routine software and numerical-setting
fixes remain authorized, but this proposal changes the meaning of the present
full-window, continuous piecewise-linear maximum-current test. The user has now authorized that scientific-contract development.

## Evidence and unchanged result

[Attempt 4](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-4/result.md)
completed the first condition's nine native children but failed both resampling
and raw-reference waveform convergence. Successive current maxima differ by
29.7976/32.5122 microamps, above the fixed 1 microamp limit, while integrated
absolute differences are only 2.49e-20/1.32e-20 C. All measured origins match.
The [independent assessment](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-4/independent-diagnosis.md)
locates sharp transitions at the input corner and at an internal operating
transition when output crosses supply voltage. It identifies no concrete routine
software fix, while explicitly not claiming that every solver setting must fail.

The [current design](../superpowers/specs/2026-08-28-cell-current-validation-design.md)
requires linear PWL input ramps and comparison of continuous piecewise-linear
current traces on their union of knots. At a true jump, reducing the interpolation
interval can shrink integrated error without shrinking its pointwise maximum.
Neither a denser signature grid nor substituting integrated error repairs that
raw-reference requirement. Ignoring source corners is also insufficient.

## Scope of the proposed revision

- Keep the exact cells, source/tool identities, physical stimulus, inventories,
  raw samples, previous evidence and existing calibration/held-out separation.
- Continue reporting the original full-window maximum and its failure. Never
  claim this revised route passed the original contract.
- Define an explicit current representation with left/right limits at identified
  jumps. Compare smooth-segment current, jump amplitudes, jump timing and total
  signed/absolute charge separately. Cover internal as well as source transitions.
- Treat numerical overshoot and unclassified features explicitly. Retaining a
  sample on disk while silently excluding its error from every check is not an
  acceptable implementation.
- Freeze the classification rule, estimation method and every numerical bound
  before new execution. Retain the existing current and energy limits wherever
  their meanings remain unchanged. Any new jump-timing or reconstruction bound
  must follow the intended physical claim, not the observed errors alone.
- Apply the same definition to calibration references, model construction,
  predictions and later held-out validation. Keep raw output-voltage timing and
  state checks intact. Review the complete amendment once before measurement.

This is permission to develop a new explicit contract, not a predetermined claim
that jump-aware comparison will pass. The exact jump-classification and bound
choices remain scientific design work, and no such choices are active now. The independent experiment-boundary review
still precedes new measurement.
Smoothing the input or filtering current is a different stimulus/observable
amendment and is not included in this proposal.

If this change in comparison meaning is not wanted, the current route remains
BLOCKED until a concrete numerical or pinned-model explanation can be shown to
satisfy the original full-window maximum. Further blind tolerance sweeps are
not the recommended next action. No held-out, Task 10, Docker, source provisioning
or final-4 work is requested or authorized here.
