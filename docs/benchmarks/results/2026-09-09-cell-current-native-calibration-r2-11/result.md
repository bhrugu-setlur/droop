# Native calibration attempt 11: BLOCKED

Attempt `calibration-20260909-r2-11` used clean independently reviewed build
`59a830fc90fa2b390e77cf0deba2b73d6feba0a0`, runner SHA-256
`d4736100e98dcb35de3fc2b4b2587c4c1957694eb9620483ccc390bb77045d47`,
and unchanged prepared profile SHA-256
`c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff`.
It completed at 2026-09-09 05:40:30 UTC; the operator runner recorded 1,604.76
seconds of monotonic elapsed time. Original start/completion records are retained.

The coordinator validated 76 of 756 conditions, launched 685 native children
and retained 684 returned proofs. Call 0684 (event 8, middle slew and middle
load, event level 0) stopped in the process layer before writing its raw trace.
The new private terminal diagnostic retained the exact primary error:
`private temporary output metadata: No such file or directory (os error 2)`.
This capture contains no sensitive text or local absolute path and was inspected
before copying it verbatim into this archive. Its independent hash/size record
also binds the original private capture.

Code inspection shows the private-output monitor enumerates child files and
then reads their metadata. It currently treats a descendant disappearing in
between as terminal. That temporary-file lifecycle race explains the observed
ENOENT without requiring a numerical change, although the discarded path was
not identified. Both private root directories remained present at inspection.
The exact failed deck previously completed and returned a proof as call 0684
of attempt 10. This is diagnostic context, not a replacement for this failed call.

Secondary diagnostics state that stdout and stderr pipes remained open after
process-group cleanup. The error cleanup stops its reader threads immediately;
these messages do not by themselves establish a surviving process. Preserve
them as reported and keep process ownership, termination and pipe checks intact.

The archive retains every bound artifact, all 685 decks, all 684 available raw
traces as lossless deterministic gzip, actual code review and operator records,
issue/source/readiness observations, relevant contracts and the inspected local
terminal diagnostic. Summary SHA-256:
`a1e97a426c0363e0501ac40bf1db717f7ca7268cd0232b8797c524e620b7f16f`.
`raw-identities.json` binds original and compressed raw bytes; `sha256.json`
seals every archived file except itself.

Next: tolerate only vanished private descendants during read-only output
polling, retain strict missing-root/unsafe-file/error/size checks, verify with
synthetic files and fake processes, and review a fresh exact build before a new
calibration attempt. No simulator setting, source, numerical limit, profile,
cleanup or retry rule needs changing for this monitor correction. No model or
accuracy result exists. No held-out reference, Task 10 acceptance, R3, Docker,
source provisioning or final-4 work was performed.
