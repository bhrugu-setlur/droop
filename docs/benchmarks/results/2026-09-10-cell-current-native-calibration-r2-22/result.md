# Native calibration attempt 22: BLOCKED

Attempt `calibration-20260910-r2-22` used reviewed clean build
`c3abf6e4d380ce09b83284b4b096f901a3e2e5f9`, runner SHA-256
`35c4c14ded5f567b868343532cebd546aed0928c210605b32ddd469ca5b007fb`,
and revision-7 profile SHA-256
`8729784c121f5a7ae8c5a506167cbadc9a26ca1fe6e6cac35a8e511a3a1d439c`.
It completed at 2026-09-11 01:02:02 UTC, after 10,739.11 seconds.

279 of 756 conditions validated; all 2,520 native calls returned proofs.
MUX2 event 31 (S fall, A0 low, A1 high) at minimum slew/load failed the
smooth-current difference check. One condition is invalid and 476 were not run.
No model or accuracy result exists. All earlier stopping conditions passed.

Unchanged production replay reproduces the failure (`focused-x5m56ij_`).
All nine reference validations, measurements and per-level controls pass. All
three levels retain a raw excursion near 24.3508 ps: its estimated net change
is approximately -0.9714 microamps, below the resolved-jump threshold, while
individual sampled dips exceed 1 microamp. Revision 7 correctly retains every
raw point and gives the excursion no separate timing anchor. The coarse/middle
mapped maximum is 1.280989 microamps; middle/finest is 1.281353 microamps.
The excursion timing differs by approximately 0.252 fs between the finer levels.
Original complete raw pair maxima remain 1.725832 and 63.268740 microamps.

This isolates a comparison issue for independently detected abrupt features
whose reconstructed net amplitude is below the resolved-jump threshold. The next
development hypothesis is to retain timing landmarks for uniquely matching raw
excursions without changing their samples or creating reconstructed jumps. Any
such explicit new interpretation requires unchanged error bounds, complete
regression replay, solver checks, independent final review and fresh exact
profile/build binding before measurement. This diagnostic does not upgrade this
attempt or establish that the proposed interpretation is sufficient.

All returned decks, raw traces, streams and measured reports are retained.
Compression is lossless. Summary SHA-256:
`cba42453c65416e163c07e6a830a90d48fb6ba50e7b6401bfa9c0a6c86307fea`.
The final SHA index seals every file except itself. The consumed label and build
remain immutable. Held-out acceptance, Task 10, R3, Docker, provisioning and
final-4 remain excluded.
