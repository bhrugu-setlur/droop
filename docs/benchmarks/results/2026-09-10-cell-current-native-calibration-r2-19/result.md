# Native calibration attempt 19: BLOCKED

Attempt `calibration-20260910-r2-19` used reviewed clean build
`0d386cfb3a09c07ba454406da807cee899348da1`, runner SHA-256
`f905301d58be7c2bc4a88aad8869df7a18772077b5bd7c19ef0710612f907fba`,
and revision-4 profile SHA-256
`0248aead6e10243fa352edd6c627d55adb4a892e6ce42c1374c94967650955d2`.
It started 2026-09-10 00:13:07 UTC and completed 02:10:08 UTC. Recorded
monotonic elapsed time is 3,874.66 seconds. The longer UTC interval includes
system sleep confirmed by the read-only host sleep log.

126 of 756 conditions validated. All 1,143 launched native calls returned proofs;
no native process failed. The stopping conditions from attempts 13, 14, 17 and 18
passed. MUX2 event 14 (A0 fall, A1 low, S low, minimum slew/load) then failed
`fast current excursion has no resolved jump`. 629 conditions were not run.
No model or accuracy result exists.

Unchanged production offline replay reproduces this failure (`focused-s5bo7535`).
All nine reference validations and measurements and all per-level controls pass.
Only the coarse reconstruction fails: a candidate near relative 9.432722 ps has
estimated net amplitude 0.705205 microamps, below the fixed 1 microamp resolved-jump
threshold. Neither finer trace detects a candidate there. Each finer trace
reconstructs three other jumps, including the internal transition near 110.035 ps.
Original raw pair maxima are 2.009722 and 1.983973 microamps at that later transition,
so passing raw comparisons cannot be asserted.

Diagnostic adaptive resampling of each complete raw curve meets the existing
1 microamp bound with 4,171/4,169/4,169 points. This demonstrates a representable
raw excursion; it does not establish reference convergence or change this result.
Next: assess an explicit revision that retains unresolved excursions as complete
raw smooth data, still subject to every comparison and resampling limit, rather
than forcing them into a jump. Earlier profile semantics remain unchanged; any
new measurement needs actual independent review and a fresh exact build/profile.

All decks, raw traces and diagnostics are preserved with lossless compression.
Summary SHA-256 is
`c3dc2969df41b8f8f2d7e4462cfdc15049c99e18d5147cc6ecdd3176820b826e`.
The final SHA index seals every file except itself. The label and build are
consumed and immutable. Held-out, Task 10, R3, Docker, provisioning and final-4
remain excluded.
