# Calibration attempt 25: BLOCKED

The finest-charge experiment validated 48 of 756 conditions. One condition is
invalid and 707 were not run. Of 435 native child starts, 434 returned accepted
invocation proofs; the finest event calculation at case index 48 failed.
This is a regression in NAND2 event 5, falling input A with B held high, at middle
slew and minimum load. It previously completed at the original charge tolerance.

The retained native diagnostic reports a transient timestep-too-small failure
at 9.37083 ns, near the prescribed input-ramp start, with timestep 3.125e-25 s
and node v_in_b#branch. No raw trace was produced by this failed call. The exact
stderr and deck are preserved; no additional numerical cause is inferred.
The tighter setting does not establish a fix for attempt 24's wide cluster and
will not be carried into the next experiment. No condition or limit is bypassed.

Clean build: `4b0ed3eff143bf1aa287ca0ff88c96e5e48f082b`.
Runner SHA-256: `c6c143adae7cc93f0e185cb8b670f6d1201a1b058c0bf7d091a52cf99b6f3837`.
Profile SHA-256: `5212ab4387e328a36cc34bac172b65b5e9e8d10d2563c8ffe5db0b0fdeb0109b`.
Summary SHA-256: `4d022ad0f91ff099bcb17f85ec7a6d2f313c98e57c3196fa0a2bb6a57afb3ff1`.
Elapsed time: 1,810.732 seconds. Wrapper exit zero records publication of the
BLOCKED result, not calibration completion.

The archive preserves all 435 native decks, 434 returned raw traces, every
summary artifact and the actual review/authorization records. Independent APFS
copies retain the original evidence. Completeness is checked against the actual
completed native summary before sealing. No held-out, Task 10, R3, Docker,
provisioning or final-4 execution occurred. No accepted model or accuracy result
exists. This label and its output prefixes must never be reused.
