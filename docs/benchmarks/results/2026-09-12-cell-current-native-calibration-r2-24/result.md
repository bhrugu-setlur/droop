# Calibration attempt 24: BLOCKED

This provisional revision-9 attempt validated 316 of 756 conditions. One condition
is invalid and 439 were not run. All 2,853 returned native calls completed.
CLKBUF16 event 35, falling edge at minimum slew and middle load (case index 316),
failed refinement because a fast current cluster is not an isolated jump.
The preceding attempt-23 stopping condition passed in this new measurement.

Clean build: `18bbb7981d277fb513819f38620dc0e719d5304f`.
Runner SHA-256: `0621e755490c08c5e6867a107f311c6c6349e4b6c6c510722dc31bfda056acfa`.
Profile SHA-256: `df0cde7e1f28dc14f465507581a0acb32288279df4c2f8371661bdc5d1347ebb`.
Summary SHA-256: `703346eb5d4d5912a0bf9be67d113eb28e533f3012ee8754712d932831978c3c`.
Elapsed time: 12,283.427 seconds. Wrapper exit zero records publication of the
BLOCKED result, not calibration completion.

Unchanged production replay reproduces the exact failure. All nine reference
and measurement checks and all three per-level controls pass. The internal
cluster near 79.53 ps spans 0.224355 fs in the coarse trace, 0.668068 fs in the
middle trace, and 1.766782 fs in the finest trace. The finest three qualifying
intervals include the drop and an early recovery; their total span exceeds the
fixed 1 fs isolation bound. Both coarser reconstructions succeed. Original raw
pair maxima are 5.398856 and 49.928016 microamps, so merely retaining an unmatched
wide feature as raw data would not establish a converged reference. Independent
raw adaptive resampling succeeds at every level; it does not replace refinement.

The complete diagnostic retains every supply-current sample and the production
classifier's candidate intervals. It does not alter the failed measurement or
prove which internal native mechanism generated the wider finest transition.
The next numerical hypothesis is a factor-of-two tighter finest charge tolerance,
keeping the representation, all pass limits and both coarser calculations fixed.
Native completion and every condition must be checked anew after software
verification, actual independent review and fresh bound admission.

The reviewed archive procedure preserves verbatim raw traces as independent APFS
copies. Completeness is checked against the actual completed native summary and
all returned raw/deck and summary-artifact identities before sealing. Original
native evidence and prior archives remain unchanged. No held-out, Task 10, R3,
Docker, provisioning or final-4 execution occurred. No accepted model or accuracy
result exists. This label and its output prefixes must never be reused.
