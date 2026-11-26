# Independent final affected-contract and code review

Reviewer role: independent. Verdict: **approved**.

Reviewed implementation commit: `f89c207090169feaf27fbc0580d58450806c37e5`.
Compared with consumed parent: `d9281f275e311b9446c064ed8c79751e7a4688d2`.
Reviewed runner SHA-256: `71b8a2d703611961b016afef54206a2ac58a7ef66b64932cad7bcee3500b1444`; length 2,543,088 bytes.
Reviewed calibration profile SHA-256: `53fc943aeb22f9ea58834677ecbc23a1c89276a0ed0145877f03d4c47d226962`; length 4,151,208 bytes.
Calibration manifest SHA-256: `079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3`.

## Findings

No blocking code or affected scientific-contract findings.

The final production delta implements the previously assessed uniform provisional preparation guard. The new exact profile adds only preparation_guard_s = 1e-9; independent parsing comparison verified that removing this field reproduces the preceding profile JSON. Profile parsing checks the exact identity and guard value, and ReferenceProfile selects the new guard solely for this identity. The old profiles retain their previous grid-derived guard. Existing calibration admission, breakpoint rendering, numerical-option and representation selectors include the new exact profile without expanding arbitrary-profile admission. The code continues to require the checked calibration route and bound version-2 identities.

The deck change applies the guard only when placing the last preparation move. Move construction remains on the original 100 ps interval and ramp generation remains based on the original 10 ps ramp rule. All nonempty preparation sequences move earlier, with no measured-event timing change. Existing insufficient-room rejection remains before rendering the moves; the new synthetic regression exercises that failure. The maximum six-move preparation fits before analysis. The complete-inventory regression checks all 6,804 rendered calls, translated preparation points, preserved point count and pin/voltage sequence, positive timing, preparation deadline, unmodified later source points and every non-input-source deck line.

The code does not change control comparison windows or thresholds, raw trace comparison, event classification/reconstruction, model encoding, preparation observation windows, signal floors, solver settings, source/tool identities, duration or resource ceilings. It does not change process monitoring/cleanup, legacy approval bytes, R3 entry-point guards or acceptance execution. The documentation explicitly distinguishes retained sixth READY provenance from new timing validation and preserves attempt 13 as BLOCKED. It correctly presents 1 ns as provisional, not a guarantee of settling or an accuracy result. The fresh run must pass all existing checks and cannot use prior proofs as substitute measurements.

## Verification inspected

- Exact HEAD and clean worktree status were checked at review time.
- All 5,296 entries in selected-identities.json were independently hashed against the reviewed checkout; there were zero mismatches.
- The runner hash/length and new profile hash/length above were independently calculated.
- Complete production diff, new tests, preparation implementation, exact profile JSON difference, new preparation-guard amendment and readiness-review amendment were inspected.
- Retained full-xoa0v0pc logs show 952 Rust tests passed, four ignored, and 18 Python tests passed. The formatting and whitespace logs are empty success outputs. The complete-inventory regression passed in this full check and focused-wpdtxf08.
- The subsequent change was only the insufficient-room regression. Its retained focused-662cv138 log shows a pass; the production implementation was unchanged. A repeated full suite is unnecessary for this test-only addition.
- Release build identity and three argument-only smoke records were inspected; all smoke commands returned the intended argument rejection without native execution.

This review did not rerun native simulation, mutate reviewed source or evidence, or generate held-out references. The externally relocated shared Git metadata is not a scientific-source change; this review verified the final exact HEAD and clean source state. This actual review artifact may be packaged into the version-2 record for the identified build and profile. It approves the reviewed implementation/provisional experiment contract, not a calibration result or Task 10 acceptance.
