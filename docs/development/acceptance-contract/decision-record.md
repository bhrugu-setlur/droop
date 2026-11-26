# Acceptance direction decisions (September 25, 2026)

Recorded user decisions after reviewing `combined-proposal.md`, the Claude + Codex draft:

1. "I approve both." The user approved **the proposed pass limits in principle**
   and **a calibration-only model revision before any held-out data is opened**.
2. This is not approval of a frozen acceptance contract. The binding approval
   remains a separate step on the exact dated, hashed contract, after
   independent review, as required by the design (section 7) and AGENTS.md.
3. The model revision departs from design section 3's point-by-point blending.
   The user approved that scope change. The revision may use calibration data
   only. It is graded by the calibration interpolation self-test against the
   approved limits, and needs its own review before the contract is frozen.

No held-out references have been generated.

## Open item closed: excess-energy reference precision

Codex flagged that excess-energy refinement precision was not separately
measured. It is bounded from the attempt-37 case records by

    |dX| <= |dE| + 1.8 (|dIq_initial| |a| + |dIq_final| b)

over every level pair of all 756 conditions. The worst bound is **0.000454 fJ**
(condition 35/0/1, levels 0/1). The smallest allowed excess-energy error,
0.018 fJ at the 0.1 fC floor, is 39.7 times this, which satisfies the 10x rule.
