# Calibration attempt 9: BLOCKED

Reviewed build `364d8db867d953c6da37854dccb8dcd6b50ec29f` ran fresh label
`calibration-20260908-r2-9` under standing authority. It started 268 native
children, retained 267 parsed proofs and validated 29 conditions in 742.83 seconds.
The previously failing quiet NAND2 case passed. No library or accuracy result exists.

The NAND2 A-rise/B-high case at minimum slew/maximum load failed on the level-0
final static control (call 267). Ngspice completed the trace without stderr.
Production parser replay reproduced `output voltage spread exceeds its settling
limit`. Preparing both inputs high discharges the 166.636 fF output load. In the
current physical 5–6 ns preparation window, output falls from 2.321317 mV to
0.124626 mV: spread 2.196691 mV exceeds the unchanged 1 mV bound.

The saved trace's physical 7–8 ns spread is 0.006322 mV. All 268 saved traces
satisfy the current/voltage spread and drift limits in that later window. This
read-only audit supports a new provisional preparation/initial-state observation
window; it does not change this failed result or establish a new native proof.
The proposed uniform event-relative window [-3 ns,-2 ns] remains before the
widest measured input ramp. The native waveform, duration and numerical limits
can remain unchanged. Any correction requires a fresh exact profile, independent
review, build binding and unused label before another measurement.

All 268 raw/deck sets and 267 proofs are retained, including the last complete
raw trace that failed semantic validation. The other 726 conditions were not run.
Consumed labels, measured checkouts and prior evidence remain immutable. No
held-out, Task 10, Docker, provisioning, R3 or final-4 work occurred.
