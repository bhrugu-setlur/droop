# Jump classification revision 2: distinguish steep recovery

This is the next scoped correction under the user's discontinuity-contract and
continuing-fix authorization. It requires the actual independent boundary review
and a fresh bound profile/build before measurement. Revision-1 rules and failed
attempts retain their meaning.

[Attempt 6](../benchmarks/results/2026-09-08-cell-current-native-calibration-r2-6/result.md)
completed its nine native calls but was blocked by classification. Revision 1
used interval duration/current change alone. Steep smooth recovery segments can
also change by more than 1 microamp within 1 fs, especially when larger native
steps sample the same recovery. Grouping these with the jump produced a 10 fs
cluster and a conservative refusal. This was not evidence of a 10 fs jump.

Revision 2 adds a test against local linear continuation before allowing a raw
interval `[a,b]` to become a jump candidate. All quantities come from the retained
piecewise-linear raw curve. For `h = 1 fs`, define

```
left_slope  = (I(a-h/2) - I(a-h)) / (h/2)
right_slope = (I(b+h) - I(b+h/2)) / (h/2)
delta       = I(b) - I(a)
```

In addition to revision 1's duration and amplitude tests, require both
`abs(delta - left_slope*(b-a)) > 1 microamp` and
`abs(delta - right_slope*(b-a)) > 1 microamp`. If either continuation explains the
increment within the existing current bound, the interval remains raw smooth
data. No current point is omitted, averaged, filtered or given an unchecked
exemption. A continuation stencil that reaches or crosses a window boundary
fails explicitly, even when the midpoint estimation band would fit. Nonfinite
continuation calculations fail.

Everything after candidate selection stays unchanged: grouping/separation,
1 fs width and estimation rules, 64-jump cap, 100 fs timing bound, 1 microamp
smooth/one-sided/amplitude/resampling bounds, 1e-19 C total absolute reconstruction
bound, and the original raw charge/energy/voltage/state checks. A mistaken failure
to classify a jump leaves it subject to the stricter smooth maximum; it does not
remove it from comparison. The classification is still a conservative numerical
representation rule, not proof of intrinsic device discontinuities.

The new exact profile is
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-slopes-provisional.json`,
SHA-256 `141c134c337acc9bf4d84cb3ca3f4525edd270bbda39597f8d0cf68556c261f7`
(4,151,180 bytes). It differs from the restored-R2-tolerance profile only by the
explicit marker `current_representation: "discontinuous-v2"`. No native option,
stimulus, source, grid, numerical limit or resource cap changes. Only this hash
selects revision 2; both preceding discontinuous profiles retain revision 1.
The one-sided model format remains version 2 because the stored representation
is unchanged; its profile binding identifies the classification revision.

Calibration reference construction and model signature construction use the
same selector. Bilinear prediction remains unchanged. The existing acceptance
entry remains guarded until its separate reviewed schema can express the new
comparison. No held-out, Task 10, provisioning, Docker or final-4 work is included.
