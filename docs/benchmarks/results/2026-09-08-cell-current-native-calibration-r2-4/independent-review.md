# Independent calibration charge-tolerance review

Date: September 8, 2026
Reviewer: independent code-review agent, separate from the implementing/building agent
Reviewed commit: `8d2d68861b696d020c39a01438d5d7a4e42a7b9f`
Comparison base: `a6253437a0ed951586515b109f7e88ba9e4b6382`
Verdict: **approved** for this exact software delta and the documented charge-tolerance calibration amendment. No blocking correctness or scientific-contract findings were identified.

## Scope and findings

I inspected the complete new source, profile and development-document delta from the previously reviewed precision build, the current applicable guidance and the calibration-charge-tolerance amendment. The prior admission, renderer, strict diagnostic, time-axis, numerical-validation and evidence-publication reviews remain the baseline. The new snapshot is clean. Attempt 3 remains a consumed failed execution with no parsed native proof or model; its partial raw output is not used as a validated reference.

The production change adds one exact profile identity and its level-indexed execution constants. The prior precision profile retains exactly its earlier constants. Unknown profile identities still return no precision settings and fail native calibration admission; the manifest binding remains mandatory. The new profile also selects the existing corner-guard rendering. The renderer and strict observed-option validation are unchanged, so the selected CHGTOL/VNTOL/TRTOL values still must match retained charge-based option output before settings evidence can be issued.

The new constants are CHGTOL 1e-19, 5e-20 and 2.5e-20 C; VNTOL 1e-6, 5e-7 and 2.5e-7 V; TRTOL 1 for every level. The three maximum timesteps remain 1, 0.5 and 0.25 ps. The charge allowance arithmetic agrees with the documented 1 microampere reference budget times maximum timestep divided by ten. This dimensional choice is a solver-configuration heuristic, not a bound on the resulting waveform error.

I independently hashed and compared the new profile. Its identity is `e764c2d3388b1b18aeeba87e079a504c4759e283fcff1f29ce52c66c8ff88b03`, length 4,151,140 bytes, below the existing 4 MiB limit. Only RELTOL and ABSTOL differ from the precision profile: respectively 1e-6/5e-7/2.5e-7 and 1e-12/5e-13/2.5e-13 A. All grids, pass budgets, windows and other profile fields are identical. Each refinement level still halves the timestep and tightens calculation tolerances. Changing provisional calculation settings before held-out freezing does not relax the unchanged reference/model pass limits.

There are no changes to physical stimulus, source/tool identities, canonical inventory, resource caps, first-failure stopping, immutable labels, READY prerequisites or version-2 review binding. No failed evidence is recast as a successful reference.

## Verification and limitations

I inspected the completed full-check logs in `target/check-logs/full-_rkrt94q`: 930 Rust tests passed, four were intentionally ignored, and all 18 Python tests passed. The shared regressions cover both precision and charge profiles for exact admission, altered-profile rejection, all 6,804 non-option deck comparisons, emitted per-level constants, and observed-option acceptance/rejection including incorrect truncation mode. I independently ran the exact profile comparisons, clean-status check and source/profile/development-document whitespace check; all passed. I did not duplicate the full suite or change any implementation/evidence file.

Native completion and convergence remain unproven. The revised solver settings may still encounter timestep failure or exceed the unchanged reference, resampling, raw-size or time limits. Those results must remain refusals; this review does not predict success or establish accuracy. Packaging must bind the actual release executable, this source commit and the selected charge profile in the version-2 record. A fresh uniquely labelled attempt remains subject to current issue/source/tool/readiness/resource checks and the user's standing calibration authorization. No simulator was run during this review. Held-out references, Task 10, Docker, source provisioning and final-4 remain outside this amendment.
