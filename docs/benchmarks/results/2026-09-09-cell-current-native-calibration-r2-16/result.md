# Native calibration attempt 16: BLOCKED

Attempt `calibration-20260909-r2-16` used reviewed clean build
`0996d479d003c70d75b4f33159c2fe8cbea4ada6`, runner SHA-256
`ac006b04b5124ea418d2ce5fa509bf448577e30f3a9d03b83da519c76f03cc72`,
and iteration profile SHA-256
`4be593f462b212f37b246471398f87cc130972d5c6c46cb4040e1e0fe8b91bf4`.
It started 2026-09-09 18:27:10 UTC and completed 18:47:54 UTC; recorded
monotonic elapsed time is 1,243.28 seconds.

51 of 756 conditions validated, with 461 native calls launched, 460 returned
proofs and one failure. NAND2 A fall (B high, maximum slew, minimum load), event
level 1, again stopped with `Timestep too small` at physical 8.75 ns. Effective
ITL4=100 is confirmed in the retained diagnostic; CHGTOL remained 5e-23 C.
The preceding call459 and failed call460 raw Values sections are byte-identical
to attempt 15. Allowing more transient iterations did not change these traces
or this failure. The underlying step-rejection cause remains unresolved.
704 conditions were not run. No model or accuracy result exists.

All 461 native decks and raw files are retained, including the unvalidated
partial trace. Compression is lossless; proof-bound identities were checked.
The inspected CLI diagnostic contains no local absolute path or sensitive text
and is retained exactly. Summary SHA-256 is
`381e332344122dd6081fba3e7bef9a6b07590a08f20e02781306c2c3d27ab80b`.
The final SHA index seals all files except itself. This label and build are
consumed and immutable.

Next: assess an intermediate solver charge schedule between attempt 14 and
attempts 15/16, retaining every scientific pass limit. Any fresh measurement
requires its exact reviewed profile/build and unused label. Held-out, Task 10,
R3, Docker, provisioning and final-4 remain excluded.
