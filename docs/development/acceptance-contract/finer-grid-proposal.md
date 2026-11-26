# Finer calibration grid — proposed amendment

Status: the user selected the 7 × 7 grid plus quantile implementation (option 3);
implemented as [fine-grid-calibration.md](../fine-grid-calibration.md). This is
not an official-run approval or the frozen acceptance contract.

## Recommendation

Use a uniform **7 × 7** slew/load grid for every one of the existing 84 events.
For each existing cell-specific axis range [a,b], use normalized fractions

    0, 1/6, 1/3, 1/2, 2/3, 5/6, 1

with value a + fraction × (b-a). Preserve the exact existing endpoint and midpoint
floating-point values, using the existing midpoint arithmetic for 1/2. Freeze
the serialized physical coordinates and their hashes during implementation.
The cell ranges, event catalogue and held-out coordinates do not change.

The held-out fractions remain **1/4 and 3/4**, computed by the existing midpoint
arithmetic. They lie strictly between 1/6 and 1/3, and between 2/3 and 5/6.
Neither held-out axis value is a calibration value. Assert this in physical
coordinates for all five cells, including controls. Do not redefine held-out
points as the centers of every new grid square.

This retains all nine existing points per event and adds forty:
**4,116 calibration conditions total, 3,360 newly located conditions**.
Each condition requires an event and two separate controls at three refinement
levels: **37,044 invocations for a complete fresh run**.

Combine the grid with activity-quantile blending (line up activity timing, then
blend), subject to calibration-only verification. Preserve signed charge,
baseline handling and exact stored-curve retrieval at calibration points.
Handle quiet curves, opposite-sign activity, flat cumulative regions and jumps
explicitly in synthetic tests; the Python prototype is not a production contract.

## Why this grid

The existing [calibration-only prototype](model-prototype/result.md) passes all
checks at 73/420 points with pointwise blending and 114/420 with quantile
blending. Both pass energy at 292/420 and endpoints at 276/420. Quantile blending
helps shape, peak and timing but does not solve nonlinear charge or endpoint
dependence.

Existing held-out interpolation spans half of each axis range. The proposed
span is one sixth: **three times shorter along both axes**. For a smooth scalar
quantity with comparable second derivatives, linear/bilinear interpolation's
leading error scales with span squared: approximately **nine times smaller**
than the present held-out-span estimate, or **36 times smaller** than the
outer-corner self-test span. These are conditional scaling estimates, not
measured errors or predicted pass rates; they do not apply automatically to
shifted discontinuities, all waveform metrics or unsettled endpoints.

At held-out coordinates, the new neighboring loads exclude the maximum-load
boundary, where the calibration self-test found unsettled endpoints. This
removes that boundary's direct interpolation weight, but does not demonstrate
that the new interior points settle. Endpoint validity remains a calibration
check; changing windows or settling rules is outside this amendment.

After measuring calibration only, repeat the original 420-point diagnostic
using closer surrounding calibration anchors (omit each reference curve from
its prediction). Also use the even-indexed 4 × 4 subgrid to predict the other
33 grid points per event: **2,772 calibration-only checks**, at twice the new
held-out span. Compare both blending methods under the already proposed
limits. Report failures before freezing acceptance; do not infer an acceptance
PASS from these diagnostics.

## Cost and alternatives

Estimates use 15 awake hours per 756 conditions with two workers and the
recorded 7,646,083 bytes per invocation. GB below is decimal; the reserve is
8 GiB. New coordinates can change runtime, output size and failure rate.

| Route | Conditions simulated | Invocations | Awake hours | New run footprint | Required free space |
| --- | ---: | ---: | ---: | ---: | ---: |
| Recommended: fresh 7 × 7 | 4,116 | 37,044 | ~82 | ~283 GB | ~433 GB |
| 7 × 7 new locations only, conditional evidence reuse | 3,360 | 30,240 | ~67 | ~231 GB | ~355 GB |
| Lower-cost fallback: fresh nonuniform 5 × 5 | 2,100 | 18,900 | ~42 | ~145 GB | ~225 GB |

Required free space = 1.5 × estimated footprint + 8 GiB. Read-only inspection
found approximately 369 GB available. Thus the recommended complete run needs
about **64 GB more free space**, plus any preparation growth, before admission.
The rule is unchanged. No cleanup or deletion is authorized by this proposal.
A worktree must use sparse checkout or verified APFS clones; ordinary evidence
copies or duplicate scratch/archive storage are not covered by these estimates.
Recheck actual free space and measured footprint before launch.

The new-locations-only row is a cost comparison, **not the proposed execution
route**. The current complete-inventory contract does not establish evidence
import. Reusing attempt 37 would require an explicit provenance/import
amendment and checked condition mapping, including original controls and levels.
Do not silently splice old case indices into the new grid.

The 5 × 5 fallback would use fractions **0, 1/3, 1/2, 2/3, 1**. It retains the
old grid, adds 1,344 coordinates across all events and avoids 1/4 and 3/4.
Its held-out spans are one third of the axis range, twice the recommended
7 × 7 spans, and still use boundary curves. It offers a smaller improvement
but fits the current free-space budget for a complete run. A uniform 5 × 5
grid is prohibited because it coincides with every held-out location.

Keep the laptop plugged in during a future run. Sleep adds calendar time;
launch detached and never use SIGSTOP.

## Implementation and measurement sequence after design approval

1. Reuse the acceptance integration feature checkout, preserving its existing
   untracked files and all original work/evidence. Add a separate versioned
   amendment and exact input/inventory/profile bindings; preserve old frozen
   specifications, profile bytes and legacy admission behavior.
2. Write focused synthetic/fake tests first for the new inventory, held-out
   exclusion, unchanged common-coordinate decks, complete controls/refinements,
   hash mismatch refusal and the interpolation behavior. Keep CHGTOL 5e-22 C
   at all levels, ITL4 100 and existing per-invocation numerical/resource limits.
   Bind the larger total inventory and aggregate budgets explicitly.
3. Implement grid and quantile support, then run focused checks and
   tools/check full. Default tests never launch simulators.
4. Use saved-trace replay offline to check legacy data compatibility and
   unchanged numerical evaluation. Existing traces cannot predict numerical
   validity at new slew/load coordinates. Any new-coordinate native prescreen
   needs a stated bounded simulation budget; it is not free offline replay.
5. Prepare a fresh clean identified build with its own fresh target directory.
   Obtain one independent exact-build review, produce the version-2 review
   record and pass readiness/storage/identity preflights. Present the exact
   calibration run for user approval before launch.
6. Archive the calibration and inspect every case record for numerical
   failures; check interpolation and endpoints using calibration data only.
   Preserve attempts 37 and 32 in full. Then freeze and independently review
   the exact acceptance contract and obtain its separate user approval before
   generating any held-out reference.

## Decision requested

Approve the **7 × 7 grid plus calibration-only quantile implementation**, with
the fresh-run cost above as the planning estimate, or select the lower-cost
5 × 5 fallback. Official calibration launch and the one-shot held-out run
remain separate later approvals, as explicitly requested in the handoff.
