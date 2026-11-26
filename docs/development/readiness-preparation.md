# Readiness preparation timing correction

The [fourth attempt](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-4/result.md)
accepted nine invocation proofs, then stopped before launching event 1 because
its preparation ramp overlapped the measured falling input ramp. Offline
rendering of the unchanged implementation found the same problem in 186 of
756 readiness decks.

Preparation now finishes one configured settling interval before the analysis
window begins for both measured events and static controls. The former measured
event path placed preparation one interval before the event origin, which can
fall inside a long measured ramp and after the preparation-settling window.
The correction keeps the preparation sequence and ordering, measured ramp's
center and library-defined slew, observation windows, physical settings and
numerical limits unchanged. The existing checks still reject a profile that
cannot fit the preparation sequence. No source/profile/approval bytes change.

Regression coverage renders all 756 readiness invocations for both original
and amended input/profile pairs. Every preparation transition finishes before
the observation window; only the declared measured ramp may change during
observation, with its exact original center and duration. Static controls have
no measured transition. The nine decks actually executed in attempt four remain
byte-identical. Tests run offline and do not create new simulator evidence.

The original attempt remains BLOCKED. A new reviewed clean build and separate
explicit authorization are required for any further attempt; consumed labels
and outputs must not be reused. Calibration and held-out acceptance remain
separate work with their own prerequisites.
