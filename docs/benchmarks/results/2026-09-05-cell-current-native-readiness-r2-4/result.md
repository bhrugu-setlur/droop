# Fourth checked R2 readiness attempt — BLOCKED

Attempt `readiness-20260905-r2-4` ran once after the user's explicit
“Okay, proceed.” and a fresh official issue observation. Clean implementation:
`76a6557f52ee2d453aa848ba1779dd02392b4082`. The version-2 review binds the
exact amended manifest/profile and runner. The authorization permits at most
756 serial children, 30 seconds per child, 22,680 seconds total and 16 GiB
aggregate storage, stopping at the first failure without retry.

The attempt finished in **19.06 seconds**, with **nine actual children and
nine accepted invocation proofs**. It then stopped before the tenth child with
category `deck` at event 1, calibration midpoint, level 0. The runner published
its terminal BLOCKED summary and returned its protocol's exit status 0. Parent
stderr is empty. The label and both output prefixes are consumed.

The nine successful invocations cover event 0 (inverter input rise), its initial
and final static controls, and all three numerical levels. Each passed the
checked process, diagnostic, raw-reader and waveform validation path. This is
partial invocation readiness evidence; it is not READY across all 756 calls,
a convergence/model-accuracy verdict, or authorization for calibration.

Offline rendering using the unchanged implementation reproduced event 1's
specific error: `generated input transition does not continue a stable source
waveform`. Its 755 ps threshold-defined slew requires a longer full ramp than
the interval left after preparation. The implementation scheduled event
preparation only 100 ps before the measured origin, overlapping that ramp.
The complete offline inventory rendered 570 decks and rejected 186 with this
same category of transition failure. This audit launched no simulator and
changes neither the original run verdict nor its retained outputs.

The archive contains exact summary, nine invocation proof/diagnostic stream
sets, nine decks, nine losslessly compressed raw files, run authorization,
actual review/build identities, fresh issue responses and completion records.
`raw-identities.json` binds uncompressed raw bytes; `sha256.json` binds archived
files. Proof hashes, raw hashes and gzip round trips were verified. Eleven
staged source files for the unlaunched tenth invocation remain in its original
private directory and are indexed here; they are not recopied into the archive.
Original scratch files, temporary evidence links and earlier attempts are
preserved without broad cleanup.

The official issue still has the same two noncontradictory provenance replies;
they do not confirm the exact historical Liberty blob's license. No sources
were provisioned, no limits or code were changed during execution, and no retry,
Docker, calibration, held-out reference, Task 10 or final-4 run occurred.
