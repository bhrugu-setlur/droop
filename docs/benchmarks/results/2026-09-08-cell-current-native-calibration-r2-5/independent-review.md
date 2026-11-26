# Independent discontinuous-current contract and code review

Reviewer role: independent. Review performed by the delegated final-review agent.
Reviewed implementation commit: `826d13da45189c44b03129d9dac5458639264f73`.
Compared parent: `8d2d68861b696d020c39a01438d5d7a4e42a7b9f`.
Verdict: **approved** for the scoped discontinuous-current calibration contract and implementation.

This is my actual independent conclusion after inspection, not an inferred or operator-authored approval. No blocking correctness, scientific-contract, or admission finding was identified. This review does not authorize execution by itself and does not claim simulator convergence or current-model accuracy.

## Scope and evidence inspected

Read the current global/project guidance, readiness-review version 2, the authorized discontinuity proposal, and revision-1 discontinuity contract. Reviewed the complete source changes in discontinuity.rs, types.rs, metrics.rs, model.rs, inputs.rs, process.rs, calibration/publication.rs and native_calibration/tests.rs, their surrounding callers, and the new exact profile. Confirmed the reviewed snapshot is clean and has the stated parent/HEAD. Verified every entry in the handoff selected-identities map against this snapshot.

Inspected the completed development full-check logs: 937 Rust tests passed, four ignored; 18 Python tests passed; formatting and whitespace checks have empty successful logs. Examined the synthetic regression tests directly and the retained nine-trace offline production replay result. I did not rerun the expensive full suite, launch ngspice or Docker, generate references, or modify measured/source files. Read-only diff whitespace verification also passed.

The new profile is exactly 4,151,184 bytes with SHA-256 `fea7d239d7b6f74a647d716311cca7194dcdab490a7e6b30b6be803cc301f677`. Independently confirmed its parsed content differs from the charge profile only by `current_representation: "discontinuous-v1"`.

## Scientific-contract assessment

The change explicitly replaces the original pointwise comparison claim at reconstructed transitions. It does not present the revised route as having passed the original contract. The declared 100 fs temporal resolution is tied to one percent of the minimum legal input slew, and the 1e-19 C total absolute reconstruction allowance is explicitly the product of that resolution and the retained 1 microamp current bound. These are a chosen, limited representation claim, not a demonstrated silicon-accuracy bound. Their values and the deterministic classification/estimation rules are fixed in the reviewed implementation before the new measurement.

Every raw interval outside a classified reconstruction band is preserved. The represented bands retain separate left/right limits and zero-duration jumps rather than invented finite ramps or impulse charge. The raw-to-representation maximum and signed/absolute charge residuals are calculated and retained. The absolute residual is integrated on the union of knots with zero-crossing splitting and cannot cancel opposite-signed overshoot. Its total is gated across the trace; unclassified/overlapping/too-wide/excess-count features fail rather than receive an unchecked exemption.

The comparator requires matched jump count and direction, bounds both limits, signed amplitude and timing, and bounds smooth differences after a monotone landmark time map. Raw pairwise integrated-current and energy checks, endpoint checks, activity relation/timing rules, and voltage reference checks remain on their original route. The original maximum values and their original-budget booleans are retained in successful revised evidence. The saved-trace replay's original maxima remain failing; the replay is correctly described as development verification, not a new native result.

## Software and boundary assessment

One-sided curve evaluation and integration are consistent: right limits start segments, left limits end them, and zero-duration jumps contribute no charge. Smooth resampling checks original knots, preserves explicit jumps and profile knots, and fails the existing point cap. Model version 2 stores per-row times; parsing binds the version to the exact profile and enforces row, total-point and byte bounds. Legacy version 1 retains its byte interpretation. Bilinear prediction takes the union of all contributing one-sided curves, preserving extra jumps rather than favorably aligning them. Synthetic coverage includes charge, overshoot/spike rejection, timing/amplitude/topology/smooth failures, missed peaks, bounded resampling, model round-trip/prediction and malformed/legacy rejection.

Exact profile admission retains previous profiles, native settings, physical stimulus and resource limits. A changed profile with the representation marker is rejected. The checked R2 route still needs its bound version-2 implementation/executable review record and existing readiness/source/tool prerequisites. Legacy approvals and old measured results are not rewritten. R3 entry points are not enabled. The legacy acceptance comparator explicitly refuses revised references, preventing a silent old-metric pass.

## Limits and next boundary

Approval is for fresh bounded calibration using this exact reviewed implementation/profile and the separately verified run identity. The normal runtime may still stop on another condition, classification rule, numerical limit or resource cap. Failed future limits must not be raised merely to obtain a pass.

This representation does not prove that each classified transition is an intrinsic physical discontinuity, does not promise pointwise current accuracy inside reconstructed bands, and does not establish the network impact of that residual. Future held-out acceptance still needs its separately approved contract/evidence schema using this representation and explicit scientific claim. In particular, interpolation can create additional jumps and a later comparison can legitimately fail them. No held-out reference, Task 10 acceptance, source provisioning, Docker or final-4 execution is approved by this review.
