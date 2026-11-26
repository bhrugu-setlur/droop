# Calibration charge schedule at the fixed classification scale

Under standing user authority to fix calibration blockers, this exact provisional
profile changes only CHGTOL relative to attempt 16. A finalized clean build
requires one actual independent affected-contract/code review, fresh version-2
binding and a new calibration label before native execution.

[Attempt 14](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-14/result.md)
reached 117 validated conditions, but MUX2 raw current disagreement and a finest-
level internal feature failed the unchanged refinement/classification checks.
Its CHGTOL schedule was 1e-19/5e-20/2.5e-20 C. Attempts
[15](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-15/result.md)
and [16](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-16/result.md)
used 1,000 times tighter charge tolerances and failed at a NAND2 input corner
before reaching the MUX2 case. Increasing ITL4 from 10 to 100 in attempt 16 did
not change the preceding or failed trace's numeric Values section. It did not
resolve that failure; the exact internal step-rejection cause remains unproven.

Use the existing 1 microamp comparison budget times the fixed 1 fs classification
scale as the level-zero dimensional charge allowance, without the extra factor
of ten reserved by the previous proposal. Halve it at each refinement level:

| Level | CHGTOL (C) |
| --- | --- |
| 0 | 1e-21 |
| 1 | 5e-22 |
| 2 | 2.5e-22 |

These solver tolerances are ten times looser than attempts 15/16 and 100 times
tighter than attempt 14. This is an intermediate numerical experiment, not an
analytical guarantee on current error, a diagnosis of the failure, or a changed
scientific pass limit. The [ngspice 47 manual, section 11.1.4](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
defines CHGTOL as charge tolerance; it does not prescribe this experiment's
schedule. Native completion alone cannot establish a converged reference.
Every original raw/refinement/reconstruction/current/charge/energy/timing check
still applies and may reject these calculations.

Keep ITL4=100 with observed binding, original R2 RELTOL/ABSTOL, VNTOL/TRTOL,
Gear integration, maximum timesteps, every input/preparation waveform, window,
grid, native duration, source/tool identity and resource cap unchanged. Current
classification, comparison and model representation code are unchanged. Do not
crop data, widen jump bands, smooth traces, or alter a failure threshold.

Profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-charge-scale-provisional.json`.
SHA-256 `9b29f1b8a6b92ddd9975434369d15b4dd0dce9fe9f234e7b1bcb59aa732cb0ff`;
4,151,305 bytes. The finest JSON value uses the decimal spelling `2.49999999999999977e-22`,
which both the existing JSON parser and standard floating-point parser map to
the same f64 as `2.5e-22`. The shorter spelling rounds one ULP differently in
the existing JSON parser; no global parser or tolerance comparison is changed.
Only the three existing charge_tolerances_c values change from
the iterations profile. All 6,804 rendered calls must differ only in their CHGTOL
token, with identical emitted input proofs. Admission binds the exact profile;
modified/unknown profiles and stale review records fail. Actual observed charge,
voltage, truncation and iteration settings must match at all levels. Earlier
profiles retain their exact bytes and behavior.

The sixth READY summary remains a historical prerequisite, not a measurement
of this setup. Every calibration reference must be reacquired and validated.
All previous failed evidence stays unchanged. No accuracy claim, held-out
reference, Task 10 acceptance, R3, Docker, provisioning or final-4 is included.
