<!-- Purpose: Preserves the complete pre-cleanup Droop guide as historical reference. -->

# Historical project guide — archived September 4, 2026

This is a snapshot, including any local uncommitted notes. Its workflow, review, approval, and mandatory-reading instructions are superseded by AGENTS.md. Read only sections needed for historical facts; do not execute old commands from this archive. The original guide follows verbatim.

---

<!-- Purpose: Records Droop's authoritative status, constraints, and required workflow. -->

# Droop project guide

This file is the first stop for every agent working in this repository. It explains what the project is, why it exists, what is decided, what is deliberately undecided, the gate that decides whether the project continues at all, and the workflow required to keep project knowledge accurate.

**Project status: day 5 is complete as of 2026-08-27.** The authoritative final-4 run at measured commit `8b881caa3d355b3d488a1a8b0834b8f91ede51df` ran once, exited 0, and produced the mechanical result `GO`. Fixture A was `COMPLETE`/`PASS` with 1/1 gated row; fixture B was `COMPLETE`/`PASS` with 100 rows and 49/49 gated rows passing; and fixture C was `COMPLETE`/`PASS` through all 11 phases and its binding gate. A fresh independent `gpt-5.6-sol` high-effort evidence review approved the result with no Critical, Important, or Minor findings. This GO supports only the narrow claim that, with frozen inputs, Droop matches the reference tools within the frozen limits on the three frozen networks. The stimulus is not validated as real-chip behavior; no general accuracy, speed, scale, or signoff claim is made; fixture C is static and does not establish real-design transient behavior; Droop and PDNSim share `write_pg_spice` extraction; and only one frozen `Node_*` worst-drop scalar is gated, with per-instance values diagnostic. Final-1, final-2, and final-3 remain non-authoritative `INVALID` audit evidence; final-4's label and prefix are consumed and must not be rerun. The exact report hashes, Docker receipt facts, and evidence review are recorded below. Steps 4–6 are complete; the approved evidence and status commit is `07e8db126f3df5e538e968188044a767661ee2a0` (`docs: publish week one gate decision`). Graphify's final self-consistency refresh made `graphify-out/graph.json`, `manifest.json`, `GRAPH_REPORT.md`, and `graph.html` describe the approved tree; its health diagnostic found zero missing, dangling, self-loop, or collapsed edges; the required query found the Final-4 Mechanical GO Decision, Final-4 Fixture A Evidence, Week-One Gate Status, and Task 9 Evidence Publication nodes; check-update reported no pending changes before the final factual edit; post-commit and post-checkout hooks are installed; and the merge driver remains registered. Final verification passed `cargo fmt --check`, `cargo test --all-targets --quiet`, `git diff --check`, and exact A/B/C/decision hash checks.**

## Five-cell implementation status (2026-08-29)

The user approved the written [five-cell design](docs/superpowers/specs/2026-08-28-cell-current-validation-design.md)
by asking to proceed with its implementation plan. The design remains unchanged
R2, SHA-256 `7a076f803336e6d83fc5b029a0f49badce047ba5c65aba5c5b27d2790703749a`.
Its five exact SKY130 HD cells are `inv_1`, `nand2_1`, `mux2_2`, `clkbuf_16`,
and `edfxtp_1`.

The [implementation plan](docs/superpowers/plans/2026-08-28-cell-current-validation.md)
is R4, SHA-256 `38b5c8647b7567afb26e692fa6ba56dc2372cea0e0edd27640969a6bc8158c8d`.
Claude Code using the moving `opus` alias and Codex approved this exact revision.
A separate `gpt-5.6-sol` reviewer at high effort approved R4 with no Critical,
Important or Minor findings. This is plan approval, not approval of code or
measured accuracy. The user requested implementation, which began on
2026-08-28. The approved design and plan bytes remain unchanged; this guide
records implementation progress separately from those approved documents.

Task 1's strict input records and source checks are implemented in
`src/cell_current/{types,inputs}.rs`. The loader checks the exact R2 identity,
five-cell membership, declared metadata and finite resource limits. It rejects
missing or duplicate JSON fields, unknown fields, unsafe or repeated paths,
undeclared includes, unsupported include syntax and source control blocks.
It copies verified source bytes into a private snapshot and can check that
snapshot again before a later run. Metadata source coordinates and declared
subcircuit port order are checked; independent review of each transcribed
native value remains Task 5. Task 2 now checks the exact event list and phase
call counts. No five-cell simulator launcher exists yet.

Terra implemented Task 1 with tests written before each change. A separate
`gpt-5.6-sol` reviewer at high effort approved the final code with no Critical,
Important or Minor findings after two focused fix rounds. The final full test
run passed 489 tests with three intended skips, including 23 new input tests.
Formatting, all-target compilation, whitespace checks and all 54 protected
hashes passed. The old source, tests, fixtures, evidence and existing locked
dependency versions are unchanged. Only the module export and the new
Serde/JSON dependency closure were added to existing source/dependency files.

Task 2's complete event list, state preparation and call inventories are
implemented in `src/cell_current/events.rs` and the shared records. It lists
all 84 events in the approved order, builds 756 calibration and 336 separate
test conditions, and prepares the correct stored value for each storage-cell
event and steady-state control. The input loader now requires the complete
ordered event list. Each phase has its own ordered call list, with distinct
event, condition, role and detail-level records; duplicate, missing, extra or
wrong-phase entries are rejected. Readiness uses only the calibration
midpoints. The exact call totals are 756, 6,804 and 3,024. These lists do not
launch a simulator or authorize final-test references.

Luna implemented Task 2 with tests first. The separate `gpt-5.6-sol`
high-effort reviewer approved the final code with no Critical, Important or
Minor findings after one focused fix round. The fixes added the full call
inventory and made the control tests independently check the stored output.
A deliberate wrong-value change failed that test before the correct code was
restored. Final verification passed 502 tests with three intended skips,
including 13 event tests and the 23 input tests, plus formatting, whitespace
and all 54 protected-hash checks. No week-one source, tests, fixtures or
evidence changed in Task 2, and no dependency changed.

Task 3's strict provisional profile reader, controlled cell decks and native
ASCII trace checks are implemented in `src/cell_current/{inputs,types,deck,trace}.rs`.
Profiles bind the original input bytes, contain exactly the ordered 84 event
grids and three detail levels, and keep the per-level control checks separate
from the five cross-level numerical budgets. Decks use the declared cell port
order, fixed supply and body ties, explicit 25 C/TT sources, one output load,
fixed generated controls and enough ASCII precision to preserve doubles. The
input boundary rejects source paths and TT names that cannot be represented
safely in those fixed circuit commands.

The trace reader accepts only the inspected ngspice 47 ASCII layout and exact
vectors. It keeps every returned sample, negates supply-source current once,
checks every emitted input waveform and breakpoint, bounds native time gaps,
and verifies preparation and endpoint settling. Initial and final windows
must remain outside the slowest legal input ramp plus the declared crossing
margin. Static controls use the paired event's scheduled time and must match
the event, axes, source, tool, profile and detail level. Curves provide checked
interpolation and signed partial-window integration.

Terra implemented the main Task 3 slice and Luna implemented the bounded
profile-decoder slice, both with tests first. A separate `gpt-5.6-sol`
high-effort reviewer approved the final code with no Critical, Important or
Minor findings after two focused fix rounds. The fixes added complete
preparation evidence, safe circuit-token grammar, event-relative endpoint
windows and a cap that keeps timestamp roundoff much smaller than the chosen
timestep even at a large absolute time. Final verification passed 538 tests
with three intended skips, plus formatting, whitespace and all 54 protected
hash checks. Task 3 changed no dependency, ran no five-cell simulation and
made no native-readiness or accuracy claim.

Task 4's bounded native runner and immutable evidence storage are implemented
in `src/cell_current/{process,evidence,types,trace}.rs`. The only native
command is the fixed `ngspice -n -b deck.cir` form. The runner clears the
inherited environment, uses attempt-local HOME and temporary directories,
keeps a proved process-group leader until cleanup finishes, and bounds time,
streams, raw output, calls and total attempt bytes. It checks the source
snapshot, executable and deck before and after every checked child call and
stops the attempt after an ownership, identity or resource failure.

Evidence files use retained directory descriptors, exclusive creation,
no-follow opens, synced data and directory entries, and immutable final links.
Reports derive the exact Task 2 case and invocation inventories: 84/756/336
primary rows and 756/6,804/3,024 invocation artifacts for readiness,
calibration and acceptance. A separate bounded 8 MiB summary limit covers the
measured complete summaries of 383,445, 3,446,252 and 1,509,584 bytes. The
conservative valid calibration upper bound is 4,674,346 bytes. A failed final
sync stays indeterminate until a real retry and exact descriptor-anchored
revalidation succeed; a fresh recovery path rejects foreign, symlinked, torn
or changed evidence.

Terra implemented the main Task 4 boundary and Luna implemented the initial
bounded evidence slice, both with tests first. A separate `gpt-5.6-sol`
high-effort reviewer approved the final six-file change with no Critical,
Important or Minor findings after three focused fix rounds. The final full
run passed 646 tests with three intended skips. Formatting, whitespace and all
54 protected-hash checks passed. Task 4 changed no dependency and ran no
native cell simulation, Docker command, held-out reference or final-4 command.
Task 5 now wires that runner into the fixed `cell_current readiness` command.
It checks the exact reviewed manifest, provisional profile and prepared source
snapshot before it creates an attempt. It reserves the full 756-call readiness
inventory and publishes a durable zero-call BLOCKED record when required native
facts are missing. Held-out kinds are rejected before the runner can launch.
The command exposes no arbitrary child command, deck or output directory.

The single-use `readiness-1` attempt ran on 2026-08-29 and returned `BLOCKED`
with zero native calls. It recorded all 84 cases and all 756 unavailable,
unrun invocation artifacts. Its private summary is 404,191 bytes with SHA-256
`daffbed08a1963b8bd3c468240376712325d9238b3b8377ab0aae0f52f9bbd6f`.
The public report is
`docs/benchmarks/results/2026-08-29-cell-current-readiness-1.txt`, 779 bytes,
SHA-256 `ba8fb3a6a02607b579db90aa70832cfa1dcb73cc426d6fbdf2fcc9ca2789811b`.
The exact blockers are an unapproved source recipe; unproved TT model-section
selection, scale convention and Liberty license; and unproved effective
temperature, process section, integration method, maximum timestep, relative
tolerance, absolute tolerance and compatibility settings. The five HD cell
primitive names match the two prepared PM3 subcircuits, so no adapter blocker
is recorded.

Terra implemented the main Task 5 workflow and Luna completed the bounded
source audit. A separate `gpt-5.6-sol` high-effort reviewer found two Important
provenance issues in the first draft. Both were fixed by binding the exact
audited source set and correcting the candidate/blocker description. The same
reviewer then approved the code and the actual BLOCKED evidence with no
Critical, Important or Minor findings. The final full run passed 671 tests
with three intended skips. One first run hit an unchanged, scheduling-sensitive
week-one cleanup test; that exact test passed once, ten repeated runs passed,
the full old target passed, and two later full suites passed. No protected
week-one source changed.

Task 6 adds exact piecewise-linear current measurements, three-level reference
refinement, model/reference comparison and complete outcome aggregation. It
forms the union of curve breakpoints, splits absolute area at zero crossings,
uses compensated sums, solves activity quantiles inside each segment and keeps
the t=0 leakage-baseline change as bookkeeping rather than a physical ramp.
It records signed energy, endpoint currents, full-waveform current errors,
activity charge, t10/t50/t90 and diagnostic peaks. All model limits are checked
inclusively; undefined numbers are INVALID, and aggregation keeps the required
INVALID-before-FAIL-before-PASS order.

Only the finest checked trace can bind a comparison. Levels 0 and 1 prove
numerical refinement with both successive event pairs and all five separate
control limits. Static controls must be strictly below the profile activity
floor. An opaque canonical invocation binds every case role and level to the
exact rendered deck, emitted inputs, profile and tool. A second opaque proof
binds the strict parsed raw file to every ordered input, output, current and
endpoint bit pattern. This prevents a caller from attaching a valid hash to a
different experiment or replaying valid provenance onto changed trace data.
Task 10 still owns the real limits, baseline factor and equality policy; Task 6
uses synthetic checked contracts only and makes no accuracy claim.

Terra implemented Task 6 test-first, using Luna's bounded analytic test audit.
The independent `gpt-5.6-sol` high-effort review found three Important issues:
canonical experiment proof, quiescent controls and invalid-reference labels.
Two fix rounds closed them, including a final proof-replay regression. Sol's
final review approved the complete change with no Critical, Important or Minor
findings. Final verification passed 710 tests with three intended skips, plus
formatting, whitespace and all protected-hash checks. No dependency, native
simulation, Docker, held-out reference, final-4 command or measured accuracy
result changed.

Task 7 adds the calibration-only current table in
`src/cell_current/model.rs`. It accepts exactly one complete set of 756
`ValidatedReference` records, checks every case, profile, source, tool and
event-grid identity, uses only the finest checked trace, and stores each
resampled signed-current curve on its profile-owned event grid. Caller order
does not affect the result: the builder sorts the complete unique set into the
one canonical 84-by-9 layout. Missing, repeated, foreign, control and held-out
references are rejected. The crate-visible resampling boundary also rejects
held-out references before returning a curve.

Predictions are bilinear in physical slew and load. Every calibration node is
returned without arithmetic changes; held-out cases are limited to their four
declared adjacent centers, and their case indices must match those physical
coordinates. Curves and endpoint currents use the same weights. The model has
no extrapolation, fitting or native-run interface. Its private version-1 binary
record has fixed units and order, exact 84-by-9 shape, checked byte and point
caps, strict end-of-file parsing and an external SHA-256 over the exact bytes.
It stores model provenance and raw-reference hashes, but no native raw output,
output voltages or held-out reference data.

A separate endpoint-only midpoint diagnostic compares each stored center with
the four outer corners without changing the final 3-by-3 table or model hash.
It uses the shared union-breakpoint and zero-crossing current-difference math,
so signed differences that cross zero have the correct absolute area. Its
record states that mixing curves at different input speeds can blur narrow
features and that any failure applies only to this table model.

Terra implemented Task 7 test-first from Luna's fake-data audit. The first
independent `gpt-5.6-sol` high-effort review found two Important issues: the
new resampling helper could return a held-out curve, and the midpoint
diagnostic integrated absolute error incorrectly across an interior sign
crossing. Focused failing tests reproduced both. After the fixes, Sol approved
the complete Task 7 change with no Critical, Important or Minor findings.
Final verification passed 722 tests with three intended skips, including 12
model tests and 36 metric tests, plus formatting, whitespace and all protected
hash checks. No dependency, native simulation, Docker, held-out reference,
final-4 command or measured accuracy result changed.

The bounded Task 8 source-provenance audit is published at
`docs/benchmarks/results/2026-08-29-cell-current-source-provenance-blocked.md`,
SHA-256 `7d67c7f034861bfd3d4f6511ac5e8ef232a60ac12ef06c4b121d37a13075ff52`.
Its 44-file byte inventory is the adjacent
`2026-08-29-cell-current-source-provenance-inventory.json`, SHA-256
`4df5a322f148289354480c1f22a1b33d2d8c75af485544ff725488225ea11a46`.
All 16 prepared candidate files, totaling 15,421,694 bytes, matched their
fresh official raw copies. The five exact HD cells call only the two expected
prefixed primitives; the six exact PR files provide the matching TT PM3
subcircuits, their direct corner includes and their mismatch slope parameters.
This proves static source closure, not electrical behavior or effective model
selection.

The exact ORFS Liberty bytes, path, commit and two-revision history are proved,
but their license is not. The file has no license notice, ORFS's pinned license
covers only scripts, and the pinned platform tree has no separate license.
The official pinned PR TT wrapper plus `all.spice` prove the upstream
`scale=1.0u` intent, but the current direct candidate and generated deck do not
bind it. A later dated recipe or adapter must copy that exact option and fix
the include order; a native readiness retry must still prove TT selection and
every effective simulator setting. The incomplete broad `all.spice` aggregate
is not a usable recipe.

The independent Sol review first found one Important wording error: the draft
asked for another upstream scale statement even though the pinned source
already proves that intent. The correction limits upstream contact to the
exact Liberty license/provenance gap and leaves scale for the local reviewed
recipe plus runtime check. Sol then approved the complete BLOCKED publication
with no Critical, Important or Minor findings; the final review SHA-256 is
`bd7c8b5dd69d9ee45a6d5307da952566d5cd4d28ee21adb76d0971fb93ce4ef9`.

The tracked readiness-2 R3 specification now also contains the user-approved
Git-tool identity amendment. Claude Opus, Codex and a separate high-effort
`gpt-5.6-sol` review approved only that exact amendment from the already
approved scalar/direct-ref/diff and TH/TG base; unchanged requirements were not
reviewed again. The installed specification is 289,851 bytes, SHA-256
`00132ba2ee888f7e5d6093bcccad05417b2e34aadd72dd97285ba77c75fe27e6`.
The exact amendment-review SHA-256 values are
`645bce2dd0c6765796d83b7a1dbbf544e8e95fba44a60e292c50631588c3e662`,
`d732eb252164c05ad81eb690c25f34af7acf5a4f485eba464c623cb1d3db7957`
and `c2ae6e4a993d3c0c009f11a114f38213d66b2643e283c91bf3c6f40f24b926df`.
The regenerated canonical no-LF approval record is 2,334 bytes, SHA-256
`2be4ee37cf7a4cf28697ef42462f0d43ec980e3d1407cf42d502e7b44af4bde4`,
and binds those exact artifacts plus the unchanged R2 runtime identities. Its
purpose is recorded in `fixtures/cell-current/FILE_PURPOSES.md`.

Task 8 now has a private, process-free parser for the exact `V`, `F`, `H`,
`P`, `TH`, four role-tagged `R`, `TG` and `D` results. The TH/TG parser accepts
only 1 through 256 strictly ordered NUL-terminated records with exact mode,
type, lowercase object ID and canonical path bytes. It completes the full
structural pass before checking mode/type semantics, maps only `100644 blob`
and `100755 blob` to typed regular-file entries, and returns role-tagged H or G
inventories. Structurally valid unsupported entries use distinct H/G codes;
malformed bytes use `GIT_ADMISSION_OUTPUT_MISMATCH`; process-envelope failures
take precedence.

Task 8 now also retains the dispatcher and direct executor as exact no-follow
regular files with reviewed decimal modes, byte lengths, SHA-256 values and
close-on-exec descriptors. It hashes with a fixed 64 KiB buffer and rechecks
both held descriptors and freshly reopened absolute paths, including device
and inode identity, before and after each adapter result. Equal-byte
replacement, symlink, type, mode, truncation, extension, digest and
`FD_CLOEXEC` changes fail closed as `GIT_EXECUTABLE_IDENTITY_MISMATCH`. The
closed failure-code wire set therefore has exactly 73 values.

Tests were written before the new failure code, identity binding and bounded
adapter. The 47 focused fake Git tests pass. The adapter clears inherited
environment, applies only the fixed contract environment and argv, uses the
direct executor path, contains a separate process group, and bounds wall time
and both output streams. Its only test executable is a disposable fake file.
The inspection-only dispatcher is never launched. The adapter and binding
remain private and have no production admission caller.

Final deterministic verification passed 880 tests with four intended skips,
including 47 focused fake Git tests. `cargo check --all-targets`, `cargo fmt
--check`, `git diff --check`, and all 54 protected-hash checks pass. The final
source SHA-256 values before the required Graphify refresh are
`9c846b74bb0024774ea9462b23a537bd23743b27531ff81a668fffe268c59fa8`
for `inputs.rs` and
`46090c60d43ab8e1d60f7a667b8005e9eb7e2599c8ae003c95f783d4f301651f`
for `types.rs`.

The signed-in Google-backed semantic Graphify refresh processed 13 changed
files and produced 5,059 nodes, 18,159 edges and 274 communities. Its health
check found zero missing or dangling endpoints, self-loops or collapsed
edges. The fixed readiness-2 query returned 125 nodes and displayed 107 within
the 4,000-token budget; the graph directly contains `R3GitToolBinding` and
`R3GitBoundedProcessAdapter`. `graphify check-update .` exited successfully
with no output. Graphify recorded zero external-provider extraction tokens;
Google sign-in session tokens are counted separately by its client.

This work does not prove `G`, mutate repository state, reserve a label,
publish evidence or admit a native call. The unconditional real provisioning
`G` refusal remains. No real Git admission, native/ngspice, Docker,
calibration, held-out reference, Task 10 acceptance or final-4 operation ran.

On 2026-09-04, the user approved the next production-Git-admission step and a
truthful repair to R3's approval-index chronology. The corrected specification
is 291,026 bytes, SHA-256
`57c316be63dde86913b5886f56fa2612014f017f0bcfb5c77da66cb6422a9bf3`.
It records that the approval for the 268,402-byte specification preceded Slice
1, while the separate 2,334-byte approval record at SHA-256
`d417c41897533b46112ccb99cb5ed55f4dfd8bbb9b44823d7d10882af96826ad`
bound the 269,012-byte specification before Slice 2. It does not claim the
cumulative final bytes were staged retroactively. Claude Opus, Codex, and an
independent high-effort `gpt-5.6-sol` approved the corrected exact bytes with no
blocking findings. Their recorded artifact SHA-256 values are
`f03f322769298e8237f5ef2b54417029ac06aed8c895a5c08eaa3b189c3b376b`,
`aec2fa1b25651d74532b8a98c2341ea8dea20f1a706dfa3702bd8eecfe5e561b`,
and `f402589a83df738cbfdcbecce477f7890612414823fa8153b643a013e7b49094`.
The regenerated canonical no-LF approval record remains 2,334 bytes and is now
SHA-256 `ce50b4e7143d28b120cb66781ba953ebb72a7cdacf26569187fde63296788eb0`.
Only the exact corrected specification and approval record are staged, before
any production Git executor or caller edit, as the repaired R3 rule requires.
The compiled loader identity test failed on the prior constants and then passed
after those exact approved identities were installed.

The production orchestrator remains unwritten. Mapping its normative section
7.1 order found that `B1` and `B2` still have no exact raw `cat-file --batch`
output grammar or parser, and the current bounded adapter does not yet separate
their content and framing budgets. A later approved amendment must freeze that
boundary before the 13-call proof can be implemented. The section-7.1 order is
`V`, `F`, `H`, `P`, `TH`, four `R` calls, `B1`, `B2`, `TG`, and `D`; section
5.2's differently written sum is count notation, not ordinal order. No real
admission or simulator process ran, no candidate source root or label was
created, and the unconditional provisioning refusal remains.

The user then approved the final narrow `B1`/`B2` amendment. The tracked R3
specification is 299,143 bytes, SHA-256
`e65f7ceb3ec2a77d7dad610a961d129c393b97111411a296260768d714567691`.
Claude Opus, Codex, and independent high-effort Sol approved those exact bytes;
their review artifacts are 2,493, 731, and 1,022 bytes with SHA-256 values
`0cac7e5c535a6b77479ebeeb92f881ba476fdac98174edd9ba6e3b26da1179e4`,
`5ff9f590f17c296f82c3ebe5ebc995c7ca1b82d415b09fa072d635f3b46440ac`,
and `4ad5683a067bcbd0575d29ac2da42fc270e24d5a5ea94a426f6a7e9be7a55200`.
The regenerated canonical no-final-LF approval JSON is 2,335 bytes, SHA-256
`acdddfed66a7616f2e8b7f37e7a6d7e8f45114180aee78fe76da328355615e98`.
Its purpose is recorded in `fixtures/cell-current/FILE_PURPOSES.md`. The exact
specification and approval JSON were staged before the matching Rust edit.

Tests were added before implementation and failed for the missing batch types
and parser. The strict parser now accepts only the complete raw
`<OID> blob <positive-canonical-length> LF <body> LF` stream. It preserves LF,
NUL, non-UTF-8, and every other declared body byte; fixes B1 to precommit review
and B2 to issue observation, clean confirmation, then review material; enforces
the per-role and aggregate body limits; separately enforces in-band syntax and
outer capture limits; and treats any auxiliary framing byte as a process
failure. Missing, ambiguous, reordered, repeated, uppercase, wrong-type,
zero/leading-zero/nondigit/overflow length, truncated, separator, extra-record,
and trailing-byte cases fail closed.

A private fake-driven orchestrator now consumes the normative 13 ordinals and
assembles one role-preserving typed proof. It stops at every refused ordinal and
attributes the first duplicate direct OID to that `R` call. The bounded adapter
starts both drains before batch input, writes exactly 41 or 123 request bytes,
closes stdin, uses `/dev/null` for non-batch calls, discards bytes beyond the
retention cap until termination begins, and applies group-only SIGTERM, the
fixed two-second grace, SIGKILL when needed, leader reap, and `ESRCH` whole-group
absence. Disposable scripts test those behaviors; no host Git admission runs.

A final parallel focused run exposed scheduling contention between the six
fixed-deadline disposable-process tests: the one-second B1 fake and the
TERM-grace fake failed together, while each passed alone and the complete set
passed with one test thread. A test-only mutex now serializes only those six
process tests. It does not change the production adapter, its fixed timeouts,
or its process behavior. The normal parallel 59-test set then passed three
consecutive runs, and the full deterministic suite passed again.

The 59 focused R3 Git tests pass. `cargo check --all-targets`, `cargo fmt
--all --check`, `git diff --check`, all 54 protected hashes, and the full
deterministic suite pass with 892 tests and four intended skips. The final
`inputs.rs` SHA-256 is
`6d0a87fed983a4ad5043cdac1ad7b7f8599d31af52975b05579e64997ef36bb2`.

The signed-in Google-backed Graphify workflow refreshed the changed code,
specifications and living records. Its health diagnostic found zero missing or
dangling endpoints, self-loops or collapsed edges. Graphify recorded zero
extraction input or output tokens; Antigravity session tokens used through
Google sign-in are outside that counter. The fixed readiness-2 query ran with
the required 4,000-token budget, and `graphify check-update .` exited 0 with no
pending refresh after the final living-record update.

The typed proof and bounded adapter remain private and disconnected from real
admission and provisioning. They do not establish production `G`, scan the
live worktree, reserve a label, create the candidate source root, publish
evidence, or authorize a native call. The unconditional real provisioning
refusal remains. No real Git admission, native/ngspice, Docker, calibration,
held-out reference, Task 10 acceptance, or final-4 operation ran.

On 2026-09-04, the user approved a private production-plan correction separating
the early `G` preparation check from final `H` admission. The prior plan was
circular: section 6 step 3a requires provisioning after `G` but before preflight
and `H`, while section 7.1 already requires that provisioned root before final
admission. The corrected private plan forbids using the final admission result
to authorize the earlier copy and requires a distinct repository-bound early
proof. Its exact bounded measurement protocol still needs a narrow requirements
amendment before matching implementation; the existing 13-call table must not
be repurposed or enlarged silently. The completed parser, approved R3 bytes and
approval JSON are unchanged, and the real provisioning refusal remains. This
is a documentation-only correction, not completion of production integration
or authorization for real Git admission or simulation. The living-document and
Graphify freshness requirements apply to these corrected records.

The plan has ten tasks. Its first milestone proves whether the matching cell
and device files run correctly on the native simulator. Next it builds the
model from 756 calibration cases, covering 84 kinds of single input change.
Calibration means collecting the curves used to build the model. The later
336 test cases are separate. Their reference results and steady-state controls
must not be generated until the model, test rules and run protocol are frozen,
independently reviewed and explicitly approved by the user. All predictions
are saved before those reference simulations start. Numerical pass limits
remain a later decision based on calibration and intended use, never test
errors. Accuracy claims remain limited to the listed tested conditions.

The review fixes make steady-state controls use the scheduled event time and
correct stored value, track each simulation detail level, check convergence of
both events and controls, and require the finest validated reference for model
comparisons. The plan also fixes the process-test interface, explicitly clears inherited
child settings, checks settings on every run, and keeps approval/evidence writes
tied to the same new attempt. Controls have five separate numerical limits,
chosen from calibration evidence and frozen before final tests. There is no
control sharing: readiness uses 756 simulator calls, full calibration 6,804,
and acceptance 3,024, each with a fixed call inventory and cap.
The original design-review follow-ups are carried into the plan: calibration
midpoint diagnostics, window checks, possible feature blurring and separate
records for timestep and numerical tolerances.

Claude left six nonblocking implementation notes: name the per-level control
agreement limits separately from the five cross-level limits; keep provisional
pilot settings out of the final test contract; handle optional PATH explicitly
in the child-settings test; use rounding-based test tolerances where exact
arithmetic is not possible; provide read-only access to validated reference
records; and check the updated time/storage estimate before the 6,804-call
calibration phase. These are follow-up checks during implementation, not
changes to the approved R4 text or permission to start the final tests.

No native cell simulation, calibration, acceptance run, solver change, CPU
integration, UI or thermal work was done in Tasks 1–7, the bounded source
audit or the fake-only R3 work. No Docker, held-out reference or final-4
command ran.
Native access to an approved matching model recipe remains unproven. Week
one's final-4 GO
and all frozen evidence remain unchanged; its label and prefix must never be
reused. Tasks 1–7 are implemented and independently approved, and the first
milestone remains BLOCKED with zero native calls. Task 8 cannot run its 6,804
native calibration calls until a readiness retry is independently reviewed and
returns READY. The narrowest missing source fact is an official,
revision-pinned license or provenance statement for the exact Liberty blob.
The user authorized upstream contact on 2026-08-29. The exact request is open
as [`google/skywater-pdk` issue 449](https://github.com/google/skywater-pdk/issues/449)
after the related ORFS discussion directed SKY130 Liberty questions to
SkyWater. No maintainer answer has been received yet, so the license blocker
remains unchanged. After an official answer, the reviewed source recipe and
effective-settings proof remain required. The 3–5 working-day estimate
remains provisional until native checks can measure compatibility, time and
storage.

## Mandatory living-document rule

**Every agent must keep this `AGENTS.md` current.** After any change to code, tests, specifications, plans, dependencies, durable formats, fixtures, measurements, decisions, status, or workflow:

1. Re-read this file and update every affected section in the same task.
2. Update the Graphify project graph so `graphify-out/graph.json`, its manifest, and its report describe the changed repository.
3. Verify that Graphify reports no pending semantic refresh.
4. Do not claim a task or milestone is complete while this guide or the graph is stale.

Never hand-edit `graphify-out/graph.json`. Use the Graphify workflow.

## Start here

Read in this order before changing anything:

1. This file, in full.
2. [`docs/provenance/converged.md`](docs/provenance/converged.md) — the joint Claude/Codex convergence that selected this project, including its ranking rationale and the three unresolved disagreements.
3. [`docs/provenance/signoff.md`](docs/provenance/signoff.md) — Codex's explicit sign-off and its correction about how this project must be described.
4. [`docs/superpowers/specs/2026-08-20-gate-contract.md`](docs/superpowers/specs/2026-08-20-gate-contract.md) — **the frozen gate contract.** Written and frozen 2026-08-20, before any solver code. Read it in full before writing any.
5. [`docs/superpowers/specs/2026-08-25-week-one-gate-design.md`](docs/superpowers/specs/2026-08-25-week-one-gate-design.md) — the jointly approved and implemented final-4 R1 cidfile-format correction, now with the authoritative final-4 `GO` result. The approved post-edit design SHA-256 is `8d67e7e0d8274f94057b56f8eb1d84e0e7f9793360b918a869d83fe47c89b299`; the current factual design SHA-256 after the Task 9 status record is `b8eaac19da353f24258124f7cc767c6f33fe31af8e581bc5d8dfd8db96b02146`. Final-1, final-2, and final-3 remain non-authoritative `INVALID` evidence; final-4 is consumed and must not be rerun.
6. [`docs/superpowers/plans/2026-08-25-week-one-gate.md`](docs/superpowers/plans/2026-08-25-week-one-gate.md) — the jointly approved final-4 R1 implementation plan, now with Task 9 Steps 1–6 recorded. The approved post-edit design SHA-256 is `8d67e7e0d8274f94057b56f8eb1d84e0e7f9793360b918a869d83fe47c89b299`; the current factual plan SHA-256 after the Task 9 status record is `f4ad52b0f7e39c16291871bafeb775493da32016e0ada7488794740934a96fd7` (the Step 18 review-record plan hash was `beeb902e58040e71c8ed8818a3b624d7e594ba9d74ba5de9554670a4f3039e06`; the Step 17 review-fix plan hash was `9265e7eedb6a1cdae31e62f978897a49411d82ee87bd18d245c8f71d2719bb3c`; the approved pre-diagnosis plan was `5016d6788338576e017c15dadbb7ec21de945ff3acd35cffa7f10b799b1ddf2c`). Claude Opus returned `APPROVE` with no blocking issues and Codex independently approved the same unchanged R1 requirements. Final-4 uses label `final-4` and prefix `docs/benchmarks/results/2026-08-27-week-one-gate-final-4`; its one-shot run is complete and must not be repeated.

7. [`docs/superpowers/specs/2026-08-28-cell-current-validation-design.md`](docs/superpowers/specs/2026-08-28-cell-current-validation-design.md) — the unchanged R2 design, now approved by the user for implementation planning. Its historical publication header is unchanged.
8. [`docs/superpowers/plans/2026-08-28-cell-current-validation.md`](docs/superpowers/plans/2026-08-28-cell-current-validation.md) — the unchanged, jointly reviewed R4 implementation plan. Follow its readiness, calibration and separate acceptance-approval checkpoints. Tasks 1–7 are implemented and independently approved. Task 5 published a zero-call `BLOCKED` readiness result; Task 6 added fake-only checked metrics and reference validity; Task 7 added the fake-tested calibration table, interpolation and strict model record. Current progress is recorded above rather than editing the approved plan bytes.

### Task 6 hardening update (2026-08-26)

The reviewed Docker path is held in an opaque capability with private storage,
and Task 6 exposes no getter, conversion, serialization, or shim-environment
append operation. Fixture-C input resolution wraps the canonical raw path
immediately; Task 7's base runner now owns a separately reviewed opaque launch
request at its fixed launcher. The control boundary is the sole real-Docker
process target. Controls use the existing capped isolated process-group runner
with a fixed ten-second local timeout and reject timed-out, interrupted, or
SIGKILL-escalated output before label or absence parsing. Exact absence is a
successful empty `container ls` ID-filter query, not Docker error text.
Cleanup rechecks current exact ownership before every destructive action,
accepts normal `--rm` disappearance, continues with later independently proved
owners after an earlier failure, aggregates diagnostics, and always performs
final label and ID absence checks. The full-production source guard now also
pins the exact approved `checked_probe` and generic process-helper call counts
and rejects qualified/aliased/wrapper Docker launches, raw real-Docker
environment reads, generic-runner aliases, raw pre-wrap probe reuse, and path
serialization. These Task 6 hardening changes remain part of the final
independent-review scope; they do not run Docker or fixture C themselves.

The repository and fresh measurement output are authoritative for what exists and passes. This guide is authoritative for intent. If they conflict, stop, document the conflict, and resolve it — never silently pick one.

## Project in one paragraph

Droop is a **transient (time-domain) power-integrity analyzer for the open silicon flow**. Given a placed-and-routed design, it extracts the on-chip power delivery network as a resistor–capacitor network, constructs a per-instance switching-current stimulus over time, solves the network at each timestep, and reports where and when supply voltage droop develops. A browser view renders droop as a heatmap over the floorplan with a time scrubber and per-node waveform drill-down. A coarse one-way thermal layer is a post-gate extension, not part of the first deliverable.

## Why this project exists

OpenROAD's power-integrity module (`psm`, built on PDNSim) performs **static IR-drop analysis only** — a single steady-state operating point. Real supply failures are time-dependent: many instances switch in the same few hundred picoseconds, current spikes, voltage sags locally, and the droop recovers. Static analysis cannot see this. Commercial transient signoff tools (Ansys RedHawk-SC and equivalents) cost six figures per seat and are unavailable to open-silicon users.

Transient power-grid solvers exist in academia — notably Raptor and EMSpice 3 from UC Riverside — but they are research artifacts that were never packaged into the open flow.

**The gap is real. The gap is integration, packaging, validated stimulus, and usability — it is not the existence of a transient solver.**

## Honest positioning — do not overstate this

This wording was required by Codex at sign-off and Claude conceded it. Reproduce this framing in any README, write-up, portfolio entry, or commit message:

> A validated transient IR-drop engine for the open flow is a strong **engineering and integration** project. "Transient" is not by itself a research contribution, because transient solvers already exist. It becomes a research contribution only if it demonstrates at least one of: a validated current-stimulus model, explainable and bounded error, meaningful speed or scale, or genuine upstream OpenROAD usability.

Do not claim novelty the measurements do not support. Do not claim accuracy that was not compared against a reference. Do not describe unvalidated output as signoff.

## Git branch names

- Branch names must never contain `codex`, `claude`, `agent`, or any other AI reference, in any letter case.
- Use short descriptive names drawn from the work itself: `mna-stamping`, `transient-gate`, `pdn-extract`.

---

# The week-1 gate

**This is the most important section in this file. Read it before writing a line of code.**

The project has a pre-committed kill criterion, agreed before any work began, in the style of the Spherra prune-rate gate. Its purpose is to prevent a semester of solver plumbing on a foundation that was never validated.

## The criterion

On **two predeclared synthetic RC grids** and **one tiny extracted OpenROAD design**, the solver must:

| Check | Threshold |
|---|---|
| Peak droop vs. ngspice | within **2%** |
| Time of peak droop vs. ngspice | within **one simulation timestep** |
| Constant-current limit vs. OpenROAD PDNSim | within **2%** |

**If any condition fails on day 5, stop the project.** Do not extend the deadline, do not loosen the threshold, do not switch fixtures to ones that pass. Falling back to TraceWeaver (the runner-up project, described in `docs/provenance/converged.md`) is the pre-agreed response to a failed gate.

## What must be frozen on day 1, before any solving

Write these into `docs/superpowers/specs/<date>-gate-contract.md` and do not change them afterward:

- Which RC elements are supported (resistors, grounded capacitors, current sources — and explicitly what is not).
- The current-source model (piecewise-linear? trapezoidal pulse? exact parameters).
- The timestep policy and its value.
- The error metric and norm — percent of what, measured at which nodes, over what time window.
- The exact two synthetic fixtures, checked into `fixtures/` as ngspice netlists.
- The exact tiny OpenROAD design and the exact nodes compared.

Freezing after seeing results is the failure mode this gate exists to prevent. **The fixtures are evidence; treat them as immutable once written.**

## Week 1, day by day

| Day | Work |
|---|---|
| **1** | ~~Freeze the mathematical contract and the gate.~~ **Done 2026-08-20** — see the frozen contract. Elements, trapezoidal stimulus, 1 ps fixed timestep, the 2%-of-droop metric with a 10%-of-peak gated set, and all three fixtures are frozen in `fixtures/`. |
| **2** | ~~Deterministic MNA stamping and DC solve for the synthetic grids. Cross-check the constant-current result against ngspice.~~ **Done 2026-08-20** — DC solve cross-checked against ngspice on both fixtures: fixture A exact (0.000e0 V), fixture B worst error 4.863e-13 V (well inside the 1e-9 V test tolerance). See `docs/benchmarks/results/2026-08-20-dc-cross-check.txt`. |
| **3** | ~~Backward-Euler transient stepping with pulsed current sources. Produce aligned voltage traces and an automated error report.~~ **Done 2026-08-24 for synthetic fixtures A/B.** The automated report is `docs/benchmarks/results/2026-08-24-transient-cross-check.txt`: fixture A has 1/1 gated node, with worst gated droop error 3.610358e-5 V at `n1` and worst gated time error 0.670 ps at `n1`; fixture B has 49/100 gated nodes (51 informational), with worst gated droop error 1.035370e-5 V at `n8_4` and worst gated time error 0.990 ps at `n5_6`. |
| **4** | ~~Extract fixture C through OpenDB/DEF, map a synthetic activity pulse onto instances, and compare the static DC limit against PDNSim.~~ **Done 2026-08-25.** The whole `cpu_top` design was exported through OpenROAD/OpenDB's `write_pg_spice` intermediate and compared at the frozen static operating point. PDNSim's 1.200000000e-3 V reference and Droop's 1.195623234e-3 V result differ by 4.376765867e-6 V (0.364730489%), within the 2.400000000e-5 V tolerance. Faer sparse Cholesky is selected; its evidence medians are 410,845,184 bytes and 0.083649166 s. Faer-LU was eligible at 482,803,712 bytes and 0.202014749 s. Sprs-LDL was eligible but lost at 634,388,480 bytes and 1.384027084 s and was removed from live dependencies/adapter; its measurements remain in the evidence. Only the single frozen `Node_*` worst-drop scalar is gated; per-instance values are diagnostic because the PDNSim CSV is limited to 1 µV resolution and no per-row gate was frozen. The shared `write_pg_spice` extraction means this does not independently validate physical extraction. See `docs/benchmarks/results/2026-08-24-fixture-c-static-cross-check.txt` and `docs/superpowers/specs/2026-08-24-fixture-c-static-gate-design.md`. |
| **5** | **Complete 2026-08-27.** The exact final-4 command ran once from the clean reviewed tree at measured commit `8b881caa3d355b3d488a1a8b0834b8f91ede51df`, exited 0, and returned the mechanical result `GO`. Fixture A was `COMPLETE`/`PASS` with 1/1 gated row, worst gated droop error `3.610358e-5 V`, and worst gated time error `0.670 ps`. Fixture B was `COMPLETE`/`PASS` with 100 rows and 49/49 gated rows passing, worst gated droop error `1.035370e-5 V`, and worst gated time error `0.990 ps`. Fixture C was `COMPLETE`/`PASS` through all 11 phases and its binding gate: reference `1.200000000e-3 V`, Droop `1.195623234e-3 V`, absolute error `4.376765867e-6 V`, percentage error `0.364730489%`, and tolerance `2.400000000e-5 V`. Docker recorded 4 attempts, 4 completions, and 3 cidfiles; receipts were valid, owned containers were 0, cleanup was not required, all recorded IDs were absent, and the exact label set was empty. A fresh independent `gpt-5.6-sol` high-effort evidence review approved the result with no Critical, Important, or Minor findings. This GO supports only the narrow claim that Droop matches the reference tools within the frozen limits on the three frozen networks with frozen inputs. The stimulus is not validated as real-chip behavior; there is no general accuracy, speed, scale, or signoff claim; fixture C is static and does not establish real-design transient behavior; Droop and PDNSim share `write_pg_spice` extraction; and only one frozen `Node_*` worst-drop scalar is gated, with per-instance values diagnostic. Final-1, final-2, and final-3 remain non-authoritative `INVALID` audit evidence; final-4's label and prefix are consumed and must not be rerun. Steps 4–6 are complete; the approved evidence and status commit is `07e8db126f3df5e538e968188044a767661ee2a0` (`docs: publish week one gate decision`). Graphify's final self-consistency refresh made `graphify-out/graph.json`, `manifest.json`, `GRAPH_REPORT.md`, and `graph.html` describe the approved tree; its health diagnostic found zero missing, dangling, self-loop, or collapsed edges; the required query found the Final-4 Mechanical GO Decision, Final-4 Fixture A Evidence, Week-One Gate Status, and Task 9 Evidence Publication nodes; check-update reported no pending changes before the final factual edit; post-commit and post-checkout hooks are installed; and the merge driver remains registered. Final verification passed `cargo fmt --check`, `cargo test --all-targets --quiet`, `git diff --check`, and exact A/B/C/decision hash checks. See the final-4 evidence and decision records below. |

### Final-3 audit record (2026-08-27)

The one approved final-3 command was:

```sh
PATH=/Users/bhrugusetlur/.cargo/bin:$PATH cargo run --release --bin week_one_gate -- --run-label final-3 --output-prefix docs/benchmarks/results/2026-08-27-week-one-gate-final-3
```

It ran at reviewed code HEAD `3644f2d89ac4246ed557e67bcc96a68a81f644ad`, exited 1, and printed `PowerScope week-one gate: INVALID`. A and B were `COMPLETE`/`PASS`. The published C report was `CHILD_EVIDENCE_INVALID`, and the aggregate decision was `INVALID`; this run authorizes neither GO nor KILL.

The four published reports are non-authoritative audit evidence and must remain byte-for-byte unchanged:

- `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-a.txt` — SHA-256 `37e1d077b0fcb43587612f3c235c623dea2d3f12b418367924d819277c895a66`
- `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-b.txt` — SHA-256 `49b6951eaf88912e805cdf0ea884da38555d857d39ff69bc21f0a46d4b8a8c29`
- `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-c.txt` — SHA-256 `e584eb178606929692da77e280f90ce505bdae59ae8d1bfd417b242950fd75fe`
- `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-decision.txt` — SHA-256 `6a3fcb3447cfa95e92e8f0097d9762355e4f47249c7be95370f835187bb866d7`

The ignored private scratch report `scratch/fixture-c/day5-final-3-c.txt` said `PASS`, but it is not authoritative. The sole observed reason the outer runner rejected it was that three Docker cidfiles contained exactly 64 lowercase-hex bytes with no LF, while the parser required the same bytes followed by one LF. The exact final-3 label query was empty, and read-only inspection found all three IDs absent; no named/labeled container remained. The final-3 label and output prefix are consumed even though the run was INVALID. A later final-4 attempt needs new joint Claude/Codex approval and a new single-use label and output prefix. Graphify remains deferred under the existing approved ruling.

### Final-3 Step 14 diagnosis insurance (2026-08-27)

The required diagnosis was read-only. The private report
`scratch/fixture-c/day5-final-3-c.txt` is complete: all eleven phases are
`PASS`, its binding gate is `PASS`, and its frozen scalar comparison is `PASS`.
It remains non-authoritative because the outer run did not validate its Docker
receipts. The preserved receipt directory contains four `FORWARDED` attempts
and four `SUCCESS` completions in the required order. The three cidfiles are
regular files with exactly 64 lowercase-hex ASCII bytes and no final LF:

- `slot-2-input-hash-run/container-id` — exactly 64 lowercase-hex ASCII bytes, no final LF; its preserved prior absence check succeeded
- `slot-3-openroad-version-run/container-id` — exactly 64 lowercase-hex ASCII bytes, no final LF; its preserved prior absence check succeeded
- `slot-4-openroad-export-run/container-id` — exactly 64 lowercase-hex ASCII bytes, no final LF; its preserved prior absence check succeeded

The published C wrapper is `status=INVALID` with
`failure_code=CHILD_EVIDENCE_INVALID`. Its `docker_receipts_valid=false` and
`docker_cidfile_count=0` are downstream consequences of the current parser
requiring one final LF and rejecting each observed no-LF cidfile. The preserved
diagnostic inventory is:

1. Receipt-collection `slot-2-input-hash-run/container-id`: `does not end with one newline`.
2. Receipt-collection `slot-3-openroad-version-run/container-id`: `does not end with one newline`.
3. Receipt-collection `slot-4-openroad-export-run/container-id`: `does not end with one newline`.
4. Cidfile-binding validation `slot-2-input-hash-run/container-id`: `does not end with one newline`.
5. Cidfile-binding validation `slot-3-openroad-version-run/container-id`: `does not end with one newline`.
6. Cidfile-binding validation `slot-4-openroad-export-run/container-id`: `does not end with one newline`.
7. `strict receipt event prefix permits 3 through 3 valid cidfile IDs but has 0`.
8. `complete scalar comparison requires the exact four-call receipt sequence`.

Items 7–8 are downstream consequences of the same three cidfile parse
rejections, not independent root causes. The preserved
decision record also confirms four attempts, four completions, zero accepted
cidfiles, zero owned containers, no cleanup requirement, an empty exact-label
query, and successful absence checks for every recorded ID. No new Docker
query was run for this diagnosis. The four final-3 reports remain
byte-identical at the hashes recorded above. No invalidation cause beyond the
cidfile EOF-form mismatch and its resulting accepted-cidfile count of zero was
found; attempts, completions, label absence, ID absence, ownership, and cleanup
were otherwise valid. This is the sole root cause, so the approved final-4 R1
correction may proceed.

### Final-4 R1 approval record (2026-08-27)

Claude Opus returned `APPROVE` with no blocking issues for the exact unchanged R1 correction. Codex independently approved the same requirements. The approved post-edit design SHA-256 is `8d67e7e0d8274f94057b56f8eb1d84e0e7f9793360b918a869d83fe47c89b299`; the approved pre-diagnosis plan SHA-256 is `5016d6788338576e017c15dadbb7ec21de945ff3acd35cffa7f10b799b1ddf2c`; the Step 17 review-fix plan hash was `9265e7eedb6a1cdae31e62f978897a49411d82ee87bd18d245c8f71d2719bb3c` and is historical; Step 18 review was approved at reviewed code HEAD `59a1fc3`, and the plan SHA-256 recorded at that approval time was `beeb902e58040e71c8ed8818a3b624d7e594ba9d74ba5de9554670a4f3039e06`. The design changes only `parse_day5_cidfile`, focused helpers/tests, factual documentation/status, and the final-4 protocol. It accepts exactly 64 lowercase ASCII hex bytes at EOF or those bytes plus exactly one LF, strips only that LF, requires a regular non-symlink cidfile, reads once, makes no writes, leaves `ContainerId::parse` unchanged, and rejects every other listed form. The frozen fixtures, solver, thresholds, Docker commands, shim forwarding, child argv/cwd/environment, receipt format/order/count/namespace, cleanup ownership, labels, publication, and source guards remain unchanged. At approval time, final-4 was reserved for label `final-4` and prefix `docs/benchmarks/results/2026-08-27-week-one-gate-final-4`; the one-shot command and all preflight conditions were in the approved design and plan. Step 15's tightened parser tests, Step 16's production parser correction, and Step 17's receipt compatibility tests and symlink review fix were committed, and the focused parser and receipt checks were green. At approval time, Step 18 independent review was approved; Docker run, fixture-C run, GO/KILL decision, and Graphify refresh were pending for final-4.

### Step 17 review-fix record (2026-08-27)

Independent review found that the malformed-receipt symlink case pointed at
slot 3's already-collected ID, so it could not distinguish symlink rejection
from symlink following plus duplicate-ID coalescing. The focused test now
creates a unique 64-byte lowercase-hex target under the disposable test root
but outside the scanned receipts directory, links slot 2 to it, and requires
the exact `is not a regular non-symlink file` diagnostic. The expected safe
ID set remains slots 3 and 4; no production parser, Docker shim, receipt
cleanup, publication, source guard, Docker, fixture C, or Graphify behavior
changed or ran. The final plan hash after this review fix is
`9265e7eedb6a1cdae31e62f978897a49411d82ee87bd18d245c8f71d2719bb3c`.

### Step 18 review record (2026-08-27)

A fresh independent `gpt-5.6-sol` whole-change review at high effort found no
Critical, Important, or Minor findings. Exact approved-plan compliance was
YES, and Ready for final-4 preflight was YES. The reviewed code HEAD was
`59a1fc3`, covering implementation commits `7a47d6e`, `50fb597`, `100aef0`,
`ccdf83e`, and `59a1fc3`. Verification evidence was parser boundary 4/4,
receipt boundary 8/8, exact no-LF shim boundary 1/1, source-guard rejection
filter 5/5, and fresh `cargo test --all-targets --quiet` exit 0 with target
groups 152, 3, 72, 1, 52, 13, and 173, including 3 intended ignored tests.
`cargo fmt --check` and `git diff --check` passed, and full porcelain status
was clean before this documentation-only record. The four final-3 report
hashes were unchanged and no Docker container IDs were tracked. All final-4
report paths and final-4 scratch paths were absent; hooks were absent and
`graphify-out/graph.json merge=graphify` was registered. The live Docker exact-
label query was deliberately deferred to Step 19 and was not run.
After reviewed code HEAD `59a1fc3`, only this docs-only review record changes the prospective measured HEAD; the final narrow wording check passed. Graphify remains deferred under the approved Task 9 ruling. No Docker, fixture C, final-4 command, GO/KILL decision, or status publication ran in Step 18.
The plan SHA-256 recorded at Step 18 was
`beeb902e58040e71c8ed8818a3b624d7e594ba9d74ba5de9554670a4f3039e06`.

### Final-4 evidence and GO decision (2026-08-27)

The exact final-4 command ran once at measured commit
`8b881caa3d355b3d488a1a8b0834b8f91ede51df`, exited 0, and printed
the exact terminal line `PowerScope week-one gate decision: GO`. This is the authoritative valid attempt; its
label and output prefix are consumed and must not be rerun. The four report
hashes are:

- `docs/benchmarks/results/2026-08-27-week-one-gate-final-4-a.txt` — `4c9beb92284b9747cdc8adb8c8e78d2e78ee259e431bc004c44c9a3632414dc0`
- `docs/benchmarks/results/2026-08-27-week-one-gate-final-4-b.txt` — `0e5924dec2b4b68102d8c0b9e91455eccfe8879b80670be2aa934822ea91cd59`
- `docs/benchmarks/results/2026-08-27-week-one-gate-final-4-c.txt` — `f499b945992d554a25c8e575f385563e490d3138776a8a363cbb0557fca1b27a`
- `docs/benchmarks/results/2026-08-27-week-one-gate-final-4-decision.txt` — `aeb8dc5dab2c5e5d291ab08dd05c17eefbb95664b1cc17fd5b29f55ae69173b9`

Fixture A was `COMPLETE`/`PASS` with 1/1 gated row, worst gated droop error
`3.610358e-5 V`, and worst gated time error `0.670 ps`. Fixture B was
`COMPLETE`/`PASS` with 100 rows and 49/49 gated rows passing, worst gated
droop error `1.035370e-5 V`, and worst gated time error `0.990 ps`. Fixture C
was `COMPLETE`/`PASS` through all 11 phases and the binding gate: reference
`1.200000000e-3 V`, Droop `1.195623234e-3 V`, absolute error
`4.376765867e-6 V`, percentage error `0.364730489%`, and tolerance
`2.400000000e-5 V`. Docker recorded 4 attempts, 4 completions, and 3
cidfiles; receipts were valid, owned containers were 0, cleanup was not
required, all recorded IDs were absent, and the exact label set was empty.

A fresh independent `gpt-5.6-sol` high-effort evidence review approved the
result with no Critical, Important, or Minor findings. The GO supports only
the narrow claim that, with frozen inputs, Droop matches the reference
tools within the frozen limits on the three frozen networks. The stimulus is
not validated as real-chip behavior; no general accuracy, speed, scale, or
signoff claim is made; fixture C is static and does not establish real-design
transient behavior; Droop and PDNSim share `write_pg_spice` extraction;
and only one frozen `Node_*` worst-drop scalar is gated, with per-instance
values diagnostic. Final-1, final-2, and final-3 remain non-authoritative
`INVALID` audit evidence. Steps 4–6 are complete; the approved evidence and
status commit is `07e8db126f3df5e538e968188044a767661ee2a0` (`docs: publish
week one gate decision`). Graphify's final self-consistency refresh made
`graphify-out/graph.json`, `manifest.json`, `GRAPH_REPORT.md`, and `graph.html`
describe the approved tree; its health diagnostic found zero missing,
dangling, self-loop, or collapsed edges; the required query found the Final-4
Mechanical GO Decision, Final-4 Fixture A Evidence, Week-One Gate Status, and
Task 9 Evidence Publication nodes; and check-update reported no pending
changes before this factual edit. Post-commit and post-checkout hooks are
installed, and the merge driver remains registered. Final verification passed
`cargo fmt --check`; fresh `cargo test --all-targets --quiet` passed groups
152, 3, and 72 with 2 ignored tests; 1 and 52 with 1 ignored test; 13; and
173; `git diff --check`; and exact A/B/C/decision hash checks.

**Do not build the heatmap, the web UI, or the thermal layer during week 1.** They cannot rescue a solver that is wrong, and building them early is how the gate becomes a suggestion.

**Resolved 2026-08-24: pulse timing order.** The parser regression checks the
`PULSE` order (`delay rise fall width period`) and waveform values that separate
`fall` from `width`. The transient tests evaluate the pulse over the full 1.5 ns
window, so they catch the timing-order bug that a DC-only check on the 400 ps
peak-current plateau could miss.

---

# Scope

## In scope for v1 (10–12 weeks, after the gate passes)

- Resistive–capacitive PDN extracted from one OpenROAD design.
- Piecewise current stimuli derived from switching activity plus characterized cell data.
- An implicit transient solver.
- Static-limit comparison against PDNSim.
- SPICE comparison on small subgrids.
- A browser heatmap with time scrubbing and waveform drill-down.
- A coarse **one-way** thermal solve — electrical result feeds thermal, thermal does not feed back — added only after the electrical path passes its gate.

## Explicitly out of scope for v1

Adding any of these before v1 ships is scope creep and must be refused:

- **Two-way electro-thermal coupling.** (Claude originally proposed it; Codex objected; Claude conceded. Coupling before electrical validation multiplies unknowns and destroys the oracle.)
- Inductance (RLC) — resistive/capacitive only.
- Statistical or process variation.
- GPU or WebGPU acceleration of the solve. Earned only after a correct CPU baseline exists.
- Million-node scale claims. Get it correct small first.
- ML surrogate models for fast screening.

---

# Technical approach

## The solve

1. **Extract** the PDN from LEF/DEF via OpenDB into a resistor–capacitor network. Nodes are grid points; conductances come from metal geometry and via resistance.
2. **Stamp** the network into a Modified Nodal Analysis (MNA) system — a large sparse matrix equation.
3. **Step** forward in time with an implicit method (backward Euler for v1 — unconditionally stable, first-order). The capacitive term becomes a conductance plus a history current source at each step; with a fixed timestep the matrix is factored once and re-solved each step.
4. **Solve** each timestep with a sparse direct factorization for v1. Iterative solvers (preconditioned conjugate gradient, algebraic multigrid) and model-order reduction are scale optimizations for later, not day-1 work.

## The current stimulus — this is the crux

**The stimulus model is where this project is won or lost.** A perfect solver fed invented current waveforms produces confident, precise, meaningless numbers. Every unvalidated assumption here must be written down and surfaced in output, not buried.

The v1 path is to derive per-instance switching activity from simulation, map
it onto placed instance locations, and build current curves from measured cell
data. The next-phase R2 design proposes checking five cells against transistor
simulations first. It uses Liberty for documented cell properties and test
ranges, not as proof of a current curve's shape. Blending measured curves is
the proposed first model; a Liberty-energy value with an assumed pulse remains
a possible later comparison. No current model has passed yet. State plainly
in every report what the stimulus was derived from and what was assumed.

## Validation strategy

There is no commercial golden reference available. Correctness is therefore defined against:

- **ngspice** on grids small enough that its slowness is acceptable — the primary oracle.
- **PDNSim** in the constant-current limit — confirms the extraction and DC path agree with the existing open tool.
- Published benchmark power grids (for example the IBM power grid benchmark suite) as a later external check for accuracy and runtime.

Self-consistency is not validation. A result checked only against your own earlier result proves nothing.

---

# Local environment

## Verified present (2026-08-12)

- `rustc` 1.97.1, `cargo` 1.97.1
- `python3` 3.13.5
- `ngspice` 47, Homebrew, native arm64, built with the KLU direct solver. On `PATH`.
- **OpenROAD** `26Q3-528-g20d2d5c16e`, via the `openroad/orfs:latest` Docker image (`+GPU +GUI +Python`). Not a native binary — see below.
- Hardware: Apple M1 Pro, 8 cores, 32 GiB unified memory, 1 TB SSD

## Verified ABSENT — not blockers

| Tool | Needed for | Status |
|---|---|---|
| `klayout` | Layout inspection | NOT INSTALLED |
| `yosys` | Not needed unless re-running synthesis | NOT INSTALLED |

## How OpenROAD runs here

There is no native macOS/ARM OpenROAD build. It runs from the ORFS container under
`linux/amd64` emulation, wrapped by [`tools/openroad`](tools/openroad) so it can be
called like any other command:

```
./tools/openroad -no_init -exit < script.tcl
```

The wrapper mounts `~/dev` at the same path inside the container, passes the host
`HOME` through, and preserves the working directory, so absolute host paths and `~`
resolve identically inside and outside. Docker must be running.

Verified working on 2026-08-12:

- `ngspice -b` runs a transient RC solve and `meas tran` reports peak and its time.
- OpenROAD exposes the PDNSim commands `analyze_power_grid`, `check_power_grid`, and `set_pdnsim_net_voltage`, plus OpenDB's `read_def` / `read_lef`.
- The container reads the 35 MB cpu-design final DEF through the mount.
- Wrapper startup is ~0.75 s despite emulation.

**Emulated throughput, measured 2026-08-20 on the full 35 MB cpu_top DEF:** LEF+DEF read 4 s, `check_power_grid` 2.6 s, `analyze_power_grid` 9.3 s. 13 s end to end. Emulation is not a bottleneck at this scale.

**PDNSim needs `setRC.tcl`.** The sky130hd tech LEF carries no via resistance, so `analyze_power_grid` aborts with `[ERROR PSM-0021] Resistance map contains invalid values` unless `$PLATFORM_DIR/setRC.tcl` is sourced first. It supplies per-layer sheet resistance and per-via resistance. **Droop's own extractor must consume these same numbers**, or Droop and PDNSim are not solving the same network and the day-4 comparison is meaningless.

## Test vehicle — already available

The user's own 8-bit CPU has a **completed sky130hd OpenROAD flow** at `~/dev/cpu-design/openroad/`:

| Artifact | Path |
|---|---|
| Final DEF (35 MB, ~545k lines) | `work/results/sky130hd/cpu8/base/6_final.def` |
| Final GDS | `work/results/sky130hd/cpu8/base/6_final.gds` |
| Gate-level netlist | `work/results/sky130hd/cpu8/base/6_final.v` |
| Extracted SPICE netlists | `work/results/sky130hd/cpu8/base/*_extracted.cir` |
| Flow config / SDC | `openroad/config.mk`, `openroad/constraint.sdc` |

This is the real design Droop exists to analyze, and the CPU project has an explicit open thread — *"no power delivery, no ESD, no clock distribution"* — that this work addresses.

**Superseded 2026-08-20 by measurement.** This section previously read: *"The full CPU is not the day-4 fixture. Day 4 needs a tiny extracted design... Do not attempt a 545k-line DEF in week 1."* Fixture C is now the whole chip. Two measurements drove the change, and both are recorded in section 9 of the gate contract:

- **Cost is not the problem it was assumed to be.** Under `linux/amd64` emulation the full DEF reads in 4 s, `check_power_grid` takes 2.6 s, and the full static solve takes 9.3 s — 13 s end to end.
- **Cutting a block is not possible, and the workaround would corrupt the gate.** Synthesis flattened the netlist, so DEF instance names carry no hierarchy — a "small block" could only be a geometric window of the die, whose cut edges would need invented voltage sources standing in for the supply feed. A gate failure caused by an invented boundary condition would say nothing about the solver.

The residual emulated-runtime risk this warning existed to manage is now measured and closed.

---

# Technology stack

## Decided

- **Rust** for the solver core. Rationale: the user's Rust depth from Spherra, sparse-numerics ecosystem, and a credible path to WASM for the browser view later.
- **Five-cell input records:** `serde` with derive and `serde_json` parse strict
  named JSON records. Private parsed records are checked before they become
  public read-only records. Existing locked package versions are unchanged.
- Git repository, `main` branch, no remote yet.
- **Faer sparse Cholesky is selected for the fixture-C static backend.** The
  approved fixture-C evidence measures median peak memory of 410,845,184 bytes
  and median factor-plus-solve time of 0.083649166 s. Faer-LU remains an
  eligible diagnostic backend at 482,803,712 bytes and 0.202014749 s. Sprs-LDL
  was numerically eligible but lost at 634,388,480 bytes and 1.384027084 s; it
  was removed from the live dependencies and adapter while its deciding
  measurements remain in the evidence. Faer remains the dependency for the
  existing MNA and transient solver path. This backend selection is not a
  product speed or scale claim.
- **Day-5 runner foundation dependencies:** `sha2` is a production dependency, and `libc` plus `signal-hook` are present for the planned process-group and interruption paths. Tasks 1–2 expose the typed gate outcomes, frozen counts and timeouts, error categories, strict A/B reference and reproduction types, and local comparison state. They do not invoke any outside tool.
- **Day-5 conservative classification:** Task 3 adds exact decimal display intervals, a strict layered parser for fixture-C evidence that preserves frozen phase, binding-row, outer-status, commit, and frozen-hash positions, and typed fixture-state aggregation. Its checked `i128` interval arithmetic returns evidence errors rather than panicking or wrapping on display expansion, common-exponent scaling, absolute-difference, or percentage-multiplication overflow. A displayed fixture-C scalar passes only when every value consistent with its printed rounding is within the frozen inclusive tolerance, and fails only when every such value is above it; any overlap or evidence inconsistency is INVALID. The parser preserves the compact report byte-for-byte for a complete typed PASS or scalar FAIL and for the real one-layer producer early FAIL only after its child status, single commit, actual outer frozen fields, phase transition, order, and unavailable binding all agree. An early FAIL also requires exactly one nonempty portable `failure_reason` and one exact stable `failure_code`, immediately after `failure_phase` in the producer's real header order; the uppercase phase and producer reason category must match. Malformed or inconsistent evidence stays empty and is `CHILD_EVIDENCE_INVALID`; a proven producer early FAIL is `CHILD_REPORTED_INVALID`. Final-4 is now the authoritative valid day-5 attempt and its GO result is recorded below; final-1, final-2, and final-3 remain non-authoritative `INVALID` audit evidence.
- **Day-5 portable evidence foundation:** Task 4 adds public report, report-target, Docker-summary, frozen-hash, validated-container-ID, and A/B fresh/frozen-reproduction-state types; stable portable report renderers; a line-and-token scanner that checks exact sensitive field names and normalized secret suffixes, including when a delimiter is a separate token, and permits only the exact reviewed relative fixture-C scratch paths; and two-phase create-new, sync, and hard-link publication. Reproduction is PASS only after exact fresh/frozen success, FAIL for a mismatch or structural drift, and UNAVAILABLE when the oracle was not available; a later local solve failure retains PASS while the fixture stays INVALID. The publisher neither overwrites nor renames final evidence, preserves partial evidence without a decision if an A/B/C temporary cleanup fails, and on a decision-temp cleanup failure reports successful four-file publication, leaves that private temporary file, and makes a non-fatal best-effort manual-review warning. It does not delete unexpected private temporary files left by a crash. Final-4 produced the authoritative valid GO evidence; final-1, final-2, and final-3 remain non-authoritative `INVALID` audit evidence.
- **Day-5 input and process hardening:** Task 5 rejects every symlink in the fixed `scratch/fixture-c` ancestry before accepting fixture-C input, even when the symlink resolves within the workspace. It retains no-follow directory descriptors and later creates a receipt leaf only with anchored `openat`/`mkdirat`; a changed lexical parent therefore cannot redirect that create into `.git` or a source directory. The Unix runner observes the direct leader with `waitid(..., WNOWAIT)` and does not reap it until the owned group is quiescent, keeping the PGID stable. If a group signal gets `EPERM`, it fails closed without inspecting or signaling numeric member PIDs, then can terminate/reap only the owned direct `Child` through a one-second bounded reap. TERM gets the existing five-second grace and post-SIGKILL confirmation gets a separate five-second bound. Nonblocking output readers cap each stream at 8 MiB, first get a short EOF-drain window, then receive a stop request and join within one second; a cleanup expiry, capture overflow, or escaped pipe holder returns an explicit process error rather than waiting indefinitely. The reviewed process and input hardening now underpins the authoritative final-4 GO; final-1, final-2, and final-3 remain non-authoritative `INVALID` audit evidence.
- **Day-5 Docker ownership containment:** Task 6 permits only the reviewed fixture-child Docker sites, one typed direct control spawn, and the executable `tools/day5/docker` PATH shim. The source guard scans all production code in its runner and binary after structurally removing test modules. The shim accepts only image inspect, frozen input hashing, and two ordered OpenROAD calls; it atomically claims each mode-0700 slot directory, gives Docker a never-precreated `container-id` leaf below it, and verifies the claimed directory identity both before execution and after return before publishing a completion receipt. Receipt collection never returns early before cleanup, and cleanup coalesces cidfile plus exact-label discoveries, treats a confirmed already-absent `--rm` ID as clean, checks every extant label before touching any container, uses five-second stop/kill/remove controls, then proves both the label set and every recorded ID absent. Its fake-Docker tests do not run Docker or fixture C; Task 7's base runner owns the typed launch order and publication.
- **Day-5 Docker containment hardening:** The real-Docker executable is an opaque capability with private path storage; only `run_docker_control` can pass it to the bounded process-group runner. Task 6 exposes no Docker-path getter, conversion, serialization, or environment append operation; the binary canonicalizes and wraps the raw path immediately, and Task 7's base runner supplies a separately reviewed opaque fixed-launch request. `ResolvedDocker` captures one private daemon base environment and both controls and the fixed C shim use it: every inherited `DOCKER_*`, `COMPOSE_*`, and stale `POWERSCOPE_*` name is stripped, both use `LC_ALL=C`, controls retain its captured PATH, and C replaces PATH only with the reviewed child path before adding its exact six entries. Tests inject that environment at the capability boundary instead of mutating process-global state. The control path has a fixed ten-second local timeout, retains the runner's 8 MiB-per-stream capture cap, and rejects timeout, interruption, or SIGKILL-escalation metadata before a parser sees empty output. The runner rejects a pre-recorded interruption before target spawn. After a successful OS spawn it first retains the unreaped leader and immediately records Started state through the post-spawn callback, then performs the second interruption check before taking pipes or starting readers; callback failure cleans and reaps the real child. A resolved Cargo snapshot recheck failure remains NotStarted and is the sole `NOT_STARTED_CARGO_IDENTITY` cause; request validation, pre-spawn interruption, and OS spawn failure remain NotStarted preflight causes. `ResolvedCargo` is non-clone and is consumed into the sole fixed request while Docker and ownership remain available for absence proof or later cleanup. The source audit inventories all non-test production code in the runner and binary, pins the exact request construction, runtime handoff, request execution, fixture process, lower runner, `checked_probe`, and generic process-helper call counts, rejects an execution wrapper or second request, and requires the ignored probe to use one `.arg(...)` and no `.args(...)`. It also requires the common sanitized Docker policy and rejects qualified and aliased `Command` forms, raw real-Docker environment reads, wrappers, generic-runner aliases, and raw pre-wrap path reuse. It accepts absence only from a successful empty exact-ID `container ls` query, never daemon error text. Cleanup rechecks exact ownership before each stop, kill, or remove; proves absence after each action; aggregates diagnostics without skipping later independently proved owners; and always runs the final label plus ID proofs. Its fake tests cover output overflow, process-group timeout/reaping including TERM-trap exit-zero output, all five post-label Cargo identity mutations across exact absence and every uncertain label observation, all three non-identity pre-spawn causes across exact absence and every uncertain label observation, auto-removal races, changed ownership, failure aggregation, and misleading daemon output without live Docker. The Task 7 review revision retains this opaque boundary while changing only its launch-state and safe-publication policy.

- **Day-5 final-4 R1 receipt correction:** The jointly approved narrow correction accepts the observed Docker cidfile bytes at EOF or with one final LF, while keeping the cidfile path regular/non-symlink, requiring exactly 64 lowercase ASCII hex bytes, reading once, making no writes, and leaving `ContainerId::parse` unchanged. It rejects all other lengths, whitespace, control bytes, case variants, prefixes, directories, symlinks, missing files, and unreadable files. The fake Docker test must use `printf '%s'` and still prove the exact four-call/three-cidfile sequence. No Docker shim, receipt, cleanup, label, publication, source guard, frozen input, solver, or threshold changes are allowed. Step 15's tightened raw-byte parser tests, Step 16's production parser correction, and Step 17's receipt compatibility tests and symlink review fix are committed, and the focused parser and receipt checks are green; Step 18's independent review was approved at reviewed code HEAD `59a1fc3` with no Critical, Important, or Minor findings. The final-4 run then produced authoritative valid GO evidence; final-3 remains non-authoritative `INVALID` evidence.

## Deliberately undecided — choose with evidence and record the decision here

- DEF/LEF ingestion path: OpenROAD/OpenDB via a Tcl or Python script emitting an intermediate format, versus a native Rust parser. **Prefer emitting an intermediate format from OpenDB** — writing a DEF parser is a multi-week detour that produces no power-integrity insight.
- Front-end stack for the heatmap. Not needed until after the gate.

---

# Open questions for the user

Do not guess these. Surface them at the right moment rather than blocking on them all at once.

1. ~~**Does the gate date depend on the OpenROAD install?**~~ **Resolved 2026-08-12.** OpenROAD runs via the ORFS container with PDNSim available, so the day-4 PDNSim comparison is not blocked and the gate date does not need re-planning. The residual emulated-runtime risk was measured on the whole `cpu_top` design and is closed for this day-4 run: LEF+DEF read 4 s, `check_power_grid` 2.6 s, and the full static solve 9.3 s, 13 s end to end.
2. **Public or private repository?** Upstream OpenROAD usability is one of the four things that would elevate this above integration work, which argues for public — but that is the user's call.
3. ~~**Is a small dedicated test design worth producing?**~~ **Resolved 2026-08-20.** The user chose the existing CPU. It is used **whole**, not cut down — see the conflict note below.
4. ~~**Approve the full five-cell design?**~~ **Resolved 2026-08-28.** The user
   accepted the written R2 design and requested its implementation plan.
   Numerical pass limits and the final test run still require a separate
   review and explicit user approval before test references are generated.

---

# Required development workflow

The user's global conventions in `~/.claude/CLAUDE.md` apply in full. The load-bearing ones here:

## Before work

- Query the chronicle vault: `~/dev/chroniclekit/scripts/recall.py file <paths>` and `decisions "<topic>"`. This project's ideation is logged; past sessions may already record decisions.
- Check graph freshness against `git log -1` before trusting `graphify-out/`.
- Use the Git-ignored `.worktrees/` directory for isolated local feature work.
- For substantive or ambiguous work, write or update a spec in `docs/superpowers/specs/` before writing code.

## During work

- **Test-driven development.** The gate is a measurement harness; build it as testable code, not as a script that prints numbers.
- Never edit a file while it is producing evidence. Measurements run from a clean tree.
- Record caveats as you find them rather than patching them silently — the Spherra sessions did this well and it is why its evidence is trustworthy.
- The two fixture-C symlink preflight tests must create their shared ignored
  `scratch/fixture-c` parent themselves. Their cleanup remains limited to each
  test's unique link and real directory; the cold-worktree check removes the
  empty shared parent with non-recursive `rmdir`.
- Future fixture-C receipt creation must go through Task 5's retained
  no-follow scratch-directory anchor. Do not replace it with a lexical-path
  `mkdir` or follow a symlink after preflight; a swapped ancestor must fail
  safely rather than redirect a create into Git metadata or tracked source.

## Reviews

- Substantive implementation and architecture work requires **independent review by an agent that did not write the code**. Default reviewer: Codex `gpt-5.6-sol` at high effort.
- Bounded or repeatable work delegates to `gpt-5.6-luna` at max effort; broader work to `gpt-5.6-terra`.
- Treat Codex as a peer reviewer, not an authority. On unresolved disagreement, report it to the user rather than presenting a draft neither agent endorses.
- **Skip independent review for trivial docs-only or cosmetic changes.**

## After every change

- Update this file.
- Refresh the Graphify graph — but for substantive reviewed work, hold the refresh until independent review has approved and the fix loop is closed.
- During day-5 implementation, Graphify's `post-commit` and `post-checkout`
  hooks were intentionally absent so they could not refresh an unreviewed
  tree. That restriction ended when Task 9 Step 4 completed: the post-review
  incremental refresh is recorded above, both hooks are installed, and
  `graphify-out/graph.json merge=graphify` remains registered in
  `.gitattributes`.
- Measurement artifacts belong in `docs/benchmarks/results/` with the fixture hash and reproducible parameters. **Strip absolute paths and session UUIDs before committing** — a Spherra session was bitten by this.

## Definition of done for any task

1. The work matches an approved spec, or the spec was updated first.
2. Tests pass from a clean checkout, and the command and output are recorded.
3. Independent review passed, or the task is documented as trivial.
4. This guide and the graph reflect the change.
5. Claims are backed by measurements that exist in the repository. No unverified success claims.

---

# Provenance

Droop was selected on 2026-08-11 from a joint ideation between Claude (Opus 5) and Codex (gpt-5.6-sol). Each proposed ideas independently, then merged and ranked them against seven user criteria. Thirteen candidates were reduced to three plus one conditional branch. Droop ranked first; Codex signed off explicitly.

Full record in [`docs/provenance/`](docs/provenance/): the context brief, both independent idea sets, the convergence brief, the converged shortlist, and the sign-off.

## Ideas that were rejected, and why — do not resurrect these without new evidence

| Rejected | Reason |
|---|---|
| Rust static timing analyzer | OpenTimer already provides parallel, incremental timing with CPPR |
| Certified quantized-inference bounds | arXiv 2605.20868 (May 2026); same vacuous-bounds risk as Spherra |
| PQC primitives on Cortex-M0+ | arXiv 2603.19340 already benchmarked M0+; <3 KiB verify exists |
| Accelerator dataflow explorer | Timeloop / Accelergy / SCALE-Sim; UX is not a moat |
| Fencing right-of-way CV referee | Commercial product plus multiple high-school projects at 89% accuracy |
| RISC-V trace probe, RowHammer lab, UCIe model | Equipment- or partner-gated; no independent oracle secured |

## Live runner-up

**TraceWeaver** — trace-mined hardware assertions that must survive formal proof, 8–10 weeks, no hardware required. This is the pre-agreed destination if Droop's gate fails. Details in `docs/provenance/converged.md`.

## Unresolved disagreement carried into this project

Claude and Codex did not resolve whether Droop is a research contribution or an integration contribution. Codex's position — accepted for now — is that transient solvers already exist, so the contribution must emerge from validated stimulus, explainable error, speed/scale, or upstream usability. **Revisit this honestly once real measurements exist, and update the positioning section above to match what was actually achieved.**
