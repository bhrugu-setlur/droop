# Checked R2 native readiness: BLOCKED at the raw header

Date: September 5, 2026. Consumed label: `readiness-20260905-r2-3`.
Implementation: `c4b30491b3d784463b7c4a9593c7c33eb50d0333`.

The user explicitly authorized one third bounded readiness attempt. The runner
launched **one actual ngspice call and accepted zero invocation proofs**, stopping
at waveform validation in 2.48 seconds with no retry. The terminal summary is
BLOCKED, failure category `trace`, and no code-identity failure. Exit 0 denotes
successful publication of that terminal record, not readiness success.

The corrected native diagnostic checks passed before the raw reader was called.
Native stdout is identical to the second attempt's 3,200-byte stream; native
stderr is empty. Its original bytes and hashes remain retained. The next failure
was reproduced offline against this exact deck, diagnostic, input/profile pair
and complete raw file: the reader rejected the command header. It expected
`ngspice-47, Build KLU CIDER-1.b1 XSPICE`, but the file contains
`ngspice-47, Build `, including the final space.

The ngspice release-47 [raw writer](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/frontend/rawfile.c)
uses the build-date value for this header field. The implementation incorrectly
used the manifest's feature-description value instead. The pinned executable's
raw build date is empty. This is a software metadata interpretation error; no
simulator identity, model input or numerical limit changed during this run.

The original raw file is retained byte for byte as `trace.raw.txt`, plain ASCII
for deterministic offline replay without a decompression dependency. It contains
1,933,419 bytes, 18,014 point indices and four vectors. SHA-256:
`98c308ef53ba410778f9faca6de3794a93c24f4e0206dd7797b208e8054b0eed`.
The exact deck, terminal summary, native streams, authorization, review, issue
observation, runner completion and staged-source index are retained alongside it.
The fresh issue observation returned the same two non-contradictory maintainer
replies; no exact historical Liberty-blob license confirmation is claimed.

The raw/deck replay diagnoses this software failure; it is not a native retry or
retroactive acceptance of the run. The original measured checkout and its eleven
staged source files remain unchanged. The label and both output prefixes are
permanently consumed. No calibration, held-out references, Task 10, Docker or
final-4 ran. Native readiness remains **BLOCKED**; accuracy is **not evaluated**.

Next software action: correct only the exact amended pair's raw command-header
expectation, preserving legacy behavior and all binary/input/source/numerical
checks; verify the complete saved waveform and rejection cases offline. Retain
a specific error reason and exact raw/deck identities for future trace-parser
failures. A later run requires a new reviewed build and separate authorization.
