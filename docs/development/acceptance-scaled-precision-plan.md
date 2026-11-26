# Scaled reference precision and a fresh held-out run (plan, October 21, 2026)

Status: in progress. Nothing here authorizes a native run. The frozen fixed
ceilings, consumed contracts and all original evidence stay unchanged.

## Why the last held-out run was invalid

In `acceptance-20261021-r2-full54-recovery-1`, 39 of the 47 completed
conditions failed reference precision. The fixed ceilings in
[acceptance-v2-preparation.md](acceptance-v2-preparation.md) (2 aC shape,
1.8 aJ energy, 1 uA averaged current, 2 ps timing, 2 aC static-control
activity) are ten times tighter than the *smallest possible* model allowance.
For events of 1-400 fC they demand 10-4,000 times more than the stated
ten-times margin over the allowance each prediction is actually graded by.

## Calibration-only test of the rule

`Ceilings::scaled` in `metrics/proposed_acceptance.rs` sets each ceiling to one
tenth of the matching `compare_curves` allowance for the finest reference. It
equals the fixed ceiling at every allowance floor and is never smaller.

The opt-in replay `POWERSCOPE_REPLAY_SCALED_PRECISION=1` scored all 4,116
retained calibration54 references (no ngspice, no held-out data). Calibration
traces use calibration recipes, so this is evidence about the rule, not a
held-out reference proof. Private outputs:
`target/scaled-precision-calibration-diagnostic-20261021`.

| Rule | Calibration references passing |
| --- | --- |
| Fixed ceilings (frozen) | 152 / 4,116 (3.7%) |
| Scaled ceilings | 3,069 / 4,116 (74.6%) |
| Scaled, raw level differences only (`Residuals::Excluded`) | 4,074 / 4,116 (99.0%) |

The adjacent ngspice levels agree closely: the raw level-to-level shape
difference never exceeds 1.01 aC in 8,232 pairs. Every shape, energy,
averaged-current and timing failure under the scaled rule came from the
representation residual, the gap between the raw curve and its
reconstructed/resampled copy. Predictions are graded against the raw finest
curve, so that residual does not enter the comparison. With it excluded,
every raw check uses at most 0.7% of its scaled ceiling. Second replay
outputs: `target/scaled-precision-calibration-diagnostic-20261021-raw`.

The only remaining failures are 42 conditions of event 57, an edfxtp_1 D-rise
event, on static-control activity (up to 1.19 times the ceiling). That
activity is closely converged across the three tested levels (for example
10.92 aC at each), so refining these settings is unlikely to change it; a
shared numerical bias at every level is not excluded. The existing control
settling, quiescence and level-to-level convergence checks already pass for
every condition.

## Decisions

1. Exclude the representation residual: approved October 21 (commit
   `0089cb986`).
2. Event 57 static-control activity: approved October 21 to drop the extra
   magnitude ceiling and keep the existing control settling, quiescence and
   convergence checks (option b; commit `3b954a1c3`). The rejected options
   were keeping the ceiling, which would invalidate event 57's slower
   conditions, or a looser ceiling chosen after seeing event 57.
3. Fresh held-out coordinates: approved October 21, see
   [held-out-coordinates-amendment.md](held-out-coordinates-amendment.md).

## Progress and remaining steps

1. Done: outer-twelfths held-out set (`c3c17ab1a`, `eaa7190b3`), and its 336
   predictions saved from clean commit `eaa7190b3` before any reference:
   `target/outer-twelfths-predictions-20261021`, index `0e511e5e`. A later
   source-only rebuild reproduced every file byte for byte
   (`predictions-corroboration.json`).
2. Done: the outer-twelfths reference policy
   (`reference-profile-r2-held-out-full54-outer-twelfths-proposed.json`,
   `3b954a1c3`) with the approved rule, and coordinate binding of every
   simulator run (`36b9143c8`). The raw 2 ps adjacent-timing gate and the
   other policy budgets are unchanged; on calibration the raw timing
   differences use at most 0.6% of 2 ps and every condition passes them.
3. Done: replay of the exact approved route from clean commit `3b954a1c3`:
   4,116 / 4,116 calibration references pass. Outputs:
   `target/scaled-precision-calibration-diagnostic-20261021-approved`.
4. Implemented October 22 (not yet reviewed): contract format
   `powerscope-native-full54-outer-twelfths-acceptance-contract-v1`, the
   read-only `prepare-acceptance54-outer-twelfths` command, launch selection
   by the contract's format, a separate catalogue marker that names the
   coordinate digest, refusal of both consumed labels, admission of the new
   policy, and a supervisor limited to this one fresh contract. The existing
   `accept` and `check-acceptance54` commands read the set from the contract.
   The preparation check on the real candidate and predictions reproduced
   deck index `566af585` and prediction index `0e511e5e`. Still needed: the
   source-only build, the bundle and contract, an independent code review,
   the contract checkpoint and exact-run approval. The October 21 review
   listed what the route must close:
   - bind the exact policy, coordinate digest, precision rule, candidate54
     model and calibration evidence;
   - bind prediction index `0e511e5e` and a fresh ordered index of all 3,024
     decks, since case IDs are shared between sets;
   - give the new set its own catalogue-consumption identity
     (`authorization.rs` keys consumption by the shared input hash) while
     preserving the consumed quarter-point markers;
   - a fresh label and output prefix; no retry, resume or aliases;
   - source-only build provenance, executable identity and complete inputs;
   - the storage floor enforced at launch;
   - extend `tools/acceptance_supervisor.py`, which allows only the consumed
     recovery attempt, keeping first-error reporting, bounded monitoring and
     descendant closure.
   Then an independent contract checkpoint and exact-run user approval.
5. Resources: about 13 hours (the recovery run returned 424 requests in 1 h 48
   min). The free-space floor is 134,832,527,971 bytes; about 88-104 GB was
   free on the evening of October 21, so 31-47 GB more must be reclaimed first,
   for example idle compiler caches or archiving the stopped attempts under
   the retention rule. Full checkouts of this repository take about 64 GB;
   use source-only exports for clean builds.
6. Launch with the supervisor that preserves the first stopping error
   (commits `59ff02e1a`, `4c14401c1`).

## Infrastructure stop and recovery (October 23, 2026)

The first outer-twelfths run, `acceptance-20261022-r2-full54-outer-twelfths-1`
(contract `abf3d2d9`), stopped invalid two minutes in. Its first stopping
error was a failed repository identity probe (the git HEAD check before a
native result is used), four seconds after T3 Code wrote a checkpoint commit
to the shared repository. Only four native requests started and no comparison
was computed. The user chose one fixed infrastructure recovery of the same
set ("ok proceed").

The recovery contract `powerscope-native-full54-outer-twelfths-infrastructure-recovery-contract-v1`
binds the record `acceptance-r2-full54-outer-twelfths-infrastructure-recovery-1.json`
(the stopped contract, runner exit and ordered errors, and a 1,491-file index
of the preserved attempt) and the label
`acceptance-20261023-r2-full54-outer-twelfths-recovery-1`. Every scientific
field must equal the stopped contract. The prior `.started` and catalogue
markers must be unchanged; the recovery has its own catalogue marker. The
user's recovery decision is bound in the contract, and the exact run still
needs approval of its own request. Repository probe failures now record which
probe failed, why, and how long it took. The recovery build lives in its own
standalone repository so activity in the shared repository cannot reach it.
