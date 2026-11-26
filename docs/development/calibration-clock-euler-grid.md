# Clock-only backward Euler diagnostic

The user authorized continuing until full calibration starts. D19 Gear/order1
stopped after125 launches and121 returns; twelve complete conditions passed and
89 were incomplete. Its clock34/1/4 switching level0 reached120.007035667seconds.
Preserve its stopped result, original followthrough errors, strict twelve-case
replay, capture and independent blocked audit. D17/D18 and earlier stopped
qualifications remain blocked. No complete-grid pass is established.

This fixed hypothesis changes only clock `method=gear` to `method=trap` from
D19. Clock `maxord=1`, CHGTOL4e-20/TRTOL0.25, EDF TRTOL0.5, others1 and
RELTOL7.5e-7 remain fixed. Other cells retain Gear without an emitted order
option. Physical inputs, source points, maximum timesteps and accuracy limits
are unchanged. The [ngspice47 manual](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf),
section11.1.4, documents trap/order1 as backward Euler. Its predictor and
error-control paths differ from Gear/order1; this supports a distinct hypothesis
and does not prove a remedy or a unique timeout cause. Earlier global backward
Euler tests had adverse nonclock results; they do not establish this clock-only
recipe. No global integration change is admitted.

The exact [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-euler-grid.json),
[contract](../../fixtures/cell-current/full51-clock-euler-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-euler-grid-deck-matrix.json)
freeze the same101 ordered conditions,909 fresh requests,363 distinct decks
and zero aliases. All882 clock decks change one method token from D19;27 other
decks are byte-identical. Label `full51-clock-euler-grid-20261015-r2-1` is
single-use through `diagnose-full51-precision`. No retries, resume or overrides.

Runtime readback must establish TRAPEZOIDAL/MaxOrder1 for every returned clock
call; other cells require GEAR/MaxOrder2. Canonical cell and calibration role
are required at deck, direct/effective-settings, run-context and metric
boundaries. Private verified context adds no portable evidence fields. Missing
context, held-out roles and mismatched methods refuse; legacy profiles retain
their declared methods and serialized facts.

Bounds remain four workers,120-second children,two hours,64GiB reservation,
32MiB raw/one million samples,1MiB streams/cases,8MiB terminal. Require
AC/open lid and more than80GiB free against40GiB estimated storage.

Admission keeps the genuine seven-pass and stopped-qualification prerequisites
and exact D17 records enforced by the existing no-follow reader. The final
operator protocol additionally binds sealed D18 and D19 archives and actual
records. Require one independent implementation review, clean identified build
and actual independent native admission. Standing authorization does not claim
parameter-specific user approval; legacy approval bytes stay unchanged.

Only an actual101-condition pass, strict replay and independent evidence review
may promote the exact recipe to a new unchanged690-condition qualification.
Separate storage checks and full-run admission follow a genuine690 pass. This
diagnostic admits no full calibration, model or held-out references.

## Simple Explanation

Try the documented first-order clock integration mode. It must finish within
the same time limit and pass every existing accuracy check.
