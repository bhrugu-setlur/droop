# Clock switching with second-order trapezoidal integration

D27 and D28 both stopped on34/1/6 switching level1 at the same finite prefix
with100000 and200000 iteration ceilings. D22's1M ceiling timed out there.
Test a different integration method for clock switching; no success,unique
cause,exact iteration count or timing remedy is established.

The [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-switching-trapezoidal-grid.json),
[contract](../../fixtures/cell-current/full51-clock-switching-trapezoidal-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-switching-trapezoidal-grid-deck-matrix.json)
freeze trapezoidal integration with explicit maxord2 only for clock switching.
Controls and other cells keep Gear/defaultorder2. All calls keepITL4=1000000;
clock-switching bypass0 remains. Relative to D22,294decks change method and
add the order option;615are identical. Canonical level,cell androle bind deck
rendering/readback;missing/invalid/held-out contexts and broader routes refuse.

Keep101conditions/909fresh calls/363distinct/zeroaliases,priority order,physical
inputs,PWL points,timesteps,clockCHGTOL4e-20/TRTOL0.25,EDF0.5/others1,
RELTOL7.5e-7 andeveryaccuracy gate fixed. Bounds remain4workers,120-second
children,two hours,64GiB cap,32MiB raw/one million samples,1MiB streams/cases,
8MiB terminal,AC/open lid and80GiB free against40GiB estimate. Manual progress
observations only;no profiling,retry,resume,override or prior-call reuse.

Require independently sealed D28 evidence,checked code/clean build and actual
independent admission before only the new fixed diagnostic label. Legacy
approval bytes stay fixed. Only actual101pass,strict replay and independent
evidence review may promote this recipe to unchanged690qualification;full
storage/admission follows a genuine690pass. No model orheld-out work here.

## Simple Explanation

Test a different numerical integration method for clock switching while keeping
controls,physical inputs,accuracy checks and resource limits fixed.
