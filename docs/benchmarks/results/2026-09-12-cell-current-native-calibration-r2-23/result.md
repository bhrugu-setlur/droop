# Calibration attempt 23: BLOCKED

This provisional revision-8 calibration attempt validated 308 of 756 conditions.
One condition is invalid and 447 were not run. All 2,781 returned native calls
completed successfully. The failure is CLKBUF16 event 34, rising edge, minimum
slew and maximum load (case index 308): the jump one-sided current difference
exceeds its inclusive budget. All MUX2 conditions passed in this attempt.

Clean build: `fbf53f390d4b2e5690fbc03695c558ba35b3559d`.
Runner SHA-256: `fd5ff07e7f7a54cbfb6c7dcfd01005c4474c08908389976c606f1a07df23e012`.
Profile SHA-256: `c358e4ed7cc306ca6f94d1dff5617c07a025e5b95fc4a1bbc71f87e0fe50afdd`.
Summary SHA-256: `5458f2e12b9dad74f5b804852dde359adf96bd1f1834dbab80d3620ba5975179`.
Elapsed time: 11,196.647 seconds. Wrapper exit zero records successful publication
of this BLOCKED result, not a passing calibration.

The unchanged offline production replay in `diagnostic/production-replay.json`
reproduces the exact failure. All nine reference and measurement checks and all
three per-level controls pass. The coarse/mid raw maximum is 0.866464 microamps;
the mid/fine raw maximum is 1.105437 microamps. All three reconstructions succeed.
The internal jump near 9.2485 ps has mid/fine right-hand estimates differing by
about 1.013679 microamps, exceeding the unchanged 1 microamp bound. Its fixed
center-relative near probe samples numerical recovery from the abrupt dip.
This diagnosis does not change the measured result or establish a fix.

The reviewed archive procedure retains verbatim raw traces as independently
verified APFS copies. Before sealing, the actual completed native summary,
every returned raw/deck proof, and every summary artifact must match. Historical
archives and consumed native outputs remain unchanged. No held-out, Task 10,
R3, Docker, provisioning or final-4 execution occurred. No accuracy result or
accepted model exists. Next: investigate a general estimation correction,
replay all saved conditions, run regression checks and obtain the required
independent review before a new uniquely labeled calibration attempt.
