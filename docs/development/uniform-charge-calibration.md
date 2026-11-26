# Uniform charge tolerance for the remaining two conditions

The provisional profile
`fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-provisional.json`
uses SHA-256 `95f407c1c35372003166634cf5aa6bdd284d6bad27621f94805253ae2246d2f4`.
Its sole JSON change from the subfeature profile is:

```json
"charge_tolerances_c": [6.25e-23, 6.25e-23, 6.25e-23]
```

This tightens ngspice's charge tolerance uniformly across the existing 250, 125
and 62.5 fs timestep levels. The voltage-tolerance schedule, Gear integration,
Newton tolerances, input waveforms, cell models, comparison revision 14, numerical
acceptance limits, recording format and resource bounds remain unchanged.
The profile is explicit and provisional; older profiles and their evidence are
preserved. No default profile or existing approval record is replaced.

## Evidence and selection

The remaining 52/0/0 and 55/0/2 failures were reproduced exactly. A factorial
experiment isolated timestep, charge tolerance and voltage tolerance: all three
vary between the original middle and finest decks. Voltage tolerance had no
observed effect in this matrix. For 52/0/0 the source-corner discrepancy followed
charge tolerance; for 55/0/2 the bad jump estimate occurred at the original finest
combination of timestep and charge tolerance.

The fixed charge-refinement ladder reached three settings, 6.25e-23, 3.125e-23 and
1.5625e-23 C, that passed every pairwise current comparison across both 62.5 and
31.25 fs steps: **15 of 15 pairs for each condition**. Independent reconstruction
checks also passed. This supports choosing the least tight charge setting in that
observed stable region, 6.25e-23 C. The choice changes the simulator calculation;
it does not choose a comparator or adjust an error limit to obtain a pass.

Further event diagnostics at the original 250 and 125 fs levels completed the
candidate's original three-level schedule. All three current pairs per condition
passed, including the extra coarse/finest comparison. Worst comparison errors
were 0.474403 microamps for 52/0/0 and 0.779203 microamps for 55/0/2. The worst
one-sided jump discrepancy for 55/0/2 was 0.026030 microamps. No estimator rewrite,
source-corner shift, smoothing, sample deletion or support-width change was needed.

See the [retained diagnostics](../benchmarks/results/2026-09-21-cell-current-two-condition-factorial/result.md).
These are focused current-component checks on fresh native event traces. Initial
and final controls, the complete refinement workflow, signature resampling and
the remaining conditions were not validated under this profile. They do not
establish 756/756 calibration success or held-out model accuracy.

## Exact binding and next measurement

Parsing, comparator flags, runtime options and calibration admission recognize
only the exact new profile bytes with the existing calibration manifest. Old
review records cannot admit the new profile. The regression test checks all
6,804 generated decks: only the charge-tolerance token changes. It also checks
unchanged comparison/resource limits, inherited comparison flags, runtime settings,
malformed profiles and rejection of an old review binding.

Before official native calibration, prepare the required clean identified build
and independent review bound to this profile, with the existing READY prerequisites
and checked run admission. Run all event/control conditions with full recording
under the unchanged resource limits. The 31.25 fs refinement diagnostics used a
separate compact recording after full recordings exceeded the 16 MiB limit; that
format is not enabled by this profile. No native approval record or acceptance
run was created by this implementation.

## Simple Explanation

The last two comparisons need a more stable simulator calculation. A tighter
charge tolerance makes both pass the same current checks, without making those
checks easier. The complete calibration still needs to verify the new setting.
