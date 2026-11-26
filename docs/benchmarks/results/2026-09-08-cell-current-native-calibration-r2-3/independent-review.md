# Independent calibration precision review

Date: September 8, 2026
Reviewer: independent code-review agent, separate from the implementing/building agent
Reviewed commit: `a6253437a0ed951586515b109f7e88ba9e4b6382`
Comparison base: `35d11b7f3505082a18bcaae9f28f867a80835252`
Verdict: **approved** for this exact software change and its documented calibration-precision amendment. No blocking correctness or scientific-contract findings were identified.

## Scope and findings

I inspected the complete new source, profile and development-document delta from the previously reviewed breakpoint build, applicable project guidance, and the new calibration-precision amendment. The prior calibration coordinator, publication, admission and time-axis reviews remain the baseline. The reviewed snapshot is clean; archived attempt-2 output is consumed evidence and was not edited.

The new profile tightens RELTOL and ABSTOL at all three levels and adds 13 first-event signature-grid points. Independent parsed-content comparison confirmed that every other profile field, including the other 83 grids, timestep limits, integration method, pass budgets and windows, remains unchanged. The new first grid retains every old point. All event grids remain finite, strictly increasing and bounded by the original analysis window. The exact new profile is SHA-256 `6bd1ca9e0ab85d38ce768854e2926fd5b1410ee7c11e2e12cdc6fac7ddabd3e9`, length 4,151,140 bytes, below the existing 4 MiB bound.

The renderer adds fixed CHGTOL/VNTOL/TRTOL values only for that exact manifest/profile binding. It uses the same level-indexed constants as diagnostic verification: CHGTOL 1e-22, 5e-23 and 2.5e-23 C; VNTOL 1e-9, 5e-10 and 2.5e-10 V; charge-based TRTOL 1 throughout. Existing canonical level validation precedes rendering and diagnostic checks. The new profile retains the previously reviewed collinear input-source guards; previous profiles retain their previous rendering.

The strict option parser now retains the observed charge and voltage tolerances and distinguishes charge-based from voltage-based truncation. The precision route rejects any mismatch, including the wrong truncation mode, before direct-source effective-settings evidence can be created. The retained raw diagnostic streams and their hashes remain the durable observed-option evidence. These constants are bound by the exact profile and version-2 reviewed implementation/executable identity, rather than permitting arbitrary caller settings. Existing profile admission remains exact and readiness admission remains separate.

This is numerical refinement before held-out freezing, not an increase in permitted reference/model error. The manifest, source/tool identities, 6,804-call inventory, waveform, storage caps and child/attempt limits are unchanged. The code does not discard current samples, substitute coarse references, loosen convergence checks or reopen consumed labels.

## Verification

I inspected the existing completed full-check logs in `target/check-logs/full-hueapqut`: 929 Rust tests passed, four were intentionally ignored, and all 18 Python tests passed. The two added regressions exercise all 6,804 decks for preservation of non-option lines, exact admission and altered-profile rejection, and all three levels for observed-option acceptance and altered CHGTOL/VNTOL/TRTOL/mode rejection.

I independently verified the new profile's bytes, fields and grid invariants. I also re-read and hashed the three saved attempt-2 event raw traces and independently reconstructed each against the new first-event grid. The maximum residual was `2.4309413010741303e-7` A, agreeing with the retained grid-selection audit and below its 0.25 microampere selection target. This used only saved calibration traces; no held-out data or new simulator output was generated.

A clean-status check and whitespace check of the source/profile/development-document delta passed. The unrestricted commit-diff whitespace check reports original simulator carriage returns/trailing spaces in the newly included immutable attempt-2 stdout evidence; those bytes must remain intact and are not a code finding. I did not repeat the full suite or modify the build snapshot.

## Limits of this approval

Native convergence with these tighter settings remains unproven. The smaller charge floor is a numerical hypothesis to test, and may require more adaptive steps or hit the unchanged raw/time limits. Another refusal must be preserved without relaxing those limits. The successful saved-data grid reconstruction is not a successful new calibration or held-out accuracy result.

This record reviews the stated source commit. Packaging must bind the actual release executable and selected precision profile in the version-2 record. The next uniquely labelled attempt remains subject to current issue/source/tool/readiness/resource checks and the user's standing calibration authorization. No simulator was run in this review. Held-out references, Task 10, Docker and final-4 remain excluded.
