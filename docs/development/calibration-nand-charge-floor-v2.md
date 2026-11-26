# Tighter NAND charge-floor calibration revision

This calibration-only revision uses the existing authorization to repair the
simulation under unchanged pass limits. Held-out acceptance remains excluded.
The full NAND screens are still running; no official launch is cleared yet.

The previous [4e-18 C candidate](calibration-nand-charge-floor.md) failed event7,
slew index0, load index0. Its levels1/2 smooth-current difference reached
18.67127004994568 microamps at -8.333330909096989 ps, above the existing budget.
Its queued production replay was retired before dispatch. The independent review
was preliminary; no final approval, version-2 record or official run was created.
Its code, exact profile and native evidence are preserved.

The parallel4e-20 C screen passed the same condition under the original comparison
algorithm: levels1/2 one-sided smooth-current difference24.389523172579084 nA,
with the prescribed corners retained. All native calls completed at that point.
This is evidence for continuing the tighter candidate, not a full-grid pass.
Both candidates had passed all90native calls and10complete known difficult
conditions before their full392-condition screens began.

The new exact fixture is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-charge4e20-provisional.json`,
SHA-256 `27ae17e0b13f13044de0e88b2a864912cb1baab534ff3ff42fd63ee48c2da06a`.
Its policy `nand_klu_charge4e20_edf_charge2_v3` selects NAND CHGTOL4e-20 C at all
three refinement levels. NAND retains KLU, the flip-flop retains SPARSE/2e-22 C,
and other cells retain SPARSE/4e-22 C. Every physical input, waveform, Gear2
integration setting,80fs auxiliary knot, timestep, current/voltage tolerance,
comparison rule, pass limit and resource bound stays unchanged. Earlier profiles
keep their exact behavior. This is a fixed cell policy; there are no retries or
per-condition changes based on simulation outcomes.

The charge-floor diagnosis and known10evidence are described in the preceding
amendment.4e-20 C is100times tighter than the rejected4e-18 C candidate, while
remaining above the old4e-22 C setting that repeatedly collapsed to tiny steps.
No numerical pass threshold is adjusted to accommodate the measured error.

Synthetic regressions check846canonical decks per charge-floor profile: all84
central event classes plus10additional NAND coordinates, including7/0/0, all
three roles and levels. Only NAND CHGTOL may change from the previous cell policy.
Tests cover exact hashes, unchanged budgets/resources, review binding and correct
runtime charge/solver observations. Default tests launch no native simulator.

Before official use: the complete4e-20 NAND screen must pass all392conditions and
3,528calls; an exact591-condition production replay must match the diagnostic
comparisons with all overrides disabled; software checks, a fresh clean build,
one independent exact-build review/v2 record and actual resource/readiness
admission must pass. Standing authorization then covers a detached official
calibration with sleep protection and Mac alerts. Final held-out acceptance
still requires its separately frozen contract and explicit user approval.
