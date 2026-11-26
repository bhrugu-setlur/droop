# Native calibration attempt 18: BLOCKED

Attempt `calibration-20260909-r2-18` used reviewed clean build
`96c5420bb96d1cb815250855a03ebd06fd280c9f`, runner SHA-256
`f0160cfe420c04c9c0ef9eef5b0238c1d761e6d1f5bac1c33b759c30300f4901`,
and coarse-charge profile SHA-256
`2b6d50d1d0511764f0f333c4a9b83339b04535d4c33b8e6b1c2ae33a7e592c80`.
It started 2026-09-09 21:00:02 UTC and completed 23:32:06 UTC. Recorded
monotonic elapsed time is 3,173.98 seconds; UTC includes intervening pauses.

109 of 756 conditions validated; all 990 launched native calls returned proofs.
The previous failure passed. MUX2 event 12 (A0 rise, A1 high, S low, minimum
slew, middle load) failed the one-sided current-limit comparison. 646 conditions
were not run. No native process failed; no model or accuracy result exists.

Unchanged production offline replay reproduces the failure (`focused-hunn1omp`).
All nine reference validations, measurements and per-level controls pass. All
three event reconstructions pass. The coarse/middle raw maximum is 0.157644
microamps and uses the raw route. The middle/finest raw maximum is 1.900128
microamps; their reconstructed first right-hand limits differ by 1.011628
microamps, above the unchanged 1 microamp ceiling.

The sample-derived reconstruction centers differ by 0.165910 fs on a curved
recovery. Diagnostic evaluation of the unchanged extrapolation stencil at the
prescribed input corner gives a first-limit difference of 0.000390 microamps.
Raw maximum outside diagnostic fixed half-femtosecond corner bands is 0.165709
microamps. These diagnostic exclusions are not an acceptance test or a passing
result. They motivate an explicitly versioned source-corner anchoring correction;
the inferred numerical limits are not proof of instantaneous device current.

All decks, raw traces and diagnostics are preserved with lossless compression.
Summary SHA-256 is
`45dc9d384c8f210d3f2afbc81012b91b705ba9ca2f238004ae25463899b933e4`.
The final SHA index seals every file except itself. The label and build are
consumed and immutable. Any correction needs software verification, an actual
independent contract review and a fresh bound build/profile/label. Held-out,
Task 10, R3, Docker, provisioning and final-4 remain excluded.
