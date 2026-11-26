# Fixed cell settings for fine-grid calibration

This calibration-only amendment follows the user's instruction to continue recovery
until a full simulation run passes the existing limits. It does not authorize
held-out acceptance or change its separate approval boundary.

The provisional profile is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-cell-policy-provisional.json`,
SHA-256 `335f1a3a7c2d022df61d3122b34031f63103abb00ed7582c21f647c445339982`.
It keeps the 7 × 7 manifest, 4,116 conditions, three refinement levels, all controls,
comparison algorithms, numerical pass limits and resource limits unchanged.

Relative to the charge4 recovery profile, it changes auxiliary source-knot spacing
from 40 to 80 fs and adds one fixed cell policy:

| Cell | Matrix solver | Charge tolerance, every level |
| --- | --- | --- |
| NAND2 | KLU | 4e-22 C |
| EDF flip-flop | SPARSE 1.3 | 2e-22 C |
| Inverter, multiplexer, clock buffer | SPARSE 1.3 | 4e-22 C |

The JSON `charge_tolerances_c` field remains the default for cells without the
explicit flip-flop override. The exact `cell_numerical_policy` value
`nand_klu_edf_charge2_v1` binds the whole table; arbitrary policy names, changes to
its hash-bound profile, and legacy profiles carrying this field are refused.
Settings depend only on the cell identified by the validated input event. They do
not depend on slew, load, observed errors or previous failures. There are no retries.

RELTOL remains 1e-6; ITL4 remains 1,000,000; Gear, maximum timesteps
250/125/62.5 fs, voltage tolerances 1e-6/5e-7/2.5e-7 V, ABSTOL 1e-12 A and
TRTOL 1 remain unchanged. Auxiliary knots stay on the existing voltage ramps.
Older profiles preserve their exact decks and comparison behavior.

## Evidence and limits of the conclusion

The 255-condition SPARSE/charge4/80fs diagnostic completed with 249 passes, five
NAND native failures and one flip-flop smooth-current failure. The separate NAND
KLU check passed all 56 NAND conditions, including those five failures. Uniform
KLU was rejected because a flip-flop call reached its child timeout.

Flip-flop 71/2/6 failed at charge4 with a 1.0137497805 µA smooth difference against
the unchanged 1 µA limit. Complete nine-call diagnostics at charge2 and charge1
both passed. Charge2's adjacent-level differences were 0.237091 and 0.195722 µA;
charge1's were 0.292508 and 0.299291 µA. These are calibration tuning results, not
held-out evidence or proof that tighter tolerance always improves every case.

The remaining 67 flip-flop conditions passed under charge2: 603 successful native
calls, 67 validated conditions. The complete fixed-policy set passed 255/255, and
the production profile replay independently passed 255/255 without diagnostic
overrides. All states, failure lists and convergence measurements match exactly.
Evidence is retained in `2026-10-03-cell-current-fixed-policy-screen255`, with the
preceding failed candidates preserved under the project evidence-retention rule. The screen is a subset of the full 4,116-condition
grid and cannot establish a full-grid pass.

## Runtime enforcement and measurement boundary

Canonical decks select the fixed solver and tolerance. Native diagnostics must
report the exact cell-specific charge/voltage/truncation settings and both matching
solver reports: the startup banner and the post-run `option` output. Missing,
unknown, duplicate or conflicting startup reports fail the new policy. A settings
check without the invocation's cell cannot validate this profile.

Before an official run: full software checks, saved-trace production replay,
a clean identified build in a fresh target directory, one independent exact-build
code/contract review and the version-2 review record, actual readiness prerequisites,
resource preflights and recorded standing user authorization. Never reuse an old
run label. Launch detached with persistent Mac alerts and a sleep assertion.
No comparison limit is adjusted to obtain a pass.
