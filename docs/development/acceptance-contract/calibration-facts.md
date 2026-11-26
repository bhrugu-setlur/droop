# Calibration-only fact sheet for the acceptance contract (September 25, 2026)

Source: attempt 37 (`calibration-20260924-r2-37`, CANDIDATE 756/756, library SHA 7ef3b6a1…).
No held-out data exists. Files: `self-test.jsonl` (420 rows), `summary.json` (per-cell aggregates).

## Interpolation self-test (calibration only)
For each of 84 events, predict the five in-between calibration points (four edge midpoints and the
centre of the 3x3 slew x load grid) from the four OUTER corners with the production model
(`interpolate_discontinuous_rows`, pointwise bilinear on the shared grid aligned to input 50%). The
span is 2x the held-out span (held-out points are centres of the four sub-squares), so it is
pessimistic. Measures follow design section 7, computed by trapezoid on stored points, baseline
B = initial endpoint before t=0 and final endpoint after; activity A = integral |I-B|.

Per cell (median / 90th pct / max over events x 5 points):
- relative excess-energy error |dE_excess| / (1.8 A_ref): inv 0.04/0.62/0.62; nand2 0.007/0.17/0.48;
  mux2 0.004/2.43/3.27; clkbuf16 0.017/4.1/4.1; edfxtp 0.04/1.57/2.42
- integrated absolute current error / A_ref: ~0.9-1.1 median, 1.5-4.6 at 90th pct for every cell
- max current error / peak excess ref: medians 0.5-4.5; 90th pct 2.4-31
- max of |dt10|,|dt50|,|dt90|: medians 0.2-0.7 ns; 90th pct 1.2-7.6 ns
- quiescent endpoint errors: medians <1 nA; max ~60 nA

Example (inverter event 0, middle slew, min load): reference peak excess 5.4 uA; prediction 58 uA,
because blending a fast-edge ~100 uA spike with a slow-edge ~1 uA hump gives half of each.

## Reference magnitudes (calibration points)
Peak excess current (min / median / max, uA): inv 0.9/48/238; nand2 0.86/2.4/238; mux2 0.55/117/293;
clkbuf16 244/1217/2282; edfxtp 0.55/62/231. Activity A (fC): inv 1.1/3.3/329; nand2 1.1/2.1/304;
mux2 0.6/40/548; clkbuf16 42/493/2806; edfxtp 0.6/9/322. Quiescent current: up to ~120 nA.

## Reference precision (worst level-pair agreement over all 756 calibration conditions)
Max current difference <= 0.9993 uA (limit 1 uA); integrated |dI| <= 0.0014 fC; total energy difference
<= 0.0005 fJ; endpoint difference <= 0.0002 nA. Timing bounds 125 / 62.5 fs per level pair.
