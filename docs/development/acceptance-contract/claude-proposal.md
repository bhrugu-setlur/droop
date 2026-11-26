# Held-out acceptance contract — independent draft (Claude)

Written before reading the Codex draft. Uses calibration data only (`README.md`, `summary.json`).

## Intended use

The model supplies per-event supply current to a power-grid RC droop solver. For
droop, what matters, roughly in order: the charge each event draws (sets average
and static IR drop), where in time that charge is drawn at the grid's resolution
(tens of ps; sets dynamic droop), the peak current at that resolution, and leakage
(static IR drop when summed over many cells). Features narrower than the solver's
time step matter only through their charge.

## Measures (all from design section 7)

Let `I` be the signed supply current and `B` the bookkeeping baseline: initial
endpoint before t=0, final endpoint from t=0. Window [a,b] is the event's
analysis window. `A = ∫|I_ref − B_ref|`.

1. **Total energy:** `|E_pred − E_ref| ≤ 0.10 · 1.8 · max(A_ref, Q_floor)`.
2. **Excess energy:** the same limit applied to `1.8 ∫(I − B)`.
3. **Integrated absolute error:** `∫|I_pred − I_ref| ≤ 0.30 · max(A_ref, Q_floor)`.
4. **Maximum current error,** at solver resolution: compare `Ī(t)`, the average of
   `I` over a centred window τ = 10 ps. Require
   `max|Ī_pred − Ī_ref| ≤ 0.20 · max(max|Ī_ref − B_ref|, I_floor)`.
   Averaging makes an input-corner jump at a slightly different instant cost only
   its charge, which items 1–3 already bound. Raw, unaveraged maxima are reported
   as diagnostics only.
5. **Timing,** when eligible: `|Δt10|, |Δt50|, |Δt90| ≤ max(20 ps, 0.10 · (t90_ref − t10_ref))`.
6. **Quiescent endpoints:** `|ΔIq_initial|, |ΔIq_final| ≤ max(0.10 · |Iq_ref|, 1 nA)`.

## Floors and eligibility

| Quantity | Value | Why |
|---|---|---|
| `Q_floor` | 1 fC | 700× the worst reference integrated error (0.0014 fC). The quietest calibration events are about 0.6 fC. |
| `I_floor` | 10 µA | 10× the reference's 1 µA refinement agreement. |
| Activity (noise) floor | 1 fC | `A ≤ 1 fC` → quiescent. |
| `k_base` | 10 | Design minimum; baseline shift ≤ 10% of `A`. |

A condition is timing-eligible if `A_ref > max(1 fC, k_base · R_base)`.

Quiescent references (`A_ref ≤ 1 fC`): timing is not evaluated. Items 1–3 use the
floor, item 4 the current floor, and item 6 always applies. An active reference
with a quiescent prediction fails timing.

Every limit is ≥ 10× the measured reference error: current 10 µA vs 1 µA; charge
and energy floors vs 0.0014 fC / 0.0005 fJ; τ = 10 ps vs a 62.5 fs timing bound.

## Expected outcome and recommendation

The calibration self-test predicts in-between calibration points with the
approved pointwise blending, at twice the held-out span. Medians against these
limits:

- Excess-energy errors are often within 10%.
- Integrated errors are about 100% of `A`.
- 10 ps-averaged peak errors, relative to `max(averaged peak excess, 10 µA)`,
  have per-cell medians of 0.51–2.09. Only 0–22% of points per cell are at or
  below 0.20 (computed in `self-test.jsonl`).
- Timing errors are 0.2–0.7 ns.

At half the span the errors shrink, but blending two curves with differently
timed activity still produces two half-height features. The shape and timing
measures are therefore likely to FAIL for this model under any limit justified
by droop use.

Held-out conditions are single-use: the design says a revised model needs
genuinely new test conditions. Running now would probably spend all 336 on a
predictable FAIL. **Recommendation:** before opening any held-out data, propose a
separately approved, calibration-only model revision, and evaluate it with the
same self-test. The natural candidate is to stretch each waveform's time axis by
its input transition time before blending. Otherwise, freeze this contract as
written and accept a probable, clearly reported FAIL.
