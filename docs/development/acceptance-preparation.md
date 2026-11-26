# Held-out preparation after calibration attempt 48

The October 7 calibration produced candidate model
`f48ed0180d7e7306074303e8ac903713aa4e83b394dc94ef9ebf579dc925ac69`.
All 4,116 calibration conditions are valid. This establishes reference and
model-construction closure; it does not establish interpolation accuracy.

The user directed preparation of held-out validation. No held-out reference
has been generated. Existing calibration sources, archives and measured build
remain unchanged. The 336 test conditions remain at the original quarter and
three-quarter coordinates, disjoint from the uniform-sixths calibration grid.

## Calibration-only checks

The fine-grid amendment requires closer 420-point and subgrid 2,772-point
checks, each omitting the target calibration row from the interpolation anchors.
Both use an axis span of one third where interpolating; the final held-out span
is one sixth. These wider-span diagnostics cannot establish held-out PASS or
FAIL, but failures must be reported before freezing acceptance.

The original checked diagnostic counted null timing as a successful check,
even for an active reference whose baseline makes timing unresolved. The design
requires INVALID there. The corrected diagnostic marks such rows `invalid`
and excludes them from `all`; it leaves interpolation, curves and limits
unchanged. Original diagnostic output is retained alongside the corrected output.
A synthetic regression checks identical curves that satisfy other limits but
have unresolved active timing.

Under the September 25 proposed limits, quantile diagnostics classify:

| Set | All applicable checks pass | Model mismatch | Timing unresolved |
| --- | ---: | ---: | ---: |
| Closer points | 291 / 420 | 128 | 1 |
| Subgrid points | 1,467 / 2,772 | 1,296 | 9 |

Every closer-point endpoint check passes. Energy and excess-energy checks pass
309 / 420, shape 305 / 420, averaged peak 310 / 420, and eligible timing
308 / 419. Neither these counts nor reference-convergence success authorize a
final accuracy claim.

Stored calibration energy confirms a nonlinear load dependence independently
of the diagnostic interpolation. For clock-buffer falling event 35 at minimum
slew, load indices 2, 3 and 4 have energies 93.009883, 168.630073 and 447.634346
fJ. Averaging the two neighbors gives 270.322114 fJ, a 60.305% error relative
to activity (10% proposed allowance). Both interpolators preserve the same
weighted charge, so timing alignment alone cannot remove this energy error.
This is a local calibration observation, not a physical mechanism diagnosis.

## Saved predictions

The opt-in test `cell_current::workflow::saved_replay::held_out_prediction_preparation`
loads the archived model with explicit summary/model SHA-256 bindings, verifies
every ordered chunk, uses the production model parser and predictor, and saves
all 336 canonical predictions with an ordered byte/hash index. It creates a new
output directory and files, publishing the index last. It never launches a
simulator, reads held-out references, or constructs acceptance approval.

These are explicitly **preparation artifacts from a development tree**. They
are not an approved native attempt. A later clean reviewed acceptance route
must bind these exact bytes or verify identical predictions before references.
Any model revision needs its own predictions; the earlier files remain retained.
Required environment variables use the `POWERSCOPE_PREDICTION_` prefix:
`ARCHIVE`, `SUMMARY_SHA256`, `MODEL_SHA256`, `INPUTS`, `PROFILE`, and `OUTPUT`.
Default tests ignore this export. Source fixtures are read as metadata only;
actual source/tool identities still need the later native admission check.

## Remaining acceptance boundary

1. Resolve the calibration-only interpolation findings before recommending a
   one-shot held-out run. Use retained calibration data only; keep proposed
   limits unchanged. Do not claim the final narrower span must fail.
2. Finish a separate acceptance contract and discontinuous-current metrics.
   The September 25 limits were approved in principle, not frozen by hash.
   In particular, define the exact 10 ps average and its maximum computation;
   the diagnostic's 0.5 ps sampling is not a continuous-maximum proof.
3. Add separate reference admission and identity bindings. The current native
   profile is calibration-only; held-out requests are refused. The model's
   calibration profile identity must remain intact while a reviewed acceptance
   reference profile is separately bound. Do not relax the existing guard.
4. Propose explicit acceptance resource amendments. Existing manifest acceptance
   limits are 1 MiB per raw trace and 1 GiB total, while calibration traces reach
   about 14.6 MB. Current predictions alone occupy about 129 MB. Freeze suitable
   bounded resources and check available storage with margin before launch;
   calibration limits and authority do not carry over automatically.
5. Check precision against the frozen acceptance allowances. Actual calibration
   adjacent differences support the proposed charge, energy and endpoint floors,
   but the broad provisional budgets are not suitable native acceptance gates.
   Preserve jump/residual, raw-charge/energy, timing and endpoint evidence.
6. Complete synthetic checks, identify a clean build, save/bind all predictions,
   independently review the exact contract and protocol, and obtain explicit
   user approval for that identified final run. Then generate references once.

The native `accept` CLI and production approval constructor remain disabled.
This preparation does not bypass or authorize that boundary.
