# Revision 9: estimate current from outside the detected cluster

This provisional amendment is developed under the continuing calibration-fix
and discontinuity-contract authorization. Native use requires an actual
independent final contract/code review and a fresh exact version-2 binding.
Earlier profiles, approval records and measured results retain their meaning.

[Attempt 23](../benchmarks/results/2026-09-12-cell-current-native-calibration-r2-23/result.md) stopped at CLKBUF16 rising, minimum slew and maximum load, after 308
validated conditions. The unchanged production replay reproduces its one-sided
current failure. At the internal jump near 9.2485 ps, the fixed center-relative
+0.5 fs probe lands in the numerical recovery of the sampled dip. This makes the
mid/fine right-hand estimates differ by approximately 1.013679 microamps. The
native calls, reference checks and per-level controls all pass. The discrepancy
is not a reason to increase the current allowance or omit raw recovery samples.

Revision 9 uses the independently detected cluster edges for its extrapolation
stencil. Keep the detector, grouping, prescribed-corner selection and jump time
unchanged. For the detected interval `[a,b]`, jump time `t`, and existing
`h = 1 fs`, define:

```
L = I(a-h/2)
R = I(b+h/2)
left_limit  = L + (L-I(a-h)) * (t-(a-h/2))/(h/2)
right_limit = R - (I(b+h)-R) * ((b+h/2)-t)/(h/2)
```

The stencil uses the same outer continuation already used to distinguish abrupt
increments from smooth recovery. It is selected independently for every trace,
without using another trace, comparison errors, condition identifiers, or a
search for a passing estimate. It replaces the center-relative stencil for the
exact new profile; failure never triggers a different estimator. The same policy
applies to comparisons and every independently constructed model signature.

This explicitly amends revision 1's center-relative estimation offsets. Each
probe is at most 1.5 fs from the selected jump time because the complete cluster
must still fit inside its original 1 fs reconstruction band. Reject any stencil
that reaches a window boundary. Accepted clusters remain separated by more than
100 fs, so these outer stencils cannot overlap another accepted cluster. Keep
nonfinite-value, width, ambiguity, separation and 64-feature refusals.

The reconstructed interval remains exactly `t +/- 0.5 fs`. Every raw knot outside
that interval and the raw values at both interval boundaries remain unchanged.
The outer probes do not create a wider reconstruction exemption. Preserve the
exact absolute/signed raw reconstruction residual, the 1e-19 C total absolute
charge bound, the 1 microamp smooth/one-sided/amplitude/resampling bounds, the
100 fs time bound, and all raw integrated-current, energy, voltage, control,
endpoint, activity, model-size and resource checks. Retain revision 8's raw-first,
mixed-feature and raw-excursion timing policies. A changed classification caused
by the new independently estimated net amplitude receives those same policies;
no threshold is changed.

The new profile differs only in `current_representation: "discontinuous-v9"`.
Native numerical settings, all 6,804 decks and emitted voltage inputs are
unchanged. Old profiles retain their previous estimator and serialization.
Model format 2 and prediction remain unchanged; the model's exact profile
binding identifies the estimator. Calibration-only saved-trace replays are
counterfactual development checks, never replacements for failed native results.
A new all-condition native run is required. Held-out acceptance remains a separate
frozen and explicitly authorized measurement; no accuracy result is established.
No held-out, Task 10, R3, Docker, provisioning or final-4 execution is included.

Exact profile: `fixtures/cell-current/reference-profile-r2-calibration-discontinuous-cluster-estimation-provisional.json`.
SHA-256 `df0cde7e1f28dc14f465507581a0acb32288279df4c2f8371661bdc5d1347ebb`; 4,151,305 bytes.
