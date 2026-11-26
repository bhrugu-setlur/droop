# Native calibration attempt 15: BLOCKED

Attempt `calibration-20260909-r2-15` used reviewed clean build
`b8ea11bb690a22c37e6a88fcfe5ddb9d3fad67c4`, runner SHA-256
`95986681724bdb0f9b7276daf7891f615f0ebeef7254016b52cb14a40295f4a7`,
and fine-charge profile SHA-256
`f7fa111fb0e2a5c5d0cc953574c1ce06ee3e3c0c338cea4cd5376c84fb66bef3`.
It started 2026-09-09 17:38:12 UTC and completed 18:06:13 UTC; the recorded
monotonic elapsed time is 1,483.74 seconds, distinct from the UTC interval.

51 of 756 conditions validated; 461 native calls launched, 460 returned proofs,
and one failed. The next NAND2 A-fall condition (B high, maximum slew, minimum
load) failed at event level 1. Ngspice reported `Timestep too small` at physical
8.75 ns, at the measured input ramp's beginning. Its diagnostic names
`v_in_b#branch`; that name does not change which input is stimulated. Effective
CHGTOL was 5e-23 C and transient iteration limit ITL4 was 10. The partial raw
trace ends at 8.749999999999999 ns and is retained without a validated proof.
The logs do not establish whether nonlinear iteration failure or truncation
error rejection caused the step collapse. This attempt did not reach the later
MUX2 condition that blocked attempt 14. 704 conditions were not run.

All 461 decks/raw files, including the failed partial raw trace, are preserved;
raw compression is lossless and identities are checked. The inspected CLI
error contains no local absolute path or sensitive text and is retained exactly.
Summary SHA-256 is
`f86dc7a158b261291ab49a22bbff570e2d3dae5b1a00c842e009e0341e0cc128`.
The final SHA index seals all files except itself. The label and measured build
are consumed and immutable. No model or accuracy result exists.

Next: assess a bounded transient iteration-budget change while retaining all
charge/current accuracy limits. Any new calculation needs its own exact profile,
reviewed build and unused label. Held-out, Task 10, R3, Docker, provisioning and
final-4 remain excluded.
