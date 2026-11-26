# Five-cell native calibration R2 attempt 3

Outcome: **BLOCKED**, after one native child in 7.61 seconds; no parsed native
proof was produced. The consumed label is `calibration-20260908-r2-3` and the
clean measured commit is `a6253437a0ed951586515b109f7e88ba9e4b6382`.
The process failed during the first inverter event, reporting a timestep too
small at about 9.99167 ns (the beginning of its input ramp), with the attempted
step 1.25e-24 s. No other child was launched and no model or accuracy result
exists. The partial raw trace is retained for diagnosis, not validated reference
evidence. This attempt used the exact reviewed precision profile and unchanged
numerical pass limits; the tighter calculation settings did not converge.

The standing user instruction authorized this fresh attempt after actual
independent review, version-2 packaging and fresh issue/source/tool/readiness
checks. All 756 case artifacts, exact summary and retained diagnostic streams
are preserved with the one deck and losslessly compressed partial raw file,
actual review, authorization, build/input identities and grid-selection record.
Temporary evidence-write files remain in the original owned scratch directory;
they are not treated as published proof artifacts. No consumed snapshot or
previous archive was modified. Next: use a less aggressive numerical-execution
refinement, preserving pass limits, then review a new clean build and use a
fresh label. Held-out references, Task 10, Docker and final-4 remain excluded.
