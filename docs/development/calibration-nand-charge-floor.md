# NAND charge-floor calibration amendment

**Superseded candidate:** the4e-18 C full NAND screen failed the existing smooth-current
budget at event7/slew0/load0 (levels1/2). It is not cleared for an official run.
See the [tighter charge-floor revision](calibration-nand-charge-floor-v2.md).
The original profile and code behavior remain available for provenance.

This provisional calibration revision uses the standing authorization to repair
calibration under the existing pass limits. Held-out acceptance remains excluded.
The complete NAND screens are still running; this profile is not cleared for an
official run until the checks below pass.

The exact profile is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-charge4e18-provisional.json`,
SHA-256 `91c2266102b1068b836c69e113b0f248bb6eaf4a2bc19f6169b1ccd46b6ebb22`.
Relative to the [previous cell policy](calibration-cell-policy.md), only the
policy name changes, to `nand_klu_charge4e18_edf_charge2_v2`. It selects CHGTOL
4e-18 C for NAND2 at all three refinement levels. The flip-flop retains2e-22 C;
other cells retain4e-22 C. NAND2 retains KLU; other cells retain SPARSE.
All cells retain Gear2,80fs source-knot spacing and the previous timestep,
current/voltage tolerances, controls, physical inputs, comparison algorithms,
pass budgets and resource limits. Selection depends only on the cell and exact
profile, with no retries or selection based on simulation results. Earlier
profiles preserve their original bytes, decks and behavior.

The change is to ngspice's internal charge-error floor, not a pass-limit change.
The ngspice47 source `src/spicelib/analysis/cktterr.c` multiplies CHGTOL by
RELTOL when computing its truncation floor. The previous4e-22 C/1e-6 settings
therefore yield4e-28 C. An isolated instrumented build reproduced eight failures
at extremely small post-corner steps, with current iteration differences
exceeding tolerance and increasing as the step shrank. Disabling transistor
bypass did not fix any. These observations support a roundoff/step-reduction
diagnosis; they do not establish every internal cause. The instrumented binary
is research-only; the official pinned ngspice47 executable is unchanged.

Evidence: `2026-10-03-cell-current-nand-charge-floor-diagnosis` records five
retained Gear failures passing at each of4e-20,4e-18 and4e-16 C.
`2026-10-03-cell-current-nand-charge-floor-known10` records two complete pilots:
both4e-20 and4e-18 C passed90/90native calls and10/10event/control/refinement
condition checks under unchanged budgets. In the first failed deck, the minimum
accepted post-corner step was about3e-19s at4e-20 C and3e-17s at4e-18 C. The
4e-18 candidate is provisionally preferred for more distance from the observed
roundoff region. Separate full392-condition NAND screens test both settings.
A pilot pass is not a full calibration pass.

The new synthetic regression compares837canonical decks: all84event classes at
the center coordinate plus nine other known NAND failure coordinates, all three
roles and levels. Only the NAND charge token may change. It also checks unchanged
budgets, exact hash rejection, cell settings and review binding. Runtime tests
reject the old NAND charge value and incorrect solver diagnostics. Default tests
use synthetic data; no native simulation is added to the test suite.

Before official use: complete NAND coverage must pass; production saved-trace
replay must work without diagnostic overrides; full software checks, a clean
fresh build, one independent exact-build review and real version-2 record, and
readiness/resource admission must pass. Standing calibration authorization then
covers detached launch, sleep protection and Mac alerts. The final held-out
contract still requires independent review and explicit user approval later.
