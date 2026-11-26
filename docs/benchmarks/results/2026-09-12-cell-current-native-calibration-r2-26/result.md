# Native calibration attempt 26: BLOCKED

The fresh attempt `calibration-20260912-r2-26` completed on September 13, 2026
with 246 validated conditions, one invalid condition and 509 not run. All 2,223
started native calls returned proofs. No candidate library or accuracy claim
was produced. The wrapper returned exit 0 for its published BLOCKED summary.

Condition 247 (zero-based case 246), MUX2 event 27, rising select S with A0 low
and A1 high, middle slew and minimum load, failed the smooth-current refinement
comparison. Its nine raw references and three per-level control checks pass.
Unchanged production replay reproduces the failure: coarse/middle maximum
1.064690575126648 microamps exceeds the inclusive 1 microamp bound. The complete
raw coarse/middle and middle/fine maxima are 1.064690575126360 and
0.998021552202258 microamps respectively. The diagnostic is retained separately;
no sample, acceptance limit or measured file was changed.

This experiment restores attempt-24 charge tolerances, halves every maximum
step and records lossless native binary64 traces. The smaller steps did not
produce a complete pass: this is an earlier failure than attempt 24. Binary
encoding itself retains the native values and is not an accuracy improvement.
All prior failed results retain their meaning; converted old traces are decoder
tests only. The current representation remains revision 9.

Clean build commit: `d0bb822bc2bb0d9607d504ae0611643ee2f0cf6e`.
Runner SHA-256: `114d49d233ca10eb2abe953198f08144e8f24b298e95d888dd207e53938559d7`.
Profile SHA-256: `52461f46ed9b3d63422d7bab74ea7849218b9b0dec47a205bafea03f5e55e79e`.
Summary SHA-256: `08001b5e53f2daedf14bfdeffb73dd9f0a3dd58cc571d72c193b069ed5aa7ce4`.
The actual independent review and version-2 binding are included.

The archive preserves all 2,223 original binary raw files, their decks, every
summary artifact and returned proof, using independent APFS copies. Original
scratch evidence is untouched. Completeness is verified against the actual
completed native summary before sealing the SHA-256 inventory. No calibration
evidence was deleted. The consumed label and output prefixes must never be reused.

Software verification before this measurement passed 986 Rust tests (four
ignored), 18 Python tests, formatting and whitespace, with two test threads.
The first default-concurrency full run hit an unchanged 500 ms cleanup assertion;
it passed alone and in the complete two-thread rerun. No test limit was changed.
The failure replay passed one development check in 18.41 seconds
(`focused-qnp63lpd`); its temporary diagnostic instrumentation was restored.

Calibration remains incomplete. Held-out acceptance, Task 10, R3, Docker,
provisioning and final-4 were not run and are not authorized by this result.
