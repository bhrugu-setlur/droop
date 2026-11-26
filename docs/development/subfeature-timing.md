# Separate raw turning-point timing (comparison revision 14)

This development rule addresses unresolved timing inside grouped raw current
features. It is isolated behind
`fixtures/cell-current/reference-profile-r2-calibration-subfeature-provisional.json`,
SHA-256 `ef39acd198312c8154a50440ece8fe8e098580866b0c980cb3c251b2cd4c4abc`.
The sole JSON addition to revision 13 is:

```json
"raw_subfeature_timing": "mutual_nearest_turning_points"
```

Original profiles retain their behavior. Native decks, reconstruction, numerical
limits, input corners, simulation settings and resource limits do not change.
The profile requires its own exact review binding before native use. This work
creates no native approval record and launches no simulator or acceptance run.

## Rule

A detector cluster may contain several nearby current dips. One cluster midpoint
or halfway crossing cannot always identify each of them. Independently on each
comparison curve, detect extrema using a reversal of at least half the existing
1 microamp budget. An extremum qualifies only when its incoming 1 fs net change
exceeds the same half-budget. Slow peaks, smaller ripples, flat extrema, points
near reconstructed jumps, and points within 1 fs of a prescribed input corner
do not become extra landmarks. The existing 64-feature bound also applies.

The incoming excursion must begin at the preceding significant extremum within
100 fs, the existing temporal-resolution limit. A sharp endpoint on a long drift
is not an independently bounded excursion and keeps the previous timing rule.
This qualification matters: a broad prototype treated the end of an 8 ps drift
as a new landmark and regressed 50/0/1. A proposed crossing-priority guard did not
resolve that regression and incorrectly suppressed one useful pair; it was not
retained. The complete-excursion qualification follows the observed topology,
without consulting a pair's pass/fail result.

Pair remaining turning points only when they have the same direction and are
mutual nearest neighbors within 100 fs. Exact nearest-distance ties do not pair.
Do not pair across a prescribed source corner. These pairs replace old raw or
unmatched-jump landmarks only in their existing 100 fs grouping neighborhoods;
other baseline landmarks remain. Report the new pairs, retained and replaced
baseline pairs, and original raw-feature timing metadata separately.

The existing mapper still requires strictly ordered landmarks and fixed window
endpoints. All raw samples, current values, jump one-sided checks, reconstruction
support, unaligned charge/energy checks, and 1 microamp mapped shape/resampling
limits remain. There is no optimization against the pair's error and no retry of
another rule based on whether a comparison passes.

## Scope and unresolved cases

The original focused prototype recovered 70/0/1, 70/0/2 and 78/1/0 from the five
remaining failures. Its full replay also exposed one regression, 50/0/1. The
production rule therefore requires an independently bounded incoming excursion,
with a regression test rejecting the sharp endpoint of a long drift. The final
production replay passes **754 of 756 conditions**, recovering those three cases
with no regressions from revision 13. The two remaining failures are 52/0/0 and
55/0/2. The 76-case ringing diagnostic retains 73 rejections and the same three
previous exceptions; its test-only comparison override is labeled in every row.

`tools/check full` passes: 1,034 Rust tests passed, five ignored; 21 Python tests
ran, with 18 passed and three skipped. Formatting and whitespace checks pass.
An independent software review found no actionable or blocking issues. See the
[retained result and evidence](../benchmarks/results/2026-09-21-cell-current-subfeature-replay/result.md).

52/0/0 still needs a different remedy. Attempts to add rise/fall landmarks to its
post-corner dip/recovery did not establish a robust pass under the fixed current
limit. These more flexible rules are not implemented.

55/0/2 still fails the one-sided jump estimate. A diagnostic that retained wider
transition samples instead exposed a later smooth mismatch of about 1.489
microamps at +6.627 ps. Widening the frozen stencil or deleting those raw samples
would not establish reference convergence. Those estimator/classification
experiments are not implemented either.

A fresh native experiment would require the existing clean-build, independent
contract/code review and exact admission binding. Repeating the unchanged native
settings is not an established fix. These offline checks are reference-consistency
evidence, not held-out model accuracy.

## Simple Explanation

Separate nearby dips need separate timing points. Only identifiable short
excursions qualify for the new rule. The same pass limits still apply, and the
two corner/jump discrepancies remain unresolved.
