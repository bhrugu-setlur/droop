# Calibration attempt 5 — BLOCKED

The reviewed discontinuous-current route completed **nine calibration conditions**
(all nine inverter-rise slew/load combinations). It started 84 native children in
184.98 seconds and retained 83 parsed proofs. The next condition, inverter fall
at minimum slew/load, failed in its finest native event invocation. No model or
accuracy verdict exists; the remaining conditions were not accepted.

Ngspice reported “Timestep too small” at the first falling input-ramp corner,
9.99167 ns, naming `v_in_a#branch`. The requested timestep was 3.125e-25 s.
The partial raw file is retained but is not a validated reference. This is a
native numerical failure before the comparison, not a relaxed or bypassed check.

Successful revised conditions retain original full-window/resampling maxima and
original-budget booleans. Their jumps, smooth differences and total absolute
reconstruction residuals passed the reviewed revision-1 limits. This does not
claim that those traces passed the original continuous-current contract.
Detailed maxima are in `comparison-diagnosis.json`; all raw samples remain in
lossless gzip files bound to their invocation hashes.

Implementation: `826d13da45189c44b03129d9dac5458639264f73`.
Profile: `fea7d239d7b6f74a647d716311cca7194dcdab490a7e6b30b6be803cc301f677`.
Summary: `10d3eb1f9b186e9de46965d8684cb1d46bfa0a52bc516ec11b95cd39c69a720d`.
The run label and measured checkout are consumed and immutable. No held-out,
Task 10, provisioning, Docker or final-4 work occurred.
