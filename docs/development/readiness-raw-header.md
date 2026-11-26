<!-- Purpose: Explains the corrected raw build-date interpretation and offline regression coverage. -->

# Checked readiness raw-header correction

The [third authorized attempt](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-3/result.md)
passed diagnostic validation, then exposed a raw-reader metadata bug. The
[release-47 raw writer](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/frontend/rawfile.c)
prints `Spice_Build_Date` in its command header. The manifest's
`KLU CIDER-1.b1 XSPICE` string describes compiled features, not that date.
The pinned executable emits an empty date, yielding `ngspice-47, Build `.

The reader now expects exactly that header only when both manifest and profile
hashes match the approved amended readiness pair. Other profiles retain their
previous exact header expectation. No arbitrary date, release, build string or
whitespace normalization is accepted. The manifest's native binary SHA-256 and
feature description remain unchanged; checked admission, post-call identities,
version-2 review binding and native diagnostics continue to prove the tool.
This corrects the field mapping without changing a scientific setting, source
recipe, numerical limit, original approval artifact or simulator executable.

The regression replays the third attempt's complete raw bytes, its exact deck
and source-bound context. It verifies waveform semantics and component/raw
hashes, and rejects foreign releases, nonempty dates, the feature string in the
date slot and missing trailing space. A changed profile or legacy input cannot
select the corrected mapping. The archive remains the record of a BLOCKED run;
a successful software replay does not change its verdict.

Future failures returned by the strict trace parser also retain a bounded
`.trace-failure.json` record with a controlled reason and exact invocation,
input/profile, deck and raw identities. It uses the same exclusive no-follow
writer and the invocation's reserved artifact allowance, returning the original
trace error so dispatch still stops. Native streams and raw bytes are preserved
as before. Raw-file identity/read failures before parser entry and process errors
without a returned process result remain outside this additional reason record.

Finish the relevant checks, single independent review and clean version-2 build
before another explicitly authorized attempt. Do not reuse consumed labels or
broaden this work to calibration, held-out references, Task 10, Docker or final-4.
