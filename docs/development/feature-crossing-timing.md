# Raw feature crossing times (comparison revision 13)

Implemented after the user's September 21 request to improve timing alignment,
investigate the remaining corner/jump failures, and replay the retained evidence.
No native attempt is authorized or executed by this implementation.

## Scope and rule

Profile `fixtures/cell-current/reference-profile-r2-calibration-feature-crossing-provisional.json`
(SHA-256 `c9f0d2c88965dce0677b415677494c1dcce507ac021eddf7cba9a91ecbfd35e5`)
is the revision-12 wide-feature profile plus:

```json
"raw_feature_timing": "unique_half_amplitude_crossing"
```

The parser binds this field and value to the exact new profile. Existing profiles
retain their previous behavior. All 6,804 native decks, resource limits, simulator
settings and numerical budgets remain unchanged. The previous review identity
cannot admit this profile. No original approval or evidence bytes are changed.

For each already classified raw feature, independently on each waveform:

1. Preserve its original interval, classification, estimated amplitude and every
   raw current sample. Resolved jumps keep their original estimates.
2. Skip the additional timestamp if the interval or either external 1 fs side
   stencil contains a prescribed source corner.
3. Extend the left and right linear continuations from the same existing 0.5 fs
   and 1 fs stencil distances. Locate the crossing of the raw waveform and the
   average of those two continuations inside the original feature interval.
4. Require a finite, nonzero side-to-side amplitude, correctly directed endpoint
   residuals, and exactly one crossing. A flat or multiply crossing residual has
   no new timestamp; it retains revision-12 timing behavior.

Pair features using the existing unique matching and competing-jump checks.
When both paired raw features have the new timestamp and are not a prescribed
corner pair, align those timestamps. Otherwise keep revision 12's existing
midpoint/overlap rule. Applied shifts still obey the 100 fs limit and must not
cross a source corner or another landmark. The 1 µA waveform check and all raw
charge, energy, endpoint, reconstruction and resampling checks still apply.

This rule never optimizes a timestamp against another waveform's measured error.
It never chooses between old and new comparisons according to which one passes.
No numerical threshold is introduced or widened. A unique crossing is not a
general proof that a feature is free of ringing; the full shape check remains
necessary.

## Evidence and remaining failures

The full offline prototype replay of attempt 32 gives **751 validated, 5 invalid**,
up from revision 12's 747/9, with no regressions. It recovers EDFXTP1 conditions
65/0/1, 70/0/0, 78/0/0 and 82/0/2. Condition notation is event/slew-index/load-index.
The five remaining conditions are 52/0/0, 55/0/2, 70/0/1, 70/0/2 and 78/1/0.

All 76 known attempt-31 ringing failures were also replayed with the prototype:
73 remain invalid and the same three revision-12 exceptions remain valid
(15/0/2, 22/0/2 and 27/1/0). This rule adds no passing ringing case in that set;
it does not repair revision 12's existing three exceptions.

The final production profile also replays all 756 conditions as **751 validated,
5 invalid**, with exactly the same states and failure reasons as the prototype.
Source hashes remained unchanged during the replay. The numerical helper is
identical to the ringing-tested prototype after its metadata field was renamed.
The independent working-tree software review found no actionable or blocking
issues, including its focused input/admission security check. This is not a
clean-build review record or authorization for a native attempt.

[Retained evidence and review](../benchmarks/results/2026-09-21-cell-current-feature-crossing-replay/result.md)
contain the complete production replay, baseline states, ringing replay,
source identities and remaining failures. The prototype was test-only and labeled
as such; it did not change the meaning of the existing profile.

The separate [nine-failure diagnosis](../benchmarks/results/2026-09-21-cell-current-nine-failure-diagnosis/result.md)
records the original failures. Further retained-trace inspection found that
55/0/2's finest-level left-side estimator samples a nearby current transition:
its estimate is -28.315 µA with the prescribed 1 fs stencil, while the other
levels are about -27.06 µA. Diagnostic 4 fs and 8 fs probes give about -27.046 µA
at the finest level. That is evidence of stencil contamination, not authorization
to widen the frozen stencil or proof of full waveform convergence.

For the remaining timing cases, the detected interval can cover only a small
part of a wider change. A separate diagnostic using the existing 100 fs matching
neighborhood helps one case but worsens another. It was not incorporated.
52/0/0's source-corner mismatch remains untouched; moving the prescribed corner
would not be a valid remedy.

## Verification

- Five focused crossing tests cover sampling-independent timing, translation,
  a linear background, ambiguous/flat crossings, source-corner stencils, paired
  alignment, and preserved shape rejection.
- All 35 discontinuity tests pass.
- The profile test verifies exact field binding, unchanged numerical/resource
  settings, refusal of the old review identity, and byte equality of all 6,804
  rendered decks. No simulator is launched by these tests.
- `tools/check full` passes (`full-u7oh3n36`): 1,026 Rust tests, five intentionally
  ignored, 21 Python tests, formatting and whitespace checks. Existing compiler
  warnings remain. The complete production replay and independent review also
  finished as recorded above.

## Simple Explanation

The comparator now uses the current change's halfway crossing when both
waveforms identify it clearly, instead of relying on sampling-dependent feature
midpoints. This recovers four conditions in the complete production replay.
Five remain unresolved, so calibration is still blocked and another full native
run would not yet establish a pass.
