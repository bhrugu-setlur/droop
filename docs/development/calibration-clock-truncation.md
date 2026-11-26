# Clock-buffer truncation comparison

The user authorized continuing calibration recovery until a full calibration
starts. The first cell-scoped recipe passed its original five conditions, then
its fresh qualification stopped on clock-buffer condition 34/3/3, switching
level 2, at the unchanged 120-second child limit. Its saved stdout reaches the
input breakpoint; that does not establish a unique numerical cause. All
original records and the failed automatic capture remain retained.

This follow-up changes only clock-buffer TRTOL from 0.5 to 0.75. EDF retains 0.5,
other cells retain 1, and RELTOL remains 7.5e-7. Source points, physical inputs,
charge/voltage/time refinements, comparison rules and every accuracy limit
remain unchanged. The explicit [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-truncation-three-quarter.json),
[contract](../../fixtures/cell-current/full51-clock-truncation-three-quarter-approved-contract.json)
and [deck matrix](../../fixtures/cell-current/full51-clock-truncation-three-quarter-deck-matrix.json)
are bound by exact hashes; they admit no broader route or arbitrary override.

The ordered conditions are 13/0/1, 34/1/3, 34/1/6, 34/3/3, 47/6/4 and 71/1/1.
They cover the original five problems and the new timeout. Three roles and
three levels require 54 fresh calls. Six static-control decks are identical
across clock slews, giving 48 distinct decks. Those six calls are scheduled
fresh before results are known; they are neither aliases nor retries.
Four workers use batches of 36 and 18 within the original 4 GiB budget, with
120 seconds per child, 30 minutes overall, 32 MiB raw/one million samples,
1 MiB streams/cases,8 MiB terminal and 40 GiB free before launch. AC power and
an open lid are required. There is no retry, resume or cross-attempt reuse.

The executable checks the genuine five-pass predecessor and actual stopped
qualification/timeout/replay records through the retained no-follow evidence
anchor before reserving a label. Ordinary tests use synthetic processes and
data. A checked clean build, independent implementation and experiment review,
and actual launch admission are required before this comparison starts.

All six conditions must pass unchanged gates and strict production replay,
with independent evidence review. Only then can the same recipe be explicitly
promoted for another unchanged 690-condition qualification. Full calibration
still requires separate storage and actual admission; held-out acceptance and
its explicit approval remain separate. No accuracy or full-grid pass follows
from merely starting this diagnostic.

## Simple Explanation

Try an intermediate clock-buffer setting on the five earlier problems and the
new timeout. Keep all accuracy and time limits fixed, then qualify a passing
recipe before launching the full run.
