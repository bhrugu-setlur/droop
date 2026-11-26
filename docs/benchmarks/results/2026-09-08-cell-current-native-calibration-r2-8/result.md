# Calibration attempt 8: BLOCKED

Reviewed build `3ea10107b0b8accd5f991f933ae1320a96187666` ran fresh label
`calibration-20260908-r2-8` under standing calibration authority. In 509.12 seconds
it completed 198 native children/parsed proofs and validated 21 conditions,
including every inverter condition. No library or accuracy result exists.

The next case (event 2: NAND2 A rise with B low, middle slew, minimum load)
failed refinement with `current jump topology differs`. All nine traces passed
production parsing, reference validation, measurement and controls in offline
replay. The event traces produced jump counts 1, 0, 0. At the first source corner,
the coarser trace crosses the 1 microamp candidate threshold in one interval;
finer traces split the corresponding change into individually smaller intervals.
The coarser reconstructed jump amplitude is about 1.035 microamps.

Read-only piecewise-linear raw comparisons, without time mapping or reconstruction,
have full-window maxima 0.478151 and 0.440294 microamps, both below the original
1 microamp limit. These diagnostics do not change this failed result. They support
an explicit comparison-route correction: retain the original full-window maximum
check when it passes, and require the one-sided route when it does not. Any such
revision needs its own reviewed exact profile/build and fresh label; it is not an
implicit reinterpretation of this profile or a changed numerical tolerance.

The final-state observation correction cleared the preceding settling failure.
All 198 raw/deck sets, 198 parsed proofs, diagnostic streams, actual review and
operator records are preserved. The other 734 conditions were not run. This label
and measured build remain consumed and immutable. No held-out, Task 10, Docker,
source provisioning, R3 or final-4 work occurred.
