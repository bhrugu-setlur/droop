# Clock-only first-order diagnostic

The user authorized continuing until full calibration starts. D17 stopped with
14 complete passing conditions and a clock timeout. D18 changed the charge-error
floor, returned128 calls and13 complete passing conditions, and stopped on a
different clock timeout. These different cases and levels do not establish a
unique cause. Preserve both original results, automatic-followthrough errors,
partial captures and strict partial replays. Neither recipe is qualified.

This exact new profile adds `.option maxord=1` to every clock role and level of
the D17 recipe. It retains `method=gear`, CLK CHGTOL4e-20/TRTOL0.25, EDF TRTOL0.5,
other cells1 and RELTOL7.5e-7. All other deck bytes, physical inputs, source
points, maximum timesteps and numerical accuracy rules remain unchanged.

Read-only inspection of the pinned ngspice47 release source archive
SHA-256 `894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`
shows option assignment accepts Gear/maxord1; setup copies it without raising
the order. `nicomcof.c`'s shared Gear coefficient solve gives1/dt,-1/dt at
order1; `niinteg.c` then uses current and previous charge. `dctran.c` cannot
promote above1 when maxord is1. This is a source-supported first-order Gear
hypothesis. The [ngspice47 manual](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
documents backward Euler with trap/maxord1, rather than this exact Gear spelling.
Gear and trapezoidal predictor/error-control paths need not be identical.

The hypothesis is that fixed first-order history may avoid the observed stall.
The solver already uses order1 at breakpoints, so this is not a demonstrated
cure. Every unchanged accuracy and runtime gate must pass. Native diagnostic
readback must report GEAR and MaxOrder1 for every returned clock invocation;
missing context, held-out roles, order2 or the wrong method must refuse.
Older profiles keep their exact behavior.

The [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-first-order-grid.json),
[contract](../../fixtures/cell-current/full51-clock-first-order-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-first-order-grid-deck-matrix.json)
freeze all98 clock conditions plus13/0/1,47/6/4,71/1/1:101 conditions,909 fresh
calls and363 distinct decks. Identical controls remain separate fresh calls.
Use only label `full51-clock-first-order-grid-20261015-r2-1` through
`diagnose-full51-precision`. No aliases, retries, resume or runtime overrides.

Bounds remain four workers,120-second children,two hours,64GiB reservation,
32MiB raw/one million samples,1MiB streams/cases and8MiB terminal. Require
AC/open lid and more than80GiB free against40GiB estimated storage.

Admission retains the genuine seven-pass and stopped-qualification prerequisites
and exact D17 timeout/partial replay enforced by the existing no-follow reader.
The final operator protocol must additionally bind the independently reviewed
sealed D18 archive and actual records. A single independent implementation
review, clean identified build and actual independent native admission remain
required. Standing authorization does not fabricate parameter-specific user
approval. Legacy approval bytes remain unchanged.

Only an actual101-condition pass, strict replay and independent evidence review
may promote this recipe for the unchanged690-condition qualification. Separate
storage review and actual full-run admission follow a genuine690 pass. No full
calibration, model or held-out route is admitted by this diagnostic profile.

## Simple Explanation

Test a different way for the clock simulation to step forward in time. It must
still finish within the same time limit and meet every existing accuracy check.
