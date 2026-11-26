# Calibration attempt 7: BLOCKED

The reviewed build `839f03a745b2f16c533d667463d04e07c21369e6` ran
`calibration-20260908-r2-7` under standing calibration authority. It started
100 serial native children and retained 99 parsed proofs in 215.77 seconds.
Eleven conditions validated. The twelfth (inverter fall, minimum slew, maximum
load, level 0) failed trace validation; remaining conditions were not run.
No candidate library or accuracy result exists.

Ngspice completed the failing raw trace through 18 ns without a stderr diagnostic.
Offline replay through the production parser reproduced `supply current spread
exceeds its settling limit`. In the final-state check at physical 14–15 ns
(event-relative +4–5 ns), current spread is 5.70490 microamps and voltage spread
about 20.6 mV, exceeding the unchanged 1 microamp / 1 mV stability limits.
The output is still charging its maximum 181.284 fF load. The retained final
nanosecond (+7–8 ns) instead has current spread about 0.05644 microamps and voltage
spread about 0.1994 mV. These are diagnostics, not a relabeling of this result.

The revision-2 comparison cleared the previous classification failure and the
previous inverter-fall native failure. All first eleven conditions passed its
checks. This establishes neither full calibration nor held-out accuracy.
The next development correction is to sample final-state stability in the last
nanosecond of the existing analysis window, preserving the stability limits and
native stimulus/duration. It needs a fresh exact profile, reviewed build and label.

All 100 native raw files are retained losslessly. The last file did not produce a
validated proof; it must not be treated as a reference. Existing evidence, labels
and measured checkouts remain immutable. No held-out, Task 10, Docker, source
provisioning, R3 or final-4 work occurred.
