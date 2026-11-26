# Native calibration attempt 20: BLOCKED

Attempt `calibration-20260910-r2-20` used reviewed clean build
`7bb9abbc2d51a263cbe0774766e359b4e5555c5d`, runner SHA-256
`53face10c35da50173f94ce6dc5b80b0fcb06dbfb93c7cb1c17f1198d9f40bae`,
and revision-5 profile SHA-256
`469246cc6c27c9f0fd7e889d95b57aae90b1490f7ad9dfd6d90c888123d74083`.
Completion was recorded at 2026-09-10 12:27:09 UTC; recorded monotonic elapsed
is 3,947.62 seconds. UTC span and monotonic duration are distinct observations.

136 of 756 conditions validated. All 1,233 launched native calls returned proofs;
no native process failed. MUX2 event 15 (A0 fall, A1 low, S high, minimum slew,
middle load) then failed `current jump topology differs`; 619 conditions were
not run. The stopping condition from attempt 19 passed. No model or accuracy
result exists.

Unchanged production offline replay reproduces the failure (`focused-ukfkn6nr`).
All nine reference validations, measurements and per-level controls pass.
Coarse/middle raw current maximum is 0.804543 microamps and passes. Middle/finest
raw maximum is 1.554765 microamps and fails, requiring the one-sided comparison.
The middle trace detects one jump; coarse and finest detect two. The extra
feature near -0.1225 ps has reconstructed amplitudes 1.002943 and 1.001831
microamps, close to the unchanged 1 microamp classifier threshold. The common
source-corner jump is near 8.333333 ps. Raw pair integrated differences are
3.78924e-20 and 6.61918e-20 C.

A separate diagnostic reconstructs only mutually matched jumps while leaving
unmatched features as full raw data. Its middle/finest smooth maximum is
0.868085 microamps, with matched one-sided difference 0.007826 microamps.
This diagnostic motivates an explicit pair-comparison amendment; it does not
change the original result or establish a reviewed calibration pass. Such a
route must report unperformed unmatched jump-amplitude/timing checks honestly,
retain independent signature checks, and pass the actual independent boundary
review with a fresh exact profile/build before new measurement.

Every returned deck, raw trace and diagnostic is retained with lossless raw
compression. Summary SHA-256 is
`3b44c77eca824acc6b60cac7d7cb70a173f4894aef94c8126b42cad4dc7cb641`.
The final SHA index seals every file except itself. The consumed label and clean
build remain immutable. Held-out, Task 10, R3, Docker, provisioning and final-4
remain excluded.
