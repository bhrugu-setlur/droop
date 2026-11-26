# Native calibration attempt 17: BLOCKED

Attempt `calibration-20260909-r2-17` used reviewed clean build
`3c67620a8f04f5424957bd3fee983c5ce362629c`, runner SHA-256
`7bddb8bfa4c2713d94f435c7c7829d5c0d0d010d79288c936b3e1e319f88c672`,
and charge-scale profile SHA-256
`9b29f1b8a6b92ddd9975434369d15b4dd0dce9fe9f234e7b1bcb59aa732cb0ff`.
It started 2026-09-09 19:05:39 UTC and completed 20:42:12 UTC. Recorded
monotonic elapsed time is 2,986.45 seconds; the longer UTC interval includes
pauses visible in the progress record.

108 of 756 conditions validated; all 981 launched native calls returned proofs.
All inverter and NAND2 conditions passed, including the input-corner condition
that stopped attempts 15/16. MUX2 event 12 (A0 rise, A1 high, S low, minimum
slew/load) then failed `jump one-sided current difference exceeds its inclusive
budget`. 647 conditions were not run. The later event-13 failure from attempt
14 was not reached. No model or accuracy result exists.

Offline replay of calls 972–980 reproduces the failure through unchanged
production parsing, validation, measurements, controls and refinement
(`focused-hcxkf8xl`, passed). All nine reference validations/measurements and
per-level controls pass. All three event traces reconstruct the same three
jumps. At the first input corner, the coarse and middle right-hand limits are
-5.420597 and -6.674848 microamps: their difference is 1.254251 microamps,
above the fixed 1 microamp limit. The corresponding jump amplitude difference
also exceeds that limit. Original raw maximum is 4.458259 microamps.

The middle/finest pair passes the existing one-sided comparison: maximum smooth
difference 0.751543 microamps, jump-limit difference 0.027410 microamps, and
jump timing difference 1.143066 fs. Its original raw maximum is 4.456271
microamps, so it correctly uses the reviewed one-sided route. These results
support investigating the coarse numerical calculation; they do not justify
loosening the pass limit or treating this condition as validated.

All decks, proof-bound raw traces and diagnostics are preserved. Compression is
lossless; the inspected CLI error is retained exactly and has no local absolute
path or sensitive text. Summary SHA-256 is
`afcbe65badcc95b2f014fc83537156e42496deb63de57ac6307dbd122b6a74bc`.
The final SHA index seals all files except itself. The label and build are
consumed and immutable.

Next: assess tighter charge accuracy only for the coarse calculation, preserving
the two finer settings and every scientific pass limit. Any fresh measurement
requires a reviewed exact build/profile and unused label. Held-out, Task 10,
R3, Docker, provisioning and final-4 remain excluded.
