# Complete clock-grid charge-floor diagnostic

The user authorized resolving calibration blockers and continuing until full
calibration starts. The preceding clock-quarter-grid attempt stopped after
142 returned calls and14 passing complete conditions. Clock34/1/6 level1 hit
its120-second limit at120.004033084seconds; a peer was cancelled. The simulator
printed the same input-corner time repeatedly, but no unique cause is proved.
The original terminal, failed automatic followthrough, partial capture and
separate strict replay of14 completed conditions must remain unchanged.

The next fixed hypothesis changes only the clock buffer's charge-error floor
from4e-20 to8e-20 coulombs, for all roles and levels. The existing implementation
uses this floor to avoid roundoff-driven tiny steps. Increasing it is a solver
hypothesis, not a relaxation of any comparison limit. Clock TRTOL0.25, EDF0.5,
other cells1 and RELTOL7.5e-7 remain fixed. Physical waveforms, source points,
maximum timesteps, all other solver settings and accuracy gates stay unchanged.

The [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-charge-grid.json),
[contract](../../fixtures/cell-current/full51-clock-charge-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-charge-grid-deck-matrix.json)
freeze all98 clock-grid conditions plus13/0/1,47/6/4 and71/1/1:
101 conditions,909 fresh calls,363 distinct decks. Equal decks remain separate
fresh calls. The label is `full51-clock-charge-grid-20261015-r2-1` through
`diagnose-full51-precision`. No aliases, retries, resumption or runtime overrides.

This separate arm reuses the101-condition diagnostic scope: four workers,
120-second children, two hours total,64GiB reservation,32MiB raw files,
one million samples,1MiB streams/cases and8MiB terminal. Require AC power,
an open lid and more than80GiB free against40GiB estimated storage. Original
profiles keep their exact behavior and limits.

Admission requires the genuine seven-pass baseline and stopped qualification
records, plus the exact stopped clock-grid terminal, initiating failure and
separate partial replay/receipt. Retained no-follow handles reject missing or
symlinked records. The final launch protocol must bind the independently
reviewed sealed stopped archive. Actual independent admission remains required;
this document and the broad user instruction do not fabricate a parameter-specific
approval or a passing result. Legacy approval bytes stay unchanged.

Only a real101-condition pass, strict replay and independent evidence review
may justify promoting this recipe. A fresh unchanged690-condition qualification,
separate storage review and actual full-run admission are still required.
There is no model, full-calibration or held-out route for this diagnostic profile.

## Simple Explanation

Test whether one numerical setting helps the clock simulation finish. Every
result must still meet the original accuracy and runtime rules.
