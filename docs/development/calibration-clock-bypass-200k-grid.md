# Clock switching intermediate iteration diagnostic

The user authorized continuing until full calibration starts. D23 stopped with
zero complete conditions:clock34/1/4 switching level0 reported timestep too
small after22.246250833seconds,at the input-ramp start. Its two returned calls
cannot establish a complete comparison. D22's one-million limit passed34/1/4
and35/0/2,but34/1/6 switching level1 timed out at120.006569416seconds.

Test an intermediate ITL4=200000 only for clock switching,keeping switching
bypass0. Against D23,294decks change exactly one iteration token;615others are
identical. Controls and other cells retain1M. The hypothesis is unproven; source
shows iteration exhaustion triggering timestep backoff,but does not establish
linear CPU cost,a unique cause or a remedy. No specific parameter approval by
the user is claimed.

The [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-bypass-200k-grid.json),
[contract](../../fixtures/cell-current/full51-clock-bypass-200k-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-bypass-200k-grid-deck-matrix.json)
freeze101conditions/909fresh calls/363distinct decks/zeroaliases. The four
priority coordinates and remaining order are unchanged. Physical inputs,PWL
source points,maximum timesteps,Gear/defaultorder2,clockCHGTOL4e-20/TRTOL0.25,
EDF0.5/others1,RELTOL7.5e-7 and every accuracy gate remain unchanged.

Only `full51-clock-bypass-200k-grid-20261015-r2-1` through
`diagnose-full51-precision` may run. Canonical cell/role bind both caps and
bypass readback;wrong/missing/duplicate values,missing context,held-out roles
and broader routes refuse. Frontend acceptance is not direct internal circuit
or device-path observation. Legacy approval bytes and public serialization
retain their meaning.

Require D23's independently reviewed sealed archive,checked code,a clean pinned
build and actual independent admission. Keep four workers,120-second children,
two hours,64GiB reservation,32MiB raw/one million samples,1MiB streams/cases,
8MiB terminal,AC/open lid and80GiB free against40GiB estimate. No retry,resume,
override or cross-attempt reuse. Only actual101pass,strict replay and independent
evidence review may promote this exact recipe to unchanged690 qualification;
full storage/admission follows a genuine690pass. No model or held-out work.

## Simple Explanation

Give difficult clock-switching steps more attempts than the failed low setting,
while retaining the same accuracy checks and time limits.
