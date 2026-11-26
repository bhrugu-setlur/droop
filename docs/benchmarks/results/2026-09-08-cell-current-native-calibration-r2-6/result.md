# Calibration attempt 6 — BLOCKED

The original-R2-tolerance build completed nine native children in 24.63 seconds
and retained all nine parsed proofs. No condition became a validated reference:
revision-1 jump classification rejected the first condition. No model or accuracy
verdict exists, and the remaining 755 conditions were not run.

Offline production replay passes input/measurement/control validation but returns
`fast current cluster is not an isolated jump`. The first internal transition's
candidate group spans about 10.08–10.72 fs across the three levels, above the
fixed 1 fs group bound. Inspection shows that the magnitude/duration rule groups
the abrupt transition together with steep smooth recovery segments. Those raw
samples remain present; they have not been ignored or promoted to passing evidence.

This result motivates distinguishing a jump from the continuation of its nearby
slope. Such a classifier change requires a separate exact revision/profile and
review before another native attempt. All numerical limits remain fixed; this
attempt retains its revision-1 failure regardless of later development replay.

Implementation: `0657880e385176dd73e4654c75d530ec388e114f`.
Profile: `ddf3c44fe0ff22c07bac892ceb89fd6c5038873de352c7ee1e53c2e568bb0d72`.
Summary: `ec93e39d0b8e35301c7a4c9a8791b0aa12545a288dda3d168ba37c8d8b0eddbf`.
The label and measured checkout are consumed and immutable. No held-out, Task 10,
provisioning, Docker or final-4 work occurred.
