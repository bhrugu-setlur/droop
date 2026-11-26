# Five-cell native calibration R2 attempt 2

Outcome: **BLOCKED**, after nine native calls in 24.04 seconds. The consumed
label is `calibration-20260907-r2-2`; the clean measured commit is
`35d11b7f3505082a18bcaae9f28f867a80835252`. No candidate or accuracy result exists.
The other 755 conditions and 6,795 calls were not run. The standing user
instruction authorized this fresh attempt after an actual independent review,
version-2 binding and fresh issue/source/tool/readiness/resource checks.

The measured-origin correction passes replay for all nine saved traces.
The breakpoint rendering reduces the previous approximately 42 microampere
ramp-corner discrepancy. However, the first event still fails the unchanged
1 microampere resampling ceiling. Independent offline union-of-raw-knot
comparisons also find successive native differences of 2.71361 and 6.48366
microamperes, so grid refinement alone cannot establish convergence.
The remaining maxima occur within the switching ramp, not at its first corner.
No observed samples or numerical pass limits were changed.

All original case/proof/stream artifacts, exact summary, nine decks and nine
losslessly compressed raw traces are retained, together with the actual review,
authorization, build/input identities, fresh issue observation and offline
production-validator replay. The temporary replay test was restored; the
measured snapshot was never edited. Next: tighten numerical execution and refine
the calibration-only signature grid, then check/review a fresh build before a
new unique attempt. Held-out references, Task 10, Docker and final-4 remain unrun.
