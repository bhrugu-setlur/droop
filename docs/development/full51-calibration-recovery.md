# Calibration recovery through the next full launch

The user instructed: “I approve, keep going until a full calibration has started.”
This authorizes investigation, the smallest supported corrections, focused
measurements, qualification, storage preparation and the next full calibration
after their actual checks and independent admission. It requires no repeated
routine start approval. It does not authorize held-out acceptance or changed
accuracy limits. Original specifications, approvals, measurements and seals stay
unchanged; each new stage has explicit identified inputs and unused outputs.

## Cell-scoped time-step test

The completed RELTOL 7.5e-7/TRTOL 1 comparison passed three of five conditions.
Its two failures were clock-buffer 34/1/3 and flip-flop 71/1/1. Global TRTOL 0.5
then stopped during MUX preparation, before a complete accuracy comparison.
That failure does not establish whether the two remaining cells benefit from
tighter time-step error control. Keep the already passing MUX recipe.

The new fixed test changes **TRTOL 1 to 0.5 only for Clkbuf16 and Edfxtp1**,
in all calibration roles and levels. All other cells retain TRTOL 1. RELTOL stays
7.5e-7. Keep every physical input, source point, maximum step, numerical pass
limit, integration method, charge/voltage tolerance and iteration setting.

The [approved contract](../../fixtures/cell-current/full51-cell-truncation-half-approved-contract.json),
[profile](../../fixtures/cell-current/reference-profile-r2-full51-cell-truncation-half.json)
and [45-deck matrix](../../fixtures/cell-current/full51-cell-truncation-half-deck-matrix.json)
bind only `full51-cell-truncation-half-20261014-r2-1`. The compact profile fits
the ordinary 4 MiB bound. Exactly 36 of the completed baseline's 45 decks change
one TRTOL token; 9 decks are identical. All 45 calls are fresh.

Use the existing actual three-record completed-baseline check, five ordered
coordinates, switching and both controls, three levels and 36+9 batching. Keep
four workers, 120-second children, 1,800 seconds total, 4 GiB reservation,
32 MiB raw/one million samples, 1 MiB streams/cases, 8 MiB terminal, AC/open lid,
more than 40 GiB free and a 12 GiB storage estimate. No aliases, retry, resume,
subset or runtime override. Operational failure stops and retains partial
evidence. Numerical failures remain failures. Every rendered deck and the clean
compiled build must pass actual independent admission before execution.

Only a complete five-of-five pass supports promoting this exact numerical
recipe to a separately identified qualification/full profile. Its qualification
and full-run prerequisites, resource bounds and independent admission still
apply. Never substitute old outputs for fresh calls or silently change a
hash-bound contract. No accuracy improvement or unique cause is promised.

## Simple Explanation

Test tighter time-step control on the two kinds of cell that still fail, while
keeping the multiplexer setting that already works. If the checks pass, continue
through the required larger checks and start the full calibration.
