# Event 10 convergence diagnosis and iteration-only candidate

The reproduced attempt-33 simulator failure is resolved in focused diagnostics
by increasing the transient Newton iteration limit from 100 to 200. This is a
provisional calibration candidate, not a completed 756-condition result.

## Findings

Attempt 33 stopped at 10/1/0, level 0, with `Timestep too small` at the first
input corner. The other invalid condition was canceled after this failure.
Its immutable result remains 92 validated, 2 invalid and 662 not run.

The fifteen-call diagnosis reproduced three archived baseline numerical arrays
exactly, including the failed deck twice. At the failed coarse settings,
CHGTOL of 5e-22, 2.5e-22 and 1.25e-22 C completed; 6.25e-23 C and smaller values
failed with ITL4=100. A smaller timestep alone was not reliable: 125 fs completed,
but 62.5 fs failed. Increasing only ITL4 to 200 or 400 completed, with identical
numerical arrays. Seven calls completed and eight reproduced simulator failures;
none exceeded a diagnostic resource limit.

The failed last time is one floating-point increment beyond the input corner.
The requested next step, 3.125e-25 s, is smaller than that increment
(1.6543612251060553e-24 s). The verified ngspice-47 source reduces the timestep
after Newton nonconvergence and aborts below the minimum. This supports an
interaction between tight charge tolerance and the iteration allowance; internal
Newton iterations were not instrumented. Source archive identity is retained in
`ngspice-source-provenance.json`.

## Confirmation and current comparisons

All 60 confirmation calls completed, with no timeout or byte-limit failure.
The slowest took 70.740 seconds against the unchanged 120-second child limit.
These cover event, initial control and final control at all three levels for
10/1/0, 52/0/0 and 55/0/2, at both 200 and 400 iterations; six additional
100-iteration event baselines cover the latter two conditions.

All 27 pairs at 200 versus 400 iterations have identical numeric payloads,
variable names and sample counts. All six 100-iteration event baselines are also
numerically identical to their 200-iteration counterparts.

The unchanged production current comparator passes all 33 comparisons: nine
event refinement pairs, eighteen control refinement pairs and six old/new event
pairs. The largest event errors across the three refinement pairs are:

| Condition | Comparison basis | Largest current difference |
| --- | --- | --- |
| 10/1/0 | Raw current | 0.427164734 microamp |
| 52/0/0 | Raw current | 0.474402102 microamp |
| 55/0/2 | Revision-14 smooth current | 0.779202164 microamp |

For 55/0/2, the largest one-sided jump-limit difference is 0.026029438 microamp.
Its unadjusted raw difference reaches 3.576171415 microamp; this passes only the
existing revision-14 discontinuity comparison, not a raw 1-microamp comparison.
No comparator, alignment rule or numerical threshold was changed here.

These are native solver and current-component diagnostics. They do not establish
full condition validation, all signature-resampling checks, completion of the
756-condition calibration, or held-out accuracy.

## Implementation and verification

The new profile is
`reference-profile-r2-calibration-uniform-charge-iterations-provisional.json`,
SHA-256 `850388e70f4358749bfdeacaae24aa751c5e3639765f92febeb79ea4212bc04a`.
Its sole JSON change from the preceding uniform-charge profile is ITL4=200.
Charge, timestep, voltage and comparison settings and all external resource caps
remain unchanged. There is no per-condition choice or automatic retry.

Focused regression checks pass. They verify the sole profile change, every one
of the 6,804 rendered event/control decks, retained limits and flags, old/new
review binding, rejection of altered profile bytes and runtime verification of
the observed iteration option (including rejection of 100 for the new profile).

`tools/check full` passed: 1,036 Rust tests passed, five were intentionally
ignored; 21 Python tests ran, 18 passed and three were skipped. Formatting and
whitespace checks passed. Existing compiler warnings remain. See
`software-checks.txt` and the original log identities. The final independent
review approved the implementation with no actionable or blocking findings;
see `software-review.md`. The temporary
current-comparison probe was restored exactly after execution; its source,
output and restoration identity are retained.

## Evidence layout

`diagnosis/` and `confirmation/` retain every deck, raw output, simulator stream,
execution record, matrix, input hashes, numeric analysis, and independent
pre-execution diagnostic review. No measured output was modified. Shared model
files are retained in the original source archive; their twelve hashes are in
each `identities.json` and every per-call input closure was checked before and
after execution. Raw files are retained locally and ignored by the repository's
normal `*.raw` rule; preserve them when moving this evidence.

The portable `prepare.py` and `run.py` copies replace only the machine's
executable location with `PINNED_NGSPICE` from the environment and add its import.
`portable-script-provenance.json` identifies both the exact executed originals
and these adapted copies. Accordingly, original execution-input hashes for those
two scripts refer to the private originals, not the adapted copies. Scripts are
archival and must not be run in these already consumed output directories.

Confirmation `analyze.py` can regenerate derived curves and a component request
in a separate scratch copy. The original request contained machine paths and is
not published. The saved component results and temporary Rust probe are portable.
The first diagnosis analysis was generated read-only using the same binary
numeric parsing and 16-epsilon endpoint rule; its data and conclusions are saved.
`sha256.json` seals the retained artifacts after the final review.

## Next action

Prepare a clean identified build and the required independent admission review
bound to this exact profile and runner, verify readiness and space prerequisites,
and use a fresh label for a full native calibration. Attempt 33 and its consumed
label cannot be resumed or combined with previous passes. No further official
calibration or held-out run was launched as part of this diagnosis.
