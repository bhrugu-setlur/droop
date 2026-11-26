# Five-cell native calibration R2 attempt 4

Outcome: **BLOCKED** after nine native children in 24.70 seconds. All nine
invocation proofs were retained, but the first condition did not validate;
755 other conditions and 6,795 calls were not run. No candidate library or
accuracy result exists. The consumed label is `calibration-20260908-r2-4` and
the clean measured commit is `8d2d68861b696d020c39a01438d5d7a4e42a7b9f`.

The exact charge-tolerance profile passed checked admission and observed-option
verification. Offline production replay passes input provenance and measurement
checks for all nine traces, then reproduces the unchanged resampling failure.
The finest trace's maximum signature-grid reconstruction error is approximately
82.3534 microamps against the 1 microamp ceiling. Independent raw-reference
comparison also fails: successive full-window maxima are 29.7976 and 32.5122
microamps. Therefore grid refinement alone cannot produce a valid reference.
The corresponding integrated absolute differences are 2.49161e-20 and
1.32109e-20 C; small integrated error does not replace the separate maximum gate.

The three observed time origins are identical. The largest disagreement occurs
at the ideal input ramp corner, where the first post-corner time intervals halve
from approximately 1.97e-19 to 9.87e-20 to 4.93e-20 seconds. Another abrupt
current transition occurs near +5.99525 ps, coincident with output voltage
crossing 1.8 V from above. Excluding the source corner would still leave
9.63/8.61 microamp mismatches and would violate the current contract.
The retained independent diagnosis distinguishes a likely representation/model
interaction from a proven compact-model discontinuity or proof that all solver
settings must fail. No concrete routine software correction was identified.

All 756 case artifacts, summary, nine proof/stream/deck sets and losslessly
compressed raw files (41,957,850 raw bytes) are preserved with actual review,
authorization, fresh issue observation, input/build identities and offline
assessments. Every raw/deck hash matches its native proof; all published
artifact hashes and gzip round trips were verified. The measured snapshot was
not edited and the temporary offline test was restored.

Next: review an explicit discontinuity-comparison contract proposal, preserving
this BLOCKED result. Do not change pass definitions under the guise of a
numerical fix, discard samples, reuse the label, or infer accuracy. Held-out
references, Task 10, Docker, source provisioning and final-4 remain excluded.
