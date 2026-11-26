# Clock-only transient iteration diagnostic

The user authorized continuing until full calibration starts. Preserve the
stopped D17/D18/D19/D20 diagnostics and earlier qualifications. D19 and D20
both reached the 120-second limit at clock34/1/4 switching level0. Their121
common returned raw sample bodies are identical; neither failed trajectory nor
an exact iteration count is available. D20 stack sampling did not run.

This fixed hypothesis returns to D17's Gear/default order2 recipe and changes
only clock `ITL4=1000000` to `100000`. Other cells keep1000000. Clock
CHGTOL4e-20/TRTOL0.25, EDF TRTOL0.5, others1 and RELTOL7.5e-7 remain fixed.
Physical inputs, source points, maximum timesteps and accuracy gates stay fixed.

The retained, pinned ngspice47 source shows `NIiter` returning `E_ITERLIM`
when its iteration count exceeds the ceiling (`niiter.c:271–284`). Transient
analysis then rejects that attempted point and divides the timestep by8
(`dctran.c:709–741`). A smaller ceiling could spend less time before backoff;
it could also fail to converge. Historical clock ITL4=1000 failed under an older
recipe. This100000 hypothesis retains100 times that headroom and claims no
established timeout cause or remedy.

The exact [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-iteration-grid.json),
[contract](../../fixtures/cell-current/full51-clock-iteration-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-iteration-grid-deck-matrix.json)
freeze the same101 conditions,909 fresh requests,363 distinct decks and zero
aliases. The first four conditions are34/1/4,34/1/6,35/0/2,34/1/1; every other
condition keeps its D17 relative order. This tests known failures earlier while
retaining all98 clock-grid conditions and three regressions. All882 clock decks
change only the ITL4 token from D17;27 other decks are byte-identical.

Only label `full51-clock-iteration-grid-20261015-r2-1` through
`diagnose-full51-precision` is admitted. Runtime readback must verify the
cell-bound iteration limit and genuine Gear/order2 settings. Missing canonical
cell/calibration role, held-out roles and wrong observed limits refuse. Legacy
profiles, approvals and their serialized evidence keep their meaning.

Bounds remain four workers,120-second children,two hours,64GiB reservation,
32MiB raw/one million samples,1MiB streams/cases,8MiB terminal, AC/open lid
and more than80GiB free against40GiB estimated storage. No retry, resume,
override or cross-attempt reuse. Require checked code, one independent
implementation review, a clean identified executable and actual independent
native admission. The launch protocol must bind sealed stopped diagnostics and
their genuine records; existing no-follow prerequisite admission stays intact.

Only an actual101-condition pass, strict replay and independent evidence review
may promote this exact recipe to a new unchanged690-condition qualification.
Storage checks and full-run admission follow a genuine690 pass. This diagnostic
authorizes no full run, model or held-out references. Standing authorization
does not claim parameter-specific approval.

## Simple Explanation

Let a difficult clock step try a smaller timestep sooner, while keeping every
accuracy check and the same timeout. Test the known failures first.
