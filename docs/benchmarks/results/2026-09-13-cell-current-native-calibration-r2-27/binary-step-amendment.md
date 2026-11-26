# Calibration timestep refinement with lossless native binary output

This provisional experiment uses the standing calibration-fix authority. It
requires actual independent affected contract/code review, including the new
binary deserialization boundary, a fresh version-2 binding and an unused label
before native execution. It is a numerical hypothesis, not a demonstrated fix.
No acceptance error limit, physical input, device model or resource cap changes.

Attempt 24 stopped at CLKBUF16 case index 316: its finest internal transition
spans 1.766782 fs and fails the fixed 1 fs jump-isolation rule. Attempt 25's
factor-of-two tighter finest CHGTOL caused a native convergence regression at
NAND2 case index 48. That charge change is rejected for the next experiment.
Keeping and centering the original wide raw feature also leaves a 1.423962
microamp middle/fine shape difference. No wider jump band, deleted sample,
changed classification or relaxed current limit is proposed.

## Numerical experiment

Restore attempt-24 CHGTOL [5e-22, 5e-22, 2.5e-22] C. Uniformly halve every
maximum transient timestep from [1, 0.5, 0.25] ps to [0.5, 0.25, 0.125] ps.
The `.tran` output-step parameter follows the same existing rule. Keep the
three levels, all 6,804 event/control calls, Gear, RELTOL 1e-5, ABSTOL 1e-12 A,
VNTOL [1e-6, 5e-7, 2.5e-7] V, TRTOL 1 and ITL4 100. No condition-specific step
or retry is introduced. All earlier conditions must be recomputed and validated.

Smaller maximum steps are a conventional refinement of the transient calculation,
but they do not guarantee that an already much smaller adaptive step or a sharp
internal feature changes. The wider cluster's exact native cause remains
unproven. The new attempt may fail the same rule, another numerical rule or the
unchanged resource bounds; every such result remains a failure.

## Explicit raw-format amendment

The original native recipe section 6 preserves ASCII output. This exact new
calibration profile explicitly supersedes that output encoding alone: use
`set filetype=binary` and retain the same ordered time/current/voltage vectors.
The older recipe, readiness profiles, approvals and all consumed bytes remain
unchanged; their parser continues to require ASCII. This is not an implicit
reinterpretation of an old hash-bound profile or approval.

The [ngspice 47 manual, sections 13.7 and 14.6](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
describes its compact binary output. The installed Homebrew formula pins the
release source archive SHA-256
`894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`.
Read-only inspection of that exact release's `src/frontend/rawfile.c` confirms
the unchanged text header and real sample-major native-double payload. The
pinned little-endian executable uses IEEE-754 binary64. No simulator source,
installation, model or executable is changed by this inspection.

The profile declares `native_raw_encoding: "ngspice-real-f64-le"`. The decoder
uses explicit little-endian conversion, never host-endian inference, automatic
format detection or fallback. Retain the original strict ordered header,
generator identity, real-vector names/types/count and configured sample bound.
Search at most 16 KiB for the exact header terminator. Check the complete raw-byte
cap first and the overflow-checked exact payload length before allocating sample
columns. Reject nonfinite values, repeated/backward times, truncated or trailing
data, extra plots/header fields and encoding/profile mismatches. The unchanged
trace/context checks still enforce physical coverage, observed maximum gaps,
input breakpoints/alignment, current sign and all downstream validation.

Binary output retains every double and sample with no quantization, smoothing,
resampling, interpolation or dropped vector. This reduces the storage cost of
finer calculations: text traces from attempt 24 already reach 12.2 MB, so simply
doubling their sample count could exceed 16 MiB. The new format does not promise
that every native trace will fit; the existing cap still stops an oversized run.

## Identity, evidence and verification

Profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-binary-step-provisional.json`.
SHA-256 `52461f46ed9b3d63422d7bab74ea7849218b9b0dec47a205bafea03f5e55e79e`;
4,151,352 bytes. Relative to attempt 24, only the three maximum timesteps and
explicit raw-encoding field change. It retains `discontinuous-v9`, model format
2 and every earlier mathematical selector. Unknown/altered identities, stale
reviews and readiness misuse remain refused. Attempt-25 profile semantics stay
available only under their original identity; that failed setting is not reused.

Software checks must cover all 6,804 rendered invocations: only the two `.tran`
step tokens and `filetype` differ; every emitted input waveform and other deck
line is identical to attempt 24. Test strict format refusals, bit-preserving
binary decoding, exact-profile routing and downstream maximum-step enforcement.
A developer conversion of old ASCII data can test the decoder only. It cannot
establish native binary output or convergence at the new steps, and must never
be packaged as a newly acquired reference. Preserve original evidence unchanged.

Keep the 16 MiB raw cap, one-million-sample cap, 30-second child limit, full
attempt deadlines and native storage reservation unchanged. Reviewed independent
APFS archive copies retain completed bytes regardless of encoding. Git snapshot
space and the native reservation plus 8 GiB metadata preflight remain required.
The fixed 1 fs jump band/isolation, 1 microamp current bounds, 100 fs timing bound,
1e-19 C residual-charge bound and every raw/control/energy/voltage/model gate
remain unchanged. No held-out, Task 10, R3, Docker, provisioning or final-4 work
is included. A full calibration pass would still not establish held-out accuracy.
