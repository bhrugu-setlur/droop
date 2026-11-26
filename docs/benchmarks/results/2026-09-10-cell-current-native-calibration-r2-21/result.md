# Native calibration attempt 21: BLOCKED

Attempt `calibration-20260910-r2-21` used reviewed clean build
`3392ec9c7ad930873904e2094488ec74193e359f`, runner SHA-256
`00a912a6fa04ec5922f613e21d00693d63a01317a10d9be22cc6503473fbee49`,
and revision-6 profile SHA-256
`70b624bf189b2eba8ac2d2feaddaa579363c07cd7d2ae69523d29c0832c7650c`.
Completion was recorded at 2026-09-10 19:20:41 UTC; elapsed was 5,585.53 seconds.

144 of 756 conditions validated. All 1,305 native calls returned proofs;
no native process failed. MUX2 event 16 (A0 fall, A1 high, S low, minimum slew/load)
then failed the smooth-current difference gate. 611 conditions were not run.
The previous stopping condition and all remaining event-15 conditions passed.
No model or accuracy result exists.

Unchanged production offline replay reproduces the failure (`focused-5w_18c85`).
All nine reference validations, measurements and per-level controls pass. The
coarse event trace detects only the two input-corner jumps; both finer traces
also detect an internal transition near relative 123.8 ps. Revision 6 correctly
keeps the unmatched coarse/middle feature raw, where it exceeds the unchanged
1 microamp maximum. Original raw pair maxima are 1.741863 and 3.006480 microamps;
raw integrated differences are 3.00150e-19 and 1.49288e-19 C.

A second diagnostic (`focused-k2iyr1s4`) localizes the coarse transition to two
consecutive falling increments, 0.875442 and 0.866988 microamps, over a combined
0.093372 fs. Neither adjacent increment crosses the detector's 1 microamp
threshold, although their combined change does. The middle and finest traces
contain individual above-threshold steps and yield reconstructed jump amplitudes
1.360317 and 1.366382 microamps. Their complete one-sided comparison passes:
smooth maximum 0.186855 microamps, jump-limit difference 0.005069 microamps,
amplitude difference 0.006066 microamps, and time difference 1.327738 fs.

Next: test a general detector for monotone changes split across adjacent raw
steps, within the original 1 fs classification width and 1 microamp threshold.
Do not widen time/current/residual bounds or add a condition-specific exemption.
Replay all saved conditions to check for regressions, retain independent signature
checks, and obtain actual final review of an exact new profile/build before any
fresh native run. These diagnostics do not change this attempt's BLOCKED result.

All decks, raw traces and diagnostic streams are preserved; raw compression is
lossless. Summary SHA-256 is
`59836bb859d43d3f36ebe52898590fb190cb7beb4617687a9ebe1d5c5370f631`.
The final SHA index seals every file except itself. The consumed label and build
remain immutable. Held-out, Task 10, R3, Docker, provisioning and final-4 remain
excluded.
