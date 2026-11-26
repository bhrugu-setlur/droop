# Seven-condition clock diagnostic

The user authorized resolving calibration blockers and continuing until full
calibration starts. This fixed diagnostic follows the stopped
`clock-truncation-qualification-20261015-r2-1`: 183 of 690 conditions validated;
clock-buffer condition 34/2/1 at switching level 1 reached the original
120-second child limit. Its unique simulator cause is not established.

The preceding clock setting, TRTOL 0.5, passed 34/2/1 but timed out at 34/3/3.
TRTOL 0.75 passed the fixed six-condition comparison, including 34/3/3, but the
following qualification timed out at 34/2/1. The new 0.625 setting is a fixed
midpoint hypothesis. These results do not establish monotonic improvement or
a causal explanation.

The diagnostic keeps the previous six coordinates and adds 34/2/1:
13/0/1, 34/1/3, 34/1/6, 34/2/1, 34/3/3, 47/6/4 and 71/1/1. Each receives all
three roles and three refinement levels: **63 fresh calls, 57 distinct decks**.
The six predetermined duplicate control decks are separate fresh calls,
scheduled before outcomes are known. They are neither aliases nor retries.

Only CLK TRTOL changes, from 0.75 to 0.625. EDF retains 0.5; other cells retain
1. RELTOL stays 7.5e-7. Physical inputs, source points, time steps, numerical
budgets and every accuracy limit remain unchanged. The profile, contract and
all rendered decks have separate exact identities in the corresponding
`full51-clock-truncation-five-eighth` fixtures.

The route binds the genuine closed stopped qualification, its initiating
failure and strict replay, plus the original closed six-pass comparison. Its
only label is `full51-clock-truncation-five-eighth-20261015-r2-1`. It requires
the reviewed clean build, readiness/provenance, AC power, an open lid and actual
independent native admission. Resources remain four workers, 120 seconds per
child, 30 minutes total, 4 GiB per attempt, 32 MiB per raw, one million samples,
1 MiB per stream/case, 8 MiB per terminal and a 40 GiB free-disk floor. Batches
contain 36 and 27 calls; source staging remains bounded to four conditions.

This profile admits only the seven-condition diagnostic. All seven must pass
the unchanged accuracy/resource gates and independent evidence review before
an explicit recipe promotion. Promotion still requires the unchanged ordered
690-condition qualification and separate full-calibration admission. This
diagnostic creates no model or held-out references and establishes no broader
accuracy, performance or signoff claim.
