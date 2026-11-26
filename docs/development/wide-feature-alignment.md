# Wide feature alignment (comparison revision 12)

Status: implemented and measured offline for a user-approved amendment (September 20, 2026,
option 2 of [the flip-flop diagnosis](flipflop-fast-feature-failures.md)). Not yet reviewed
and not yet run natively. It needs an independent review and a new full calibration attempt
before any reference is accepted.

## Exact scope

Profile `fixtures/cell-current/reference-profile-r2-calibration-wide-feature-provisional.json`
(SHA-256 `34203ef00e88c8d4ea9848e86ede04a187f58622a20577894895271f3f8fed5c`) is the
[unmatched jump alignment](unmatched-jump-alignment.md) profile (`91e1934d…`) plus one field:

```json
"wide_feature_alignment": "corner_or_midpoint_timing_landmark"
```

The field is refused on every other profile and with any other value. Decks, integration
settings, tolerances, limits, the child timeout, parallel execution and every other rule are
unchanged. All 6,804 rendered decks are byte-identical to attempt 32's. Readiness and
held-out acceptance are unchanged.

## Rule

Revision 10 refuses outright any fast current cluster wider than the 1 fs jump support
(`fast current cluster is not an isolated jump`). Revision 12 replaces that one refusal:

- The wide feature keeps every raw sample. It is never reconstructed as a jump.
- It earns one timing landmark. The landmark sits at the single prescribed input corner inside
  the feature, or at the feature's midpoint when none is inside. Two corners inside one
  feature are refused (`wide current feature spans more than one input corner`).
- Landmarks pair across levels through the existing raw-excursion pairing: unique matching
  within the existing 100 fs limit, refusal when a match competes with a resolved jump, and a
  common time when the paired features overlap.
- Paired landmarks join the existing time map. The unchanged 1 µA pointwise shape check, and
  every charge, energy, endpoint and timing check, still decide the pair.

One interaction is fixed at the same time: revision 11 no longer adds an alignment landmark for
an unmatched jump that already stands at a prescribed input corner, because that corner pair
already fixes its time and a second landmark would cross it.

No new number is introduced.

## Evidence (offline replay of retained traces, no native invocation)

Attempt 32 (756 conditions, byte-identical decks):

| Rule | Validated | Invalid |
|---|---:|---:|
| As run (Gear-2 profile `3247a2b9…`) | 742 | 14 |
| Revision 11 (`91e1934d…`) | 745 | 11 |
| Revision 12 (`34203ef0…`) | 747 | 9 |

No condition that attempt 32 validated fails under revision 12. It newly validates EDFXTP1
52/0/1 and 56/0/0 on top of revision 11's three.

The nine remaining are all EDFXTP1 shape failures: 52/0/0, 55/0/2 (plus a jump one-sided
difference), 65/0/1, 70/0/0, 70/0/1, 70/0/2, 78/0/0, 78/1/0 and 82/0/2. In several of them no
level forms a qualifying fast cluster at the failing spot, so no landmark exists to align.

### Trade-off: attempt 31's ringing

The refusal this rule replaces is the check that rejected attempt 31's damped-trapezoidal
ringing. A diagnostic-only profile, attempt 31's damped profile plus both alignment rules
(`fixtures/cell-current/reference-profile-r2-calibration-damped-wide-feature-diagnostic.json`,
SHA-256 `8fd901d1…`, never run natively), replays attempt 31's 76 non-isolated cluster
failures:

- 73 still fail: 82 shape, 31 jump direction, 4 corner band and 2 one-sided checks.
- 3 would validate: 15/0/2, 22/0/2 and 27/1/0. Each has one wide cluster away from any input
  corner, spanning 2.1–12.8 fs with sign alternation 0.82–0.94. That is genuine ringing,
  whose level-to-level shape agrees within 1 µA once aligned.

So revision 12 no longer rejects ringing by classification. It judges it by the shape check
like any other feature. Attempt 32's Gear-2 traces show no such ringing: across all 756
conditions the replica detector finds only five wide clusters (52/0/0, 52/0/1, 56/0/0 at two
levels, 70/0/1), with sign alternation at most 0.50.

## Verification

- `discontinuity::tests::wide_feature_landmarks_align_a_slow_fast_change_without_hiding_shape_errors`
- `native_calibration::tests::wide_feature_profile_is_the_alignment_profile_plus_one_comparison_rule`
- Opt-in replay `workflow::saved_replay::replay_saved_calibration_conditions`
- `tools/check full` passes (`full-hgr7bt92`): 1,020 Rust tests and the Python tests.
