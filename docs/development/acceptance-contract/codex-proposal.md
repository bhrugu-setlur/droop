# Proposed held-out numerical acceptance contract

This is a proposal for the section 7 amendment required by the current
discontinuous model. All observations below are calibration-only: attempt 37
completed 756/756 calibration conditions, and the fact sheet explicitly says
that no held-out data exists. The reference-precision numbers are therefore
measurement/resolution estimates, not held-out model errors. Sources are the
[calibration fact sheet](calibration-facts.md), [summary.json](summary.json), and the
approved [design specification](design-spec.md).

The existing [legacy acceptance coordinator](../../src/cell_current/acceptance.rs)
rejects a discontinuous profile or any model whose format is not version 1
because its scalar continuous-current contract has no jump matching or
residual checks. The rules below are the proposed reviewed amendment; they do
not change that source file.

## 1. Exact measures and jump-aware comparison

Let x ∈ {p, r} denote prediction or reference, and let Iₓ(t) be the full
signed supply current in amperes over the frozen observation window [a, b],
with t = 0 at the changed input's 50%-of-supply crossing. Use VDD = 1.8 V.
Evaluate every trace as its piecewise-linear function, not merely at stored
sample ordinates.

### Endpoints and bookkeeping baseline

The readiness manifest must freeze two non-adaptive settled intervals: a
pre-event interval W₋ ⊂ [a, 0) and a final settled interval W₊ ⊂ (0, b]. For
each trace define

    Iq,x⁻ = (1/|W₋|) ∫W₋ Iₓ(t) dt
    Iq,x⁺ = (1/|W₊|) ∫W₊ Iₓ(t) dt

The bookkeeping baseline is the step function

    Bₓ(t) = Iq,x⁻ for a ≤ t < 0
             Iq,x⁺ for 0 ≤ t ≤ b

It is not a claim that leakage changes instantaneously at t = 0; it is the
same bookkeeping rule for both traces. The endpoint errors are

    e_q⁻ = |Iq,p⁻ − Iq,r⁻|
    e_q⁺ = |Iq,p⁺ − Iq,r⁺|

### Energy, activity, and waveform measures

For x ∈ {p, r}, define

    Eₓ = VDD × ∫aᵇ Iₓ(t) dt
        (total signed energy)

    Xₓ = VDD × ∫aᵇ [Iₓ(t) − Bₓ(t)] dt
        (signed excess energy)

    Aₓ = ∫aᵇ |Iₓ(t) − Bₓ(t)| dt
        (activity charge)

    Q₁ = ∫aᵇ |Iₚ(t) − Iᵣ(t)| dt
        (integrated absolute error)

The reported energy errors are e_E = |Eₚ − Eᵣ| and e_X = |Xₚ − Xᵣ|. The
integral for Q₁ is on the physical, unaligned timelines. Compute it exactly
on the union of all piecewise-linear breakpoints, adding every zero crossing
of Iₚ − Iᵣ; a jump's value at one isolated instant has zero integral measure.
This follows the design's requirement to retain raw samples and compare
piecewise-linear traces, including zero crossings.

### Exact rule for current jumps and maximum error

The maximum-current metric must measure residual amplitude/shape, while the
timing metrics measure when the current occurs. Use this deterministic rule:

1. In each trace, make an ordered jump list Jₓ from every explicit
   piecewise-trace breakpoint τₓ,j whose one-sided limits differ:
   Δₓ,j = Iₓ(τₓ,j⁺) − Iₓ(τₓ,j⁻) ≠ 0. Continuous breakpoints are not jumps. Set
   the jump matching window to τJ = 100 ps.
2. Match prediction and reference jumps one-to-one, in time order, only when
   their jump signs agree and |τₚ,j − τᵣ,k| ≤ τJ. Choose the matching with
   maximum cardinality; among those choose the least sum of absolute time
   offsets; resolve any remaining tie by the lexicographically earliest
   reference-index sequence. Thus the rule is deterministic and cannot pair
   crossing events.
3. Construct the monotone piecewise-linear time map φ from prediction time to
   reference time through (a, a), every matched pair (τₚ,j, τᵣ,k), and (b, b).
   Compare the warped prediction Iₚ*(s) = Iₚ(φ⁻¹(s)) with Iᵣ(s). At a
   matched jump, compare left limits with left limits and right limits with
   right limits; never compare a pre-jump value against a post-jump value
   merely because the two jumps are at slightly different times.
4. Unmatched jumps are not discarded: they remain in the piecewise comparison
   and their one-sided residuals count. Define

       D∞ᴶ = sup over s ∈ [a, b] of |Iₚ*(s) − Iᵣ(s)|

   taking the supremum on each open continuous segment and including both
   one-sided limits at every breakpoint. For affine segments this is an exact
   endpoint calculation. If a model/reference jump differs by a sub-femtosecond
   offset, it is matched and aligned, so D∞ᴶ sees the jump-amplitude residual
   rather than a spurious cross-side sample difference.

The alignment is used only for D∞ᴶ. Eₓ, Xₓ, Aₓ, Q₁, and all timing points below
use the unwarped physical time. Therefore the rule cannot hide a timing error:
a matched jump can avoid contaminating the amplitude maximum, but its physical
displacement still contributes to the timing gate and, where applicable, the
unaligned Q₁.

### Activity timing points

For q ∈ {0.10, 0.50, 0.90}, define the cumulative activity

    Cₓ(t) = ∫aᵗ |Iₓ(s) − Bₓ(s)| ds

and, when timing is eligible, define

    tq,x = inf { t ∈ [a, b] : Cₓ(t) ≥ qAₓ }
    e_tq = |tq,p − tq,r|

Thus t10 = t0.10, t50 = t0.50, and t90 = t0.90. Use the leftmost crossing
if a flat portion reaches the threshold. Integrate through jumps using the
one-sided piecewise segments; jumps have zero area but their locations remain
physical timing information.

For diagnostics only, report the signed peak

    Ipk,x = max over t ∈ [a,b] of Ix(t)
    tpk,x = inf { t : Ix(t) = Ipk,x }

and also report Px = max over t ∈ [a,b] of |Ix(t) − Bx(t)|, the peak excess
used by the current normalizer. Neither Ipk,x nor tpk,x is a pass/fail gate;
the jump-aware D∞ᴶ and the three activity timings are the acceptance measures.

## 2. Normalizers and eligibility constants

The proposed constants are:

| Constant | Proposed value | Evidence and reason |
|---|---:|---|
| Charge floor Qfloor | **0.10 fC** | The smallest reported calibration activity is **0.5944802568 fC** (mux2_2), so this floor is below every observed calibration activity. It is also above 10 × 0.0014440836 = 0.0144408357 fC, the worst reported reference integrated-current difference, and leaves enough energy normalization for the 10x reference rule below. ([summary.json](summary.json)) |
| Current floor Ifloor | **1.0 µA** | The worst reported reference maximum-current difference is **0.9993475327 µA** (mux2_2), so 1 µA is the measurement-scale floor rather than an invented sub-noise denominator. The smallest observed reference peak excesses are only **0.5462228 µA** and **0.5545232 µA** (mux2_2, edfxtp_1), so the absolute current gate must remain in force for those small events. ([summary.json](summary.json)) |
| Activity/noise floor Anoise | **0.020 fC** | This is above 10 × 0.0014440836 = 0.0144408357 fC of worst reference integrated-current disagreement, but only about 3.4% of the smallest observed activity, 0.5944802568 fC. It separates timing that is below the reference noise scale from activity seen in every current calibration family. ([summary.json](summary.json)) |
| Baseline factor kbase | **10** | Section 7 requires kbase ≥ 10. The supplied files do not report a distribution of Rbase or the frozen window lengths, so there is no evidence for a larger numeric value. Use the minimum permitted value and enforce Ar > 10Rbase,r, which makes the possible baseline-shift contribution at most one tenth of the activity normalizer. The endpoint precision is only **0.0001988681 nA** worst case while quiescent currents reach **123.3051 nA**, so baseline bookkeeping must remain a separate eligibility check, not be absorbed into timing. ([summary.json](summary.json)) |

For every event, use

    Qn = max(Ar, Qfloor)
    Pr = max over t ∈ [a,b] of |Ir(t) − Br(t)|
    Pn = max(Pr, Ifloor)

Timing is eligible only when Ar > Anoise and Ar > kbase Rbase,r, where

    Rbase,r = |Iq,r⁺ − Iq,r⁻| × (b − a)

## 3. Proposed numeric limits, error arithmetic, and intended use

All comparisons below are inclusive (≤), and every case must satisfy all
applicable gates. The normalized gates are

    NE = eE / (1.8 × Qn)
    NX = eX / (1.8 × Qn)
    N1 = Q1 / Qn
    N∞ = D∞ᴶ / Pn

| Measure | Proposed pass limit | Reference-error arithmetic at the worst normalizer floor |
|---|---:|---|
| Total signed energy NE | **0.10** | At Qn = 0.10 fC, allowed error is 0.10 × 1.8 × 0.10 = 0.018 fJ. Ten times the worst reported total-energy refinement difference, 10 × 0.0004530445 = 0.004530445 fJ, is below 0.018 fJ. ([summary.json](summary.json)) |
| Signed excess energy NX | **0.10** | The same floor gives 0.018 fJ allowed. The files do **not** separately report a reference excess-energy refinement difference; the total-energy value cannot be silently substituted as proof. Before contract approval, a calibration-only control must establish eX,ref ≤ 0.0018 fJ at the floor, because 0.018 / 10 = 0.0018 fJ. If it cannot, the comparison is INVALID and the limit is not widened. |
| Integrated absolute current N1 | **0.20** | At Qn = 0.10 fC, allowed error is 0.020 fC. Ten times the worst reported reference value is 10 × 0.0014440836 = 0.0144408357 fC, below 0.020 fC. ([summary.json](summary.json)) |
| Jump-aware maximum current, absolute D∞ᴶ | **10.0 µA** | Ten times the worst reported reference current difference is 10 × 0.9993475327 = 9.9934753 µA, below 10.0 µA. ([summary.json](summary.json)) |
| Jump-aware maximum current, normalized N∞ | **10.0** | At Pn = 1.0 µA, the reference error is at most 0.9993475 normalized units; 10 × 0.9993475 = 9.993475 < 10. ([summary.json](summary.json)) |
| Each of t10, t50, t90 | **100 ps** absolute error | Use the worst reported level-pair timing bound, 125 fs, as the conservative timing-resolution estimate. 10 × 125 fs = 1.25 ps, below 100 ps. ([README.md](calibration-facts.md)) |
| Each quiescent endpoint eq⁻, eq⁺ | **0.010 nA** | Ten times the worst reported endpoint difference is 10 × 0.0001988681 = 0.001988681 nA, below 0.010 nA. ([summary.json](summary.json)) |

The 100 ps jump-matching window in section 1 is also at least ten times the
125 fs worst timing-resolution bound (100 ps / 125 fs = 800). It is an
alignment rule, not permission to ignore timing: the timing limit is measured
on the unwarped traces and is also 100 ps.

The intended-use rationale for the limits is as follows.

- The RC solver responds to delivered charge as well as instantaneous current.
  A signed energy or excess-energy error larger than 10% of the active-charge
  scale can change the excitation that produces an IR/droop result; the
  0.018 fJ floor allowance is 39.7 times the single known total-energy
  reference error, or 3.97 times its required 10x allowance. Smaller numerical
  differences are below the proposed
  cell-level charge budget. Signed energy alone is not enough because positive
  and negative current errors can cancel, which is why N1 is separate.
- N1 ≤ 0.20 limits cancellation-free misplaced current to one fifth of the
  activity charge. That is the shape guard relevant to an RC convolution:
  a narrow positive/negative error that cancels in signed energy still enters
  the transient response. A larger L1 error can materially change a local
  droop waveform even if total energy agrees.
- The maximum-current gates protect the instantaneous local-drop input. The
  absolute 10 µA cap is small compared with the largest observed peak excess,
  **2,282.3873 µA** (clkbuf_16), while it prevents the normalized rule from
  permitting an unbounded error on the **0.5462–0.5545 µA** low-activity peaks.
  The 1 µA floor makes the normalized ratio honest at the reference precision
  scale. ([summary.json](summary.json))
- A current pulse at the wrong time can produce a different RC droop even when
  its charge is correct, so each activity quantile gets its own 100 ps gate.
  The available facts contain no RC time-constant distribution from which to
  derive a tighter physical number; 100 ps is therefore an explicit
  cell-current policy limit, not a claim about every later power grid. It is
  far below the calibration self-test's reported 0.2–0.7 ns timing medians
  and 1.2–7.6 ns 90th-percentile errors, so it is not selected to make the
  current model pass. ([README.md](calibration-facts.md))
- Initial and final quiescent current are the DC/baseline input to the grid.
  The 0.010 nA endpoint cap is 50 times the worst known endpoint reference
  difference but only about 0.008% of the largest reported quiescent current,
  123.3051 nA. It prevents a steady bias from being hidden by transient
  cancellation; it is a per-cell contract, not a whole-chip leakage claim.
  ([summary.json](summary.json))

These limits are deliberately not calibrated to pass the current model. The
calibration self-test reports integrated-error ratios around **0.9–1.1 at the
median** and **1.5–4.6 at the 90th percentile**, versus 0.20 here; maximum
current ratios reach **2.4–31 at the 90th percentile**, and timing errors reach
**0.2–0.7 ns at the median** and **1.2–7.6 ns at the 90th percentile**. The
self-test spans twice the held-out span and is therefore pessimistic, but it is
still calibration-only evidence; no held-out error was used to select a limit.
([README.md](calibration-facts.md))

Before opening held-out references, the three reference resolutions and
calibration resampling must demonstrate at most one tenth of every applicable
limit. The excess-energy value is the one explicit missing fact: the supplied
summary has refprec_energy_fJ but no refprec_excess_energy_fJ, so its
calibration-only control must be measured and recorded rather than inferred.

## 4. Separate quiescent/steady-state gating

Classify from the reference, never from candidate quality:

1. If Ar ≤ Anoise = 0.020 fC, classify the case as quiescent and report
   t10, t50, t90 as unavailable. Missing timing is not a pass and is not an
   omitted row.
2. For a quiescent reference, apply the non-timing gates anyway. Because
   Qn = Qfloor = 0.10 fC whenever the activity is below the noise floor, the
   normalized energy allowance is 0.018 fJ and the integrated absolute-current
   allowance is 0.020 fC; the absolute/normalized maximum-current allowances
   remain 10.0 µA/10.0, and both endpoints must be within 0.010 nA.
3. If the reference is quiescent but the prediction is over-active, compare the
   full signed traces and apply those same energy, L1, maximum-current, and
   endpoint gates. It fails if any applicable bound is exceeded; it does not
   receive a timing pass merely because the reference has no timing point.
4. If Ar > Anoise but Ar ≤ 10Rbase,r, the reference is active but its timing is
   unresolved by the bookkeeping baseline. Mark the case and overall attempt
   INVALID, not PASS or ordinary model FAIL. If it is active and Ar > 10Rbase,r,
   require all three timing limits. If the active reference has a quiescent
   prediction, the timing comparison fails because the prediction has no
   eligible activity points.

All 84 event classes remain mandatory. A quiescent classification only removes
the three timing gates; it never removes energy, current, waveform, or endpoint
evidence.

## 5. Freeze recommendation for the currently approved model

Option (a)—freeze the contract and record an expected FAIL—would be a valid
scientific negative result under the design's philosophy, because it would
preserve the pre-held-out contract and show that this interpolation model is
not accurate enough. Option (b)—obtain separate approval for a model revision
before generating any held-out reference—avoids consuming the one held-out
data budget on a run already expected to fail for systematic shape and timing
reasons.

**Decision: choose option (b), and do not open held-out data for the current
pointwise-blending model.** The calibration-only self-test already shows about
100% integrated shape error at the median, current-shape outliers up to 31x at
the 90th percentile, and 0.2–7.6 ns timing errors at twice the held-out span;
that is a structural blending problem, not a borderline contract miss. Revise
the model under a separately approved change while preserving this proposal
and all calibration evidence, then freeze the reviewed contract and open
held-out data only after a calibration-only jump-aware self-test makes the
candidate plausibly compatible with these limits. No held-out result and no
limit relaxation should be used to rescue the current candidate.
