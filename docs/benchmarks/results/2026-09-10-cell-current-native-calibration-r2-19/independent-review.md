# Independent final affected scientific and code review

Reviewer role: independent. Verdict: **approved**.

Implementation commit: `0d386cfb3a09c07ba454406da807cee899348da1`.
Compared with consumed parent: `96c5420bb96d1cb815250855a03ebd06fd280c9f`.
Runner SHA-256: `f905301d58be7c2bc4a88aad8869df7a18772077b5bd7c19ef0710612f907fba`; length 2,562,272 bytes.
Profile SHA-256: `0248aead6e10243fa352edd6c627d55adb4a892e6ce42c1374c94967650955d2`; length 4,151,305 bytes.
Manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings and contract assessment

No blocking findings in the affected implementation or explicitly revised provisional reconstruction contract.

This change revises the reconstruction definition; it must not be described merely as a solver accuracy improvement or as unchanged interpretation of earlier profiles. The amendment makes that distinction explicit with current_representation revision 4, preserves the earlier midpoint rules for older identities, and leaves attempt 18 BLOCKED. It correctly limits the anchored one-sided values to bounded numerical estimates, not proof of instantaneous device current or intrinsic discontinuities. The counterfactual replay supports the software definition, not a fresh measured calibration result.

Using prescribed input-corner times is defensible for the narrowly bounded association implemented here: the timing comes from the validated source waveform rather than selecting a favorable current sample. Corners are stationary/ramp changes in emitted-voltage proof, aligned by the trace's actual finite measured origin. Collinear ramp samples and constant-voltage guard segments do not create corners; identical times are deduplicated and boundary times excluded. Preparation lies outside this analysis window. Internal current groups without an intersecting source band retain their previous midpoint treatment.

The classifier is unchanged. Reconstruction still requires an existing detected candidate group, with unchanged increment/local-continuation tests, grouping, 64-jump cap and 1 fs span limit. The new cluster-time helper anchors only when exactly one fixed half-femtosecond source band intersects and contains the entire group. Ambiguous bands and protruding groups fail. It cannot create a jump from a source corner alone, widen a band or clip the candidate. Existing estimator-boundary and inter-jump separation checks are applied after the anchor selection. The one-sided extrapolation stencil remains at plus/minus h/2 and h, and raw knots outside the reconstruction interval remain unchanged.

Complete signed and absolute reconstruction residual accounting remains in force, including overshoot and the unchanged absolute charge ceiling. Both one-sided refinement comparisons and independently generated model signatures use the shared reconstruction dispatcher and corner extraction. The raw-first route remains available at its unchanged full-window current bound; original raw integrated-current/energy, endpoint, activity/timing and control checks remain mandatory. All resampling, size, resource and numerical pass limits are unchanged. Model format 2 already represents explicit jump times/limits; its predictor is unchanged and held-out acceptance remains guarded.

The new marker is admitted only under its exact profile identity. The native options, preparation guard and previous numerical schedules are inherited without change. Matching fresh version-2 review identity is required; old review records, unknown/altered markers and readiness misuse are rejected. No native deck, emitted waveform, source/tool identity or scientific run inventory is changed.

## Verification inspected

- Independently checked exact HEAD and clean checkout state.
- Independently hashed all 5,753 selected-identities.json entries against the reviewed build: zero mismatches.
- Independently hashed/measured runner, profile and manifest identities above. Direct byte comparison confirmed the sole profile change is discontinuous-v3 to discontinuous-v4.
- Inspected the complete source diff, reconstruction grouping/anchoring/residual path, raw-first and raw metric gates, source-proof corner extraction, alignment-origin provenance, shared signature reconstruction, exact admission/settings selectors, tests and scientific amendment.
- Four new regression tests cover emitted-voltage corner selection and missing/nonfinite origins; ordered/interior/ambiguous anchors; unchanged external raw values and residual bounds; protruding bands and overshoot refusal; curved-recovery sampling-shift removal; and all 6,804 byte-identical decks/input proofs with admission/stale/altered-profile refusal.
- Retained full-83ef28_5 logs show 961 Rust tests passed, four ignored, and 18 Python tests passed. Formatting and whitespace logs are empty success outputs; all four new tests passed in the full check.
- Inspected the counterfactual replay implementation, summary and per-case records. Independently verified all 110 per-case record hashes and checked their recorded reference/measurement/control/refinement success. They cover 990 retained traces with 190 raw-full-window and 30 one-sided comparisons. Retained focused-zhzz4adu shows all 110 replay tests passed. These records remain development verification only; attempt 18 is not relabeled.
- Release-build identity and three argument-only smoke records were inspected; smoke commands returned intended argument rejections without native execution.

No native execution, additional full suite, source edit or evidence mutation was performed during this review. This actual artifact may be packaged into the version-2 record for the identified exact build, runner and profile. Approval covers the revised provisional reconstruction contract and implementation, not completed calibration, raw instantaneous-current accuracy or final acceptance. Held-out references, Task 10, R3, Docker, provisioning and final-4 remain excluded.
