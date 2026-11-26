# Held-out acceptance contract — combined proposal (Claude + Codex), draft 1

Status: **proposal for user decision, not frozen.** It becomes binding only
after it is written as a dated, hashed contract, independently reviewed, and
approved by the user by hash. No held-out data exists, and none was used.

Inputs:

- Independent drafts: `claude-proposal.md` and `codex-proposal.md`.
- Calibration-only facts: `README.md`, `summary.json`, and the interpolation
  self-test in `self-test.jsonl`.

## Joint recommendation (both drafts agree)

**Do not open held-out data for the current model.** The approved model blends
the four nearest calibration waveforms point by point in time. The
calibration-only self-test predicts in-between calibration points, at twice
the held-out span. Against the limits below it shows:

- integrated shape error of about 100% of activity at the median;
- 10 ps-averaged peak errors of 50–200% at the per-cell median, with 0–22% of
  points per cell within 20%;
- timing errors of 0.2–0.7 ns at the median.

That is a structural blending problem, not a borderline miss. The 336 held-out
conditions are single-use: the design requires genuinely new test conditions
for a revised model. Spending them now would buy a predictable FAIL.

Recommended path:

1. Approve these limits in principle.
2. Approve a calibration-only model revision. The natural candidate stretches
   each waveform's time axis by its input transition time before blending.
   This departs from design §3's point-by-point blending, so it is a scope
   decision for the user.
3. Evaluate the revision with the same self-test.
4. Freeze and review the contract.
5. Run held-out once.

## Measures (design §7)

Notation: `I` is the signed supply current. `B` is the step baseline (initial
quiescent current before t=0, final from t=0), using the existing frozen
endpoint rules. The window is [a,b]. `A = ∫|I_ref − B_ref|` is the reference
activity, and `P = max|Ī_ref − B_ref|` is its peak.

| Measure | Pass limit (inclusive) | Reason (droop-solver use) |
|---|---|---|
| Total energy error | ≤ 10% × 1.8 × max(A, 0.1 fC) | Charge per event drives static and average IR drop. |
| Excess energy error | ≤ 10% × 1.8 × max(A, 0.1 fC) | Same; excludes leakage bookkeeping. |
| Integrated absolute current error ∫\|I_pred − I_ref\| | ≤ 20% × max(A, 0.1 fC) | Bounds misplaced current that cancels in energy but still drives transient droop. |
| Peak current error at solver resolution: max\|Ī_pred − Ī_ref\|, with Ī = average over 10 ps | ≤ max(10 µA, 20% × P) | Local instantaneous drop. The 10 ps averaging means a jump at a slightly different instant costs only its charge. |
| Timing t10, t50, t90 (each, when eligible) | ≤ max(20 ps, 10% × (t90 − t10)_ref) | A correct pulse at the wrong time gives different droop; the limit scales with how long the event lasts. |
| Quiescent endpoints (initial, final) | ≤ max(10% × \|Iq_ref\|, 1 nA) | Static leakage bias. |

The unaveraged maximum error and every raw measure are reported as diagnostics.

## Floors and eligibility

- **Charge normalizer floor: 0.1 fC.** It is below the smallest calibration
  activity (0.59 fC). With the 20% limit it still allows 0.02 fC, which is at
  least 10× the reference's 0.0014 fC.
- **Activity (noise) floor: 0.02 fC.** Below this, a reference is *quiescent*:
  timing is not evaluated, but every other gate applies. An over-active
  prediction still fails the energy and current gates.
- **k_base = 10,** the design minimum. Timing is eligible only if
  A > max(0.02 fC, 10 × R_base), where R_base = |Iq_final − Iq_initial| × (b − a).
  An active reference that fails this is INVALID, not PASS. An active reference
  with a quiescent prediction fails timing.

## 10× reference-precision check

The worst calibration level-pair agreement is:

| Quantity | Reference precision | Smallest allowed error | Ratio |
|---|---|---|---|
| Current | 0.9993 µA | 10 µA | ≥ 10× |
| Integrated charge | 0.0014 fC | 0.02 fC | ≥ 10× |
| Total energy | 0.0005 fJ | 0.018 fJ | ≥ 10× |
| Timing | 125 fs | 20 ps | 160× |
| Endpoints | 0.0002 nA | 1 nA | ≥ 10× |

**Open item (Codex):** the excess-energy reference precision was not
separately measured. It must be measured from calibration data before freezing
(limit: ≤ 0.0018 fJ at the floor).

## Where the drafts differed, and what was chosen

| Item | Claude | Codex | Chosen, and why |
|---|---|---|---|
| Jumps and peak error | 10 ps averaging | Match jumps within 100 ps and time-warp for the max only | Averaging: simpler, tied to the solver's time step, and cannot hide timing error. |
| Peak limit | 20% × max(P, 10 µA) | 10 µA absolute (and ≤ 10× normalized) | max(10 µA, 20% × P). Claude's original allowed 2 µA at small peaks, which violates the 10× rule; Codex's flat 10 µA is 0.4% of a 2.3 mA clock-buffer peak, which is too strict for droop use. |
| Integrated error | 30% | 20% | 20%, consistent with the peak limit. |
| Timing | max(20 ps, 10% of duration) | 100 ps flat | Scaled: 100 ps is huge for a 50 ps event and tight for a 1 ns one. |
| Quiescent limit | max(10%, 1 nA) | 0.010 nA | max(10%, 1 nA): 0.01 nA is 0.008% of the largest leakage, far below droop relevance. |
| Floors | 1 fC / 10 µA / noise 1 fC | 0.1 fC / 1 µA / noise 0.02 fC | Codex's charge and noise floors, so every calibration-scale event keeps its timing check. The 10 µA current minimum is built into the peak limit. |

## Outcome rules (design §7, unchanged)

- **PASS** only if all 336 cases have valid references and pass every
  applicable gate.
- **FAIL** if any valid mismatch occurs.
- **INVALID** if any reference or prerequisite is missing or invalid.

No averaging across cases, no retuning, and no quiet reruns.
