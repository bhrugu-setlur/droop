# Interpolation prototype, calibration-only (September 25, 2026)

`proto.py` predicts the five in-between calibration points of every event, 420
in total, from the four outer corners. This is twice the held-out span. Each
prediction is graded against the approved-in-principle limits in
`../combined-proposal.md`. Curves come from the attempt-37 library, exported
by the test-only `interpolation_self_test::curves`. The script samples on a
0.05 ps grid.

| Check | Pointwise blend (current model) | Activity-quantile blend (line up, then blend) |
| --- | --- | --- |
| Energy (total and excess) | 292/420 | 292/420 |
| Shape (integrated) | 110/420 | 156/420 |
| Peak (10 ps average) | 78/420 | 179/420 |
| Timing (eligible points) | 128/420 | 192/420 |
| Idle endpoints | 276/420 | 276/420 |
| **All checks** | **73/420** | **114/420** |

Per cell, all checks passing (pointwise → quantile): inv 0 → 0/10,
nand2 4 → 8/40, mux2 20 → 36/120, clkbuf16 1 → 1/10, edfxtp 48 → 69/240.

Findings:

- **Quantile blending helps shape, peak and timing, but is far from passing
  everywhere at this span.** It interpolates activity timing and charge per
  activity fraction.
- **Energy and idle failures are the same for both methods,** because both
  blend charge and endpoints linearly. Energy depends non-linearly on slew and
  load across the full span.
- **At the maximum load, the "idle" endpoints are not settled leakage.** For
  example, event 20's initial current is 49.6 nA at maximum load versus 2.49 nA
  elsewhere, and event 5's final current is 13.7 to 45.9 nA. Linear blending
  therefore misses the quarter points.
- **The held-out span is half this one.** For smooth dependence, linear
  interpolation error shrinks by about 4x, so these counts are pessimistic.
  However, the calibration data cannot measure held-out-span error directly.
