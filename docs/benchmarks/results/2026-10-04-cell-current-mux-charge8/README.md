# Multiplexer calibration recovery evidence

The final combined candidate passes 603/603 exact-profile saved-trace checks:
83 multiplexer conditions (747 verified native calls) and 520 previously screened
conditions from other cells. This is sampled calibration evidence, not a full
4,116-condition calibration or held-out acceptance result. No held-out reference
was generated and no pass limit changed.

Final source: `7c771875d` on `cell-current-mux-recovery`, including preceding
commit `2faf521f1`. The exact profile is `mux-timing-provisional`, SHA-256
`ac65277c420207e6bf7f10c1eee9113c453acf77d0b021402a6ecba1d9b02026`.
See [the amendment](../../../development/calibration-isolated-crossing-timing.md).
The standalone charge-only commit/profile is insufficient and must not be used
alone for an official run.

## Authoritative combined-candidate checks

- `timing-verification.json`: source/hash checks, counts, unchanged raw metrics,
 15 changed timing reports for other cells, and explicit limitations.
- `timing-mux-results.jsonl`, `timing-nonmux-results.jsonl`: all 603 comparisons
 using the new profile with test-only overrides disabled.
- `timing-profile.json`, `timing-inputs.json`, `timing-source-identities.json`:
 exact inputs and source/executable hashes.
- `timing-software-checks.json`: full check passed; 1,107 Rust and 30 Python tests,
 13 ignored and 3 skipped, formatting and whitespace passed.
- `timing-independent-software-review.json`: no actionable software findings.
 This is not an official exact-build measurement approval.

## Retained diagnostic history

- `precision-2e22`: original two failures passed; 18 native calls.
- `mux-screen-2e22`: rejected after 13/0/0 failed. 9 complete cases, 8 passed;
 screen intentionally stopped, with partial work preserved.
- `precision-8e22` and `precision-8e22-regression`: original two cases and 13/0/0
 passed with 8e-22; 27 calls total.
- `mux-screen-8e22`: charge-only candidate rejected at 27/2/4. 45 complete cases,
 44 passed; 410 native processes started before intentional stop, including the
 incomplete next group. All completed conditions are replayed by the final fix.
- `mux-screen-8e22-remainder`: remaining 35 planned conditions, 315 native calls.
- `original-diagnosis`, `regression27-diagnosis`: retained local trace analysis.
 Local alignment probes are exploratory; they do not substitute for the final
 full-condition replay results.

Native diagnostic parts deliberately retain their original profile, override
labels, old comparator outcomes and frozen hashes. The final timing replay uses
the same traces under the new exact profile. It does not reinterpret the old
failed results as successes. The unprefixed software check/review files concern
the earlier charge-only implementation; use the `timing-` files for final status.

Each diagnostic part has a complete hash index covering retained raw traces,
streams, decks, models, operators and verifier. Raw `.raw` files, copied verifier
binaries and Python bytecode are retained locally in this archive and excluded
from the Git evidence commit. Text evidence and hash indexes are versioned. No
raw evidence was removed. `sha256.json` seals the versioned portable evidence;
per-part indexes additionally cover the retained local binary files.

The separate runtime improvements still require integration checks. Before an
official restart, prepare the required clean combined build, exact-profile review
and actual readiness/resource admission with a fresh run label. User requested
that restart only after both sets of changes are ready.
