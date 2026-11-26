# Clock switching 500000-iteration diagnostic

The user authorized continuing until full calibration starts. D24 stopped with
zero complete conditions:clock34/1/4 switching level0 exited1 after43.368213417s.
Five returned calls do not form a complete comparison. Its75,152-point failed
raw ends just beyond the ramp start,before the requested27ns stop. D22's1Mcap
passed34/1/4 and35/0/2,but34/1/6 switching level1 timed out120.006569416s.

This fixed test raises only clock-switching ITL4 from200000 to500000,retaining
switching bypass0. Exactly294D24decks change one token;615remain identical.
Controls and other cells keep1M. The new ceiling is unproven;there is no claim
of linear CPU cost,a unique failure cause or a remedy. No specific parameter
approval by the user is claimed.

The [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-bypass-500k-grid.json),
[contract](../../fixtures/cell-current/full51-clock-bypass-500k-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-bypass-500k-grid-deck-matrix.json)
freeze101conditions/909fresh calls/363distinct decks/zeroaliases. All priority
coordinates and remaining order are unchanged. Keep physical inputs,PWL source
points,maximum timesteps,Gear/defaultorder2,clockCHGTOL4e-20/TRTOL0.25,
EDF0.5/others1,RELTOL7.5e-7 and every accuracy rule unchanged.

Only `full51-clock-bypass-500k-grid-20261015-r2-1` through
`diagnose-full51-precision` may run. Canonical cell/role bind the cap and bypass
readback;wrong/missing/duplicate values,missing context,held-out roles and
broader routes refuse. Frontend bypass acceptance is not direct internal
circuit/device-path observation. Legacy approval and serialization stay fixed.

Require D24's independently reviewed sealed archive,checked code,a clean pinned
build and actual independent admission. Bounds remain4workers,120-second
children,two hours,64GiB reservation,32MiB raw/one million samples,1MiB
streams/cases,8MiB terminal,AC/open lid and80GiB free against40GiB estimate.
No retry,resume,override or cross-attempt reuse. Only actual101pass,strict
replay and independent evidence review may promote this exact recipe to the
unchanged690qualification;full storage/admission follows a genuine690pass.
No model or held-out work is authorized by this diagnostic.

## Simple Explanation

Let difficult clock-switching steps try more internal solver attempts,while
keeping the same accuracy checks and time limits.
