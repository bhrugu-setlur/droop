<!-- Purpose: Records the approved executable-path and storage correction for checked R2 readiness. -->

# R2 readiness run-input amendment

Status: **implementation approved by the user on September 4, 2026**.
The user approved the concrete path and storage amendment in this conversation.
This authorization covers software and synthetic verification; it does not
authorize any simulator run or constitute an independent implementation review.

## Observed conflict

The approved R2 recipe, section 4, fixes the native program at
`/opt/homebrew/bin/ngspice`. The checked runtime rejects executable symlinks.
Read-only inspection found that the fixed program path is a Homebrew symlink to
`/opt/homebrew/Cellar/ngspice/47/bin/ngspice`. The target is an executable regular
file, its parent components are directories rather than symlinks, and its bytes
match the approved SHA-256:

`5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511`

No native program was executed. The existing synthetic regression for rejecting
symlinked tool/deck paths also passes. An official attempt under the original route
would therefore stop at executable verification before its first native child.

## Approved executable change

For checked R2 readiness runs using the amended input pair and version-2
review, the fixed native executable path is:

`/opt/homebrew/Cellar/ngspice/47/bin/ngspice`

Use that same fixed path in driver selection, checked execution and published
executable evidence. Keep the pinned executable digest, version, build, five
argument tokens, source recipe, numerical limits and all process/evidence
safeguards. Keep rejecting symlinked executable
files; do not introduce PATH lookup, arbitrary executable selection, automatic
symlink following or installation changes. Legacy review records retain their
existing path semantics and original bytes. R3 G/H entry points stay guarded.

Preserve the original R2 specification and approval bytes and hashes. This
explicit amendment supplements them for the new independently reviewed
implementation; it does not claim the old approval already covered the new
path. The version-2 record still binds the finalized implementation commit and
exact readiness executable. No additional model-selection or consensus loop is
introduced.

## Raw-output size conflict and approved storage limits

The current profile simulates 18 ns from zero, with maximum timesteps of 1 ps,
0.5 ps and 0.25 ps. Even at those largest steps it needs at least 18,001,
36,001 and 72,001 samples respectively. The inverter writes four real vectors
as ASCII with `rawfileprec=17`. The release-47
[raw writer](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/frontend/rawfile.c)
uses scientific notation for each real value. At the requested precision,
four values alone occupy at least 92 bytes per sample. The resulting numeric
text lower bounds are 1,656,092, 3,312,092 and 6,624,092 bytes, excluding indices,
spacing and headers. All exceed the frozen 1,048,576-byte raw limit. These are
source/configuration calculations, not simulated or measured waveform results.

New readiness-only input snapshot:

| Setting | Original | Amended |
| --- | ---: | ---: |
| Readiness raw bytes per child | 1 MiB | 16 MiB |
| Reference-profile raw parser limit | 1 MiB | 16 MiB |
| Total readiness attempt bytes | 1 GiB | 16 GiB |

The largest six-vector format at 72,001 samples is roughly 12 MiB including
numeric formatting and row indices, before headers. The per-child allowance adds
headroom for extra adaptive samples; it does not guarantee that every case will
fit. Overflow must still stop the attempt without retry. Keep the one-million
sample ceiling, all timeouts, all numerical settings and the 756-call cap.

The implementation conservatively reserves **21 MiB per invocation** before
staging or launching: 16 MiB raw, two 1 MiB streams, a 1 MiB deck, a 1 MiB
portable artifact, and 1 MiB of retained private HOME/TMP output. Across 756
calls this is 15.50390625 GiB. It additionally reserves the existing 64 MiB
staging ceiling for one serial source tree, 8 MiB for the bounded terminal
summary and 256 bytes for the owned-attempt marker, all within 16 GiB.
The temporary-file allowance uses the approved aggregate headroom; it changes
no manifest field or numerical setting.

Reservations are conservative upper bounds, not measured disk usage. Raw,
deck, artifact, stream and private-output allowances remain charged after each
call, including failures. Only the staged-source allowance is released, after
the existing exact owned-cleanup proof succeeds. An identity, artifact or
cleanup failure retains staging's reservation and stops dispatch. Summary space
is reserved before consuming a label so resource failure can still publish its
bounded BLOCKED record. Portable amended summaries include
`storage_reserved_byte_upper_bound`, including the terminal-summary allowance.

The amended process monitor bounds private HOME/TMP output jointly to 1 MiB,
1,024 entries and depth 16. It rejects links, special files and unexpected
run-directory outputs without deleting them. Raw and temporary output checks
are polling limits, not filesystem quotas: a child can overshoot between
observations, at which point containment stops it without retry. The
source staging, raw, stream, artifact and summary caps remain independently
enforced at their existing boundaries.

The checked driver retains each returned process result's exact stdout and
stderr in the owned attempt before checking exit status or interpreting
its diagnostics. Canonical invocation paths end in `.stdout.txt` and
`.stderr.txt`; both use the existing exclusive, no-follow evidence writer
and 1 MiB stream caps. The amended route charges the prepaid stream allowances;
the legacy route reserves actual stream bytes. A diagnostic rejection also
writes `.diagnostic-failure.json`, using the invocation's artifact allowance,
with its key, input/profile identities, stream hashes and lengths, and a bounded
reason identifying output parsing or effective-settings binding. Reasons never
echo rejected native text. Raw streams remain private unless separately checked
for portable publication. Process-launch or monitoring errors that return no
process result cannot use this retention path. Validation criteria, failure
classification and stop-without-retry behavior are unchanged.

The new snapshots preserve the original R2 files byte for byte and change only
the storage fields above and the profile's binding to the new manifest:

- `fixtures/cell-current/input-manifest-r2-readiness.json`:
  `3305537660fca7c84cbfbb3ad9e040891ebc27393614b5139f3e8f5b8d3579e4`
- `fixtures/cell-current/reference-profile-r2-readiness-provisional.json`:
  `a17b332cf764b6509a078864217671d1d3c55c15b5fcf4842fe52f6198c445da`

Calibration and acceptance budgets remain unchanged and their commands remain
unavailable. Checked readiness admission permits this exact new pair only with
version-2 review; legacy records continue to bind the old pair. Scientific
windows, timesteps, tolerances, precision, case inventory and claim limits are
unchanged.

## Verification and remaining measurement boundary

Use synthetic files and fake processes to verify that the new fixed path is
selected and accurately reported only for the amended route, while unexpected
paths, symlinks and changed binary bytes remain rejected. Run the focused checks
and test exact new input bindings, old-pair preservation, per-child and aggregate
storage exhaustion, partial results and cleanup accounting. Run one full handoff
check. Finish the independent readiness review and identify
the clean reviewed build before seeking native-run authorization. The
`tools/review-record` defaults now select this new pair; explicit old input
paths still package their exact legacy identities without modifying them.
