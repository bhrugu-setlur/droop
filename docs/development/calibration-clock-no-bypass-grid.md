# Clock switching device-reuse diagnostic

The user authorized continuing until full calibration starts. D21 stopped with
six launches, two returns and no complete condition. Its failed clock34/1/4
level0 waveform ends exactly at the input-ramp start, before input voltage rises;
ngspice reports a timestep-too-small error. This locates the failure but does
not identify its cause. Preserve D21 and all earlier evidence.

This fixed hypothesis returns to D17 Gear/default order2 and ITL4=1000000.
Only clock switching decks add `option bypass=0` before `run`, forcing device
recalculation instead of conditional reuse. Static controls and other cells keep
D17 bytes. Clock CHGTOL4e-20/TRTOL0.25, EDF TRTOL0.5, others1 and RELTOL7.5e-7
remain fixed, as do physical inputs, source points, timesteps and accuracy gates.
The change is unproven and may increase CPU use.

Pinned ngspice47 source connects `com_option` through `cp_vset` and `if_option`
to `TSKbypass` (`cktsopt.c`), then `CKTbypass` (`cktdojob.c`). BSIM4v5 uses this
flag when deciding whether to reuse device currents and charges (`b4v5ld.c`).
The normal option table does not print this flag. The appended dynamic
`echo bypass = $bypass` records the accepted front-end variable; this is not a
direct readback of the internal circuit field. Source identities and the exact
partial-waveform observation are retained with the launch preparation.

The exact [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-no-bypass-grid.json),
[contract](../../fixtures/cell-current/full51-clock-no-bypass-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-no-bypass-grid-deck-matrix.json)
freeze all98 clock-grid conditions and three regressions:101 conditions,
909 fresh calls,363 distinct decks and zero aliases. The fixed first four are
34/1/4,34/1/6,35/0/2,34/1/1; remaining coordinates keep D17 relative order.
Exactly294 switching decks gain the two control lines;615 others remain identical.

Only `full51-clock-no-bypass-grid-20261015-r2-1` through
`diagnose-full51-precision` is admitted. Require exactly one integer-zero bypass
readback for clock switching and none elsewhere. Missing canonical cell/role,
held-out roles, missing/wrong/duplicate readbacks and broader routes refuse.
Legacy profiles and approval bytes retain their meaning.

Bounds remain four workers,120-second children,two hours,64GiB reservation,
32MiB raw/one million samples,1MiB streams/cases,8MiB terminal, AC/open lid
and more than80GiB free against40GiB estimated storage. No retry,resume,override
or cross-attempt reuse. Require checked code, one independent implementation
review, a clean identified executable and actual independent native admission.
Bind sealed stopped diagnostics and genuine prerequisite records before launch.

Only an actual101-condition pass, strict replay and independent evidence review
may promote the exact recipe to a new unchanged690-condition qualification.
Storage checks and full admission follow a genuine690 pass. This diagnostic
authorizes no full run,model or held-out references. Standing authorization does
not claim approval of this specific numerical hypothesis.

## Simple Explanation

Make the simulator recalculate the clock devices during each transition, then
check whether that clears the known failures under the same accuracy limits.
