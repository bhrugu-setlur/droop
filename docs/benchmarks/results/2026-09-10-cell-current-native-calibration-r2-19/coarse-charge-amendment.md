# Calibration coarse charge refinement

Standing user authority covers this provisional numerical fix. Before native use,
the finalized clean build requires one actual independent affected-contract/code
review, a fresh version-2 binding and an unused calibration label.

[Attempt 17](../benchmarks/results/2026-09-09-cell-current-native-calibration-r2-17/result.md)
validated 108 conditions, including all inverter/NAND2 cases. MUX2 event 12,
minimum slew/load, then failed the coarse/middle first-jump comparison: its
right-hand current limits differ by 1.254251 microamps, above the unchanged
1 microamp ceiling. The middle/finest one-sided comparison passes (0.751543
microamps smooth maximum and 0.027410 microamps jump-limit difference). All
three reconstructions, reference validations, measurements and per-level
controls pass. This isolates the observed disagreement to the coarse pair;
it does not prove which internal solver mechanism causes it.

Change only level-zero CHGTOL from 1e-21 to 5e-22 C, matching the preceding
middle-level charge allowance. Keep level-one CHGTOL 5e-22 and level-two CHGTOL
2.5e-22 C. Both finer deck calculations remain byte-identical. Maximum timestep
still refines through 1/0.5/0.25 ps, and VNTOL through 1e-6/5e-7/2.5e-7 V.
This requests better coarse charge accuracy without returning the finest
calculation to the tighter schedule that failed at the NAND2 input corner.

The [ngspice 47 manual, section 11.1.4](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
defines CHGTOL as charge tolerance. The factor-of-two change is a provisional
numerical hypothesis informed by the passing finer pair, not a guarantee of
current agreement or a relaxation of its limit. Equal coarse/middle CHGTOL does
not remove timestep/voltage refinement or either required comparison. Every
reference, control, reconstruction and error check must still pass anew. The
later event-13 condition remains untested with this schedule.

Keep original R2 RELTOL/ABSTOL, ITL4=100 with observed binding, TRTOL, Gear,
all windows/grids/input/preparation waveforms, native duration, source/tool
identities, resource caps, classification, representation and scientific pass
limits unchanged. No trace is cropped or smoothed and no jump band is widened.

Profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-coarse-charge-provisional.json`.
SHA-256 `2b6d50d1d0511764f0f333c4a9b83339b04535d4c33b8e6b1c2ae33a7e592c80`;
4,151,305 bytes. Only the first charge_tolerances_c array value changes from the
charge-scale profile. The finest decimal spelling and its exact f64 value are
preserved. The full 6,804-call regression requires exactly 2,268 coarse decks
to differ only in their CHGTOL token; the other 4,536 decks and all emitted input
proofs remain identical. Matching observed settings are required at every level.
Unknown/changed profiles, stale reviews and readiness misuse fail. Earlier
profile bytes and semantics remain unchanged.

The sixth READY summary remains a historical prerequisite. A fresh calibration
must validate this setup; previous failed evidence stays failed and immutable.
No model accuracy claim, held-out reference, Task 10, R3, Docker, provisioning
or final-4 is included.
