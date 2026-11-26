# Unmatched jump alignment (comparison revision 11)

Status: implemented for a user-approved amendment (September 19, 2026, option 1 of
[the CLKBUF16 options](clkbuf16-timing-options.md)). It changes one comparison
rule under one new exact profile. It needs an independent review and a new full
calibration attempt before any reference is accepted.

## Exact scope

Profile
`fixtures/cell-current/reference-profile-r2-calibration-unmatched-alignment-provisional.json`
(SHA-256 `91e1934d6cd2bb7faadc3d37b1adb568a6bc98b62bdca3f616d307d57f92ad42`)
is the parallel Gear-2 profile (`3247a2b9…`) plus one field:

```json
"unmatched_jump_alignment": "largest_same_direction_interval_within_jump_time_limit"
```

The field is refused on every other profile and with any other value. Decks,
emitted inputs, integration settings, precision tolerances, iteration limit,
two-worker failure collection, the 120-second child limit, every numerical
budget and every other comparison rule are unchanged. All 6,804 rendered decks
are byte-identical to the Gear-2 profile's decks. Readiness and held-out
acceptance are unchanged.

## Rule

Revision 10 compares two levels with unequal jump counts by pairing jumps
within the 100 fs jump time limit. An unpaired jump stays as raw samples and is
compared point by point at its unshifted time. Revision 11 adds a time-alignment
landmark for each unpaired jump. It changes nothing else:

- The counterpart time is the midpoint of the other level's largest raw sample
  interval that changes in the jump's direction and lies wholly within ±100 fs
  of the jump (the existing `TIME_LIMIT_S`).
- If no interval changes in that direction, the comparison is refused
  (`unmatched current jump has no same-direction counterpart`). An exact tie is
  also refused (`unmatched current jump counterpart is ambiguous`).
- The pair becomes one more landmark in the existing piecewise-linear time map,
  alongside the jump, input-corner and raw-excursion landmarks. A crossing is
  still refused.
- The unpaired feature stays raw. The unchanged 1 µA pointwise shape check then
  applies to the aligned curves. A missing or differently shaped feature still
  fails. Charge, energy, endpoint and timing checks are unchanged.

No new number is introduced: the search window is the existing jump time limit
and the pass limit is the existing current limit.

## Evidence

Offline replays of retained attempt 28 traces through the production deck,
diagnostic, trace, control and refinement checks:

- The Gear-2 profile reproduces the recorded failure of event 35, slew 0,
  load 2: `event levels 1/2: smooth current difference exceeds its inclusive
  budget`.
- The new profile validates it. The level 1 jump at 79.8951 ps aligns with the
  level 2 interval midpoint at 79.8963 ps (1.2 fs). The remaining shape
  difference is 0.752 µA; levels 0/1 are 0.631 µA.

Replay of all 318 conditions attempt 28 ran (438 were not run):

| Profile | Validated | Invalid |
|---|---:|---:|
| Gear-2 (`3247a2b9…`), reproducing attempt 28 | 317 | 1 (event 35, slew 0, load 2) |
| Unmatched alignment (`91e1934d…`) | 318 | 0 |

The alignment was used in exactly one comparison (that condition, levels 1/2).
No other condition changed state, and no other smooth-difference value
changed. Attempt 31's traces cannot be replayed under this profile because its
damped trapezoidal decks differ. Its non-isolated cluster failures are refused
by the classifier before any comparison, which this rule does not touch.
Replay of all 756 conditions of attempt 32 (which ran under the Gear-2 profile and
published 742 validated, 14 invalid): the new profile gives 745 validated and 11
invalid. It fixes CLKBUF16 35/0/2 and EDFXTP1 50/0/1 and 50/1/1, changes no other
condition, and applies an alignment in 6 of the 1,512 level-pair comparisons. The
remaining 11 failures are diagnosed in
[EDFXTP1 fast features](flipflop-fast-feature-failures.md); this rule does not reach
them, because no level classifies those features as jumps.

## Verification

- `discontinuity::tests::unmatched_alignment_shifts_only_a_one_level_jump_and_keeps_shape_checks`
- `native_calibration::tests::unmatched_alignment_profile_is_the_gear_profile_plus_one_comparison_rule`
- Opt-in replay `workflow::saved_replay::replay_saved_calibration_conditions`
  (ignored by default; reads retained archives, never launches ngspice).
