# Independent diagnosis of calibration attempt 4

Date: September 8, 2026
Scope: offline scientific/representation assessment, not implementation or run approval.
Reviewed execution: `calibration-20260908-r2-4`, build `8d2d68861b696d020c39a01438d5d7a4e42a7b9f`.

**Assessment:** The saved evidence supports a substantial unresolved interaction between sharp current transitions and the required continuous piecewise-linear, pointwise-maximum comparison. It does not establish that every possible numerical setting must fail. I found no identifiable PowerScope parsing, alignment or comparison bug that explains these discrepancies and would justify another routine software fix now.

## Independently checked evidence

I read the first three saved native raw files and their deck and independently recomputed full-window union-of-knots signed-current differences, including zero crossings in the absolute-error integral:

| Level pair | Maximum difference | Integrated absolute difference |
| --- | ---: | ---: |
| 0/1 | 29.7975746 microamps | 2.491608826e-20 C |
| 1/2 | 32.5121662 microamps | 1.321091054e-20 C |

These agree with the retained diagnostics to numerical roundoff. Both maxima exceed the unchanged 1 microampere ceiling. All three measured origins are exactly the same floating-point value, `1.0000000000000002e-8` s; an inter-level event-origin shift is not the cause here.

At the first ramp corner, all three traces contain the same corner timestamp and almost-zero supply current. Their first post-corner intervals are approximately 1.97312e-19, 9.86578e-20 and 4.93297e-20 seconds. Current immediately changes to roughly -65 to -72 microamps and subsequently approaches about -78.5 microamps. At level 1's first post-corner knot, interpolation of level 0 gives about -36.1042 microamps while level 1 reports -65.9018 microamps: the resulting 29.7976 microampere mismatch is directly in the retained raw representation.

A second transition near aligned +5.99525 ps remains well outside the source-corner neighborhood. V(out) crosses the 1.8 V supply from above while V(in) is smoothly ramping near 1.54748 V. The current changes from about -23.75 toward -43 microamps, with level-dependent transient values reaching about -50.7 microamps over intervals of order 1e-17 seconds. This coincident voltage crossing suggests a device/model or solver transition worth locating, but the saved output alone does not prove an intrinsic compact-model discontinuity or identify its implementation cause. Ignoring source corners would leave the separately reported 9.63/8.61 microampere mismatches and would violate the present contract anyway.

Raw SHA-256 identities used:

- Level 0: `b11827bb61782490fc335211fc439f96184c910aaa94aad89348bcc95ac06094`.
- Level 1: `37de64faf3c2db87b88d1c25b84b3275db092c45a412060aa50fabddcd3122c6`.
- Level 2: `4e5b6d4fae96ae4b8b7a70127e226c8858645c28b3832f23c9e4b9ba2f412816`.

## Interpretation and smallest valid next action

For a true current jump, shrinking a continuous interpolation interval can drive integrated disagreement toward zero while leaving a large pointwise maximum when adjacent levels place their post-jump samples differently. The observed corner pattern is consistent with this mechanism. A denser model grid cannot change the already failing raw-reference maximum; small integrated error cannot substitute for the separate maximum-current gate. Neither the four failures nor this consistency proves an unavoidable mathematical contradiction for every possible solver schedule.

Preserve attempt 4 as BLOCKED and pause speculative native tolerance changes. The smallest justified next action is a narrow explicit contract proposal addressing how discontinuities are represented and compared. A candidate proposal can retain every raw sample and separately define one-sided jump amplitudes, jump timing, smooth-segment current error and integrated error. It must state openly that this changes the current union-of-continuous-knots maximum definition, cover internal as well as source transitions, and receive explicit scientific-contract authorization before implementation or another measurement using it. Numerical bounds must follow the intended physical claim, not be chosen merely to admit these failed traces. Smoothing the input is a different stimulus amendment and is not an equivalent routine fix.

If the existing linear-PWL stimulus and strict full-window maximum definition must remain exactly unchanged, calibration remains blocked pending a concrete, source-backed numerical mechanism that can meet them. The present evidence does not identify such a fix. Native convergence, a calibration candidate and held-out accuracy remain unestablished. No simulator was run, no protected data was changed, and no implementation approval is issued by this diagnosis.
