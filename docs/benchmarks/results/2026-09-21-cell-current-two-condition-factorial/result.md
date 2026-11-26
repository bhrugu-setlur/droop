# Remaining-two native diagnostics and uniform-charge candidate

A uniform charge tolerance of **6.25e-23 C** resolves the two failing current
comparisons in focused native diagnostics using the original timestep schedule.
The candidate is implemented as a separate exact provisional profile. This is
not a complete calibration result: the previous 754/756 saved-trace replay remains
unchanged, and a new full native run is still required.

## Candidate results

All three pairwise comparisons among 250, 125 and 62.5 fs event traces pass for
both conditions. The existing production comparator and reconstruction were used.

| Condition | Coarse/middle current error | Middle/finest current error | Extra coarse/finest error |
| --- | ---: | ---: | ---: |
| 52/0/0 | 0.297486 microamps | 0.208232 microamps | 0.474402 microamps |
| 55/0/2 | 0.626796 microamps | 0.779202 microamps | 0.493759 microamps |

The limit remains **1 microamp**. For 55/0/2, the one-sided jump errors are
0.018152, 0.007877 and 0.026029 microamps respectively. All independent
reconstruction checks pass. Unaligned integrated current differences are at most
3.277e-19 C across these pairs, below the unchanged 1e-15 C budget.
See [candidate component results](two-condition-candidate/component-results.jsonl).

The profile SHA-256 is
`95f407c1c35372003166634cf5aa6bdd284d6bad27621f94805253ae2246d2f4`.
Only `charge_tolerances_c` changes from revision 14's subfeature profile, to
`[6.25e-23, 6.25e-23, 6.25e-23]`. See the
[implementation and measurement boundary](../../../development/uniform-charge-calibration.md).

## Diagnosis and refinement

The actual archived decks vary three settings: maximum/output timestep, charge
tolerance and voltage tolerance. The initial 2x2x2 experiment therefore used
16 event invocations. All four archived baseline arrays reproduced exactly.
Voltage tolerance made no observed difference. The 52/0/0 mismatch follows the
charge setting; the anomalous 55/0/2 left-side estimate occurs with the original
finest timestep/charge combination. Its original estimate near -28.315 microamps
returns to about -27.056 microamps under tighter charge control, without modifying
the estimator.

A fixed geometric refinement ladder tested smaller charge tolerances and a
31.25 fs timestep. Among the finest three charge settings (6.25e-23, 3.125e-23 and
1.5625e-23 C) and two timesteps (62.5 and 31.25 fs), all **15 pairwise current
comparisons pass for each condition**, with passing independent reconstructions.
The candidate takes the least tight setting in this observed stable region, then
confirms it at the original coarser timestep levels. See
[all 90 combined refinement comparisons](combined-results.jsonl).

Some raw pointwise differences exceed 1 microamp even in this passing region.
Those comparisons pass through the existing discontinuous-current representation,
which preserves the prescribed corner and its unchanged jump/shape checks. A raw
peak alone must not be reported as a production-comparator failure. In particular,
the 1.174 microamp raw difference between the last two charge levels at 62.5 fs
maps to a 0.197356 microamp smooth difference under the existing representation.
Earlier charge levels did not all agree; all positive and negative results are
retained rather than selecting only adjacent passing pairs.

## Execution and limitations

- **48 native diagnostic invocations:** 42 completed within limits; six full-signal
  31.25 fs runs exceeded the 16 MiB raw-file cap and are excluded from analysis.
- Compact retries record time, supply current and the changing input voltage,
  retaining every current sample. Exact comparison against the corresponding
  columns of two full-recording baselines verifies that recording did not change
  the solution. The candidate's original-timestep runs use full six-column output.
- **Eight exact numerical baseline reproductions** across the experiment phases.
  The pinned executable and all twelve model-source hashes were verified; native
  input hashes remained unchanged throughout each execution.
- At most two native children ran concurrently, each bounded to 120 seconds,
  16 MiB raw output and 1 MiB per text stream. No frozen numerical limit changed.
- The comparator probe is an explicitly labeled software component diagnostic.
  Its temporary source was restored exactly after use. It constructs no native
  admission or complete calibration result. See [probe source](component-probe.rs)
  and [protocol review](review.md).

No initial/final control runs, complete condition validation, signature-resampling
validation, full 756-condition native calibration or held-out acceptance were
performed. Prior approval records and immutable evidence were preserved. Official
calibration requires a clean identified build, its exact independent review and
the existing checked readiness/admission route before fresh measurements.

[Summary and hashes](summary.json) identify retained scripts, decks, stdout/stderr,
complete usable raw traces and component results. Oversized traces remain in local
diagnostic scratch and are excluded; their resource-failure records and hashes
are retained. Raw files follow the repository's existing ignore rule.

## Software verification

`tools/check full` passes (`full-usn8quiq`): **1,035 Rust tests passed**, five ignored;
21 Python tests ran, 18 passed and three skipped; formatting and whitespace pass.
The new profile test verifies all 6,804 deck changes, inherited comparison flags,
unchanged numerical/resource limits, exact runtime options and refusal of an old
review binding. Default tests did not launch a simulator. Full native validation
of the new profile remains pending. An [independent final software review](independent-code-review.md)
found no actionable or blocking issues.

## Simple Explanation

Both current-comparison failures can be avoided using tighter charge-error control.
The new setting passes the existing current checks across several refinements.
It still needs the full calibration run before we can say all 756 conditions pass.
