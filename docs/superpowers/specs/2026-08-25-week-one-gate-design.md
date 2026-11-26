# PowerScope Day-5 Week-One Gate Design

Status: jointly approved and implemented final-4 R1 corrective revision; the one-shot final-4 run produced authoritative `GO` evidence after independent evidence review. The design implements, but does not amend, docs/superpowers/specs/2026-08-20-gate-contract.md. Final-1, final-2, and final-3 remain non-authoritative `INVALID` audit evidence; final-4 is consumed and must not be rerun.

## 1. Goal

Run the complete frozen A/B/C gate from one clean committed checkout, regenerate every outside reference with the pinned tools, publish every comparison, and make the week-one project decision without human judgment.

A valid completed run has only two project outcomes:
- GO: every gated A and B row passes both frozen limits and fixture C passes its frozen scalar limit.
- KILL: all inputs, tool identities, reference runs, and comparison outputs are complete and valid, but at least one frozen criterion fails.

INVALID is a run state, not a third project outcome. It means a dirty tree, wrong tool, changed frozen input, missing reference, incomplete coverage, failed outside process, malformed evidence, or other condition prevented a valid measurement. INVALID exits nonzero, publishes all evidence that was safely available, and requires a new clean run. It must never be reported as KILL because it did not measure the frozen criterion completely.

## 2. Frozen authority and non-goals

The frozen contract remains the sole authority for fixtures, supported elements, 1 ps step, 1500 ps window, ngspice method and version, gated-node rule, droop limits, timing limit, fixture-C operating point, and the final all-pass rule.

This work must not:
- edit any frozen fixture, fixtures/gate-reference.txt, or the frozen contract;
- change a tolerance, compared node, operating point, numerical method, backend rule, or reference tool;
- build UI, thermal, stimulus-model, speed, or scale features;
- claim real-chip transient accuracy, signoff quality, independent physical extraction validation, speed, or scale;
- broadly move or refactor the proven fixture-C harness.

The runner records and verifies these SHA-256 identities, mechanically rechecked from the frozen files on 2026-08-25:
- gate contract: f68bfd551e7a5aad8268f5162a011efe3e3f4b2dd6b0b27866432f7b38d79a7a
- fixture A: 6d4ca1eb85fd2002e9b0062379a64eb00800b258d01877effd24974e7e6a2e6a
- fixture B: a62ffb6e47adb00b5dc86440793440d0463322e4bc5601920a19aaef02aab3c7
- fixture C analysis: 558a02321abd4b97b5b4c81561ca41f4f33f0ccccf5880bd0a6aa96e0f3a12ae
- frozen reference: f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c

## 3. Chosen structure

Add a small tested Rust library module and a thin Rust binary:
- src/week_one_gate.rs owns fresh ngspice-output parsing, A/B execution and comparison, fixture-C evidence parsing, aggregate decision logic, portable report rendering, and atomic create-new output writes.
- src/bin/week_one_gate.rs owns CLI arguments, clean-checkout preflight, outside-process order, and exit codes.
- src/lib.rs exports the week_one_gate module.
- tests/week_one_gate.rs exercises the live A/B path, Docker shim behavior, process cleanup, no-replace publication, and aggregate behavior.
- tools/day5/docker is a narrow PATH-scoped shim used only by the day-5 fixture-C child. It forwards only to an absolute, executable, already-resolved real Docker path that must not resolve to the shim. It accepts exactly three reviewed argument shapes: the tools/openroad run prefix, the fixture-C input-hash run form, and the fixture-C image-inspect form. The first argument must be run or image; Docker global options before the subcommand, container run/create/start, bare create/start, compose, stack/service, docker-compose, and every other form are rejected before the real Docker executable is called. For either accepted run form, the shim injects exactly one --label org.powerscope.day5.run=<safe-label> and one --cidfile <private-receipt-path> immediately after run, before the already validated fixed prefix and image. It records an atomic private attempt receipt before forwarding and a completion receipt after a zero exit. The image-inspect form is forwarded unchanged after recording its own receipts. This is deliberately a guard for the current reviewed call inventory, not a general Docker sandbox.
- tools/openroad remains unchanged.
- tests/fixture_c_openroad.rs keeps its measurement logic unchanged. Only the two symlink-safety tests receive self-contained setup for their ignored scratch parent.

The existing tests/transient_vs_ngspice.rs remains the day-3 regression against the checked-in reference. Day 5 does not replace or weaken it.

No serialization dependency is added. Evidence remains stable line-oriented text, matching the existing gate reports. The decision is made from typed in-memory results plus strict parsing of fixture-C evidence, not by loosely scanning prose.

## 4. Clean-checkout preflight and run paths

The documented command is:

PATH=/Users/bhrugusetlur/.cargo/bin:$PATH cargo run --release --bin week_one_gate -- --run-label final-4 --output-prefix docs/benchmarks/results/2026-08-27-week-one-gate-final-4

The displayed PATH prefix is local setup, not evidence text. Initial preflight captures `CARGO` as an OS value before any outside child starts, but does not resolve Cargo then. When the later fixture-C preparation uses that captured value, a present value must be nonempty, absolute, and have the OS-aware Cargo filename (`cargo`, or `cargo.exe` where that is the platform name); it is then validated or the run fails, with no PATH fallback. When it is absent, the runner scans only captured absolute PATH entries and selects the first existing `cargo` candidate; an invalid first existing candidate fails rather than being skipped. It retains two identities: the selected absolute, name-preserving launch path (which may be a `cargo` symlink or proxy) and the canonical executable target with validated file metadata and launch-path symlink identity. It does not replace the launch path with its canonical target.

Before any outside measurement the runner:
1. resolves the repository root;
2. accepts only a non-empty run label made of ASCII letters, digits, period, underscore, and hyphen;
3. accepts only a workspace-relative output prefix whose parent resolves beneath the canonical docs/benchmarks/results directory after existing symlinks are resolved;
4. derives the four concrete A, B, C, and decision target names from that prefix, then requires each target to be absent by lstat, including no symlink leaf;
5. requires git status --porcelain=v1 --untracked-files=all to be empty;
6. records git rev-parse HEAD as the measured commit;
7. verifies the five frozen hashes above;
8. verifies ngspice identity as Homebrew package version 47, a native arm64 Mach-O executable, and a build whose version banner explicitly says Compiled with KLU Direct Linear Solver.
9. captures the `CARGO` selection input described above through an injected `cargo: Option<OsString>` preflight field, without resolving or running Cargo yet.

The preflight may use absolute executable and Homebrew-prefix paths internally, but evidence records only the portable fields package_manager=homebrew, version=47, architecture=arm64, and direct_solver=KLU.

Ignored target and scratch outputs do not affect Git status. The runner does not use git clean and never deletes user data.

Fixture-C raw, compact, and Docker-receipt temporary outputs use three non-nested, ignored paths derived as scratch/fixture-c/day5-<label>-raw, scratch/fixture-c/day5-<label>-c.txt, and scratch/fixture-c/day5-<label>-docker. For the reserved final-4 command they are:
- scratch/fixture-c/day5-final-4-raw
- scratch/fixture-c/day5-final-4-c.txt
- scratch/fixture-c/day5-final-4-docker

All three must be absent after resolving any existing parent symlinks, and each canonical parent must remain inside the workspace's ignored scratch/fixture-c directory. The final four evidence files must also be absent. All writers use create-new temporary files, sync, and atomic no-replace hard links. Ordinary rename is forbidden. Nothing is overwritten.

A run label and output prefix are single-use. After an INVALID attempt, its scratch and evidence artifacts are retained; the next attempt uses a new label and an attempt-specific output prefix. Nothing silently deletes or reuses the prior attempt.

## 5. Baseline clean-worktree test correction

The current ordinary suite has a real cold-checkout failure: symlink-safety tests create leaves below scratch/fixture-c without creating that ignored parent. They pass only after another parallel test happens to create it.

Each affected test will create scratch/fixture-c with create_dir_all before creating its own unique leaf. Tests remove only their unique file or directory, never the shared parent. This changes no fixture-C production behavior.

The red check runs the affected test alone with the parent absent and observes the current failure. The green check repeats the isolated test and the full suite from a cold worktree.

## 6. Fresh A and B references

The runner launches ngspice -b sequentially on the exact frozen A and B netlists and captures stdout and stderr without creating a tracked file. Each child runs in its own isolated process group so its timeout cleanup cannot target the runner or the other fixture.

The parser:
- accepts only successful child status;
- requires the pinned version identity already checked by preflight;
- accepts only measurement rows shaped as vmin = value at= time for A and vmin_row_column = value at= time for B;
- rejects duplicate names, unknown measurement names, malformed or non-finite values, missing time fields, and incomplete coverage;
- requires exactly n1 for A and all n0_0 through n9_9 for B;
- derives reference droop from the exact 1.8 V rail and the fresh minimum;
- preserves fresh peak time at full f64 precision in picoseconds.

The runner also parses the A/B declarations in fixtures/gate-reference.txt. Day 5 reads this file but never rewrites it. Its new parser is separate from the existing day-3 integration-test parser; both independently enforce the same frozen row structure, but neither calls or changes the other. Fresh ngspice minimum-voltage and peak-time values must equal the parsed frozen declarations for every node. Minimum voltage is compared in volts and peak time is compared in seconds, exactly as both decimal tokens appear in ngspice stdout and the frozen reference header declares through the hash-locked columns v_min_V and t_peak_s. Each token is independently parsed to f64 and compared before any unit conversion or arithmetic; there is no rounding, epsilon, source-text comparison, or picosecond multiplication in this identity check. Only after identity passes is the fresh seconds value multiplied by 1e12 for ReferenceMetric. A read-only check run on 2026-08-25 against Homebrew ngspice 47 matched all 101 of 101 live A/B rows exactly to the frozen declarations: 202 decimal tokens, one minimum-voltage token and one peak-time token per row. The implementation test reruns every frozen A/B row through this rule and proves those tokens still round-trip to the same f64 values. A difference makes the attempt INVALID, not KILL, because the pinned reference run did not reproduce the frozen oracle. This is an identity check, not a new tolerance and not a solver gate. Every differing fresh/frozen node is rendered with both minimum-voltage and peak-time values in the A or B diagnostic report.

PowerScope then parses each same frozen netlist, runs TransientSolver with GATE_CONFIG, and calls the existing compare_fixture function with the fresh ngspice ReferenceMetric rows. It derives the gated set from the frozen 10%-of-peak rule through the existing comparison code, then asserts the frozen-fixture result is 1 of 1 rows for A and 49 of 100 for B. A count drift is INVALID rather than a changed rule. It retains every row, including passing and informational rows.

## 7. Fresh fixture C reference and solve

After both A/B attempts have finished in memory, whether PASS, FAIL, or INVALID, and before any tracked evidence is written, the source tree must still be clean. The runner checks Git status a second time. A valid clean tree proceeds to fixture C even when A or B is already INVALID or has a valid gated failure, so the final attempt publishes every measurement that can still be made safely.

Before changing PATH or deriving an ownership label, the runner resolves opaque `ResolvedCargo`, real Docker, and the required one-entry shim from the captured preflight inputs. Cargo/Docker/shim resolution failure therefore has no label and uses the existing vacuous no-label safe-INVALID policy. Only after all three succeed does it read 16 bytes from /dev/urandom to create a 128-bit lowercase-hex attempt token, derive the exact ownership label `org.powerscope.day5.run=<run-label>.<attempt-token>`, require that no running or stopped container already has that full value, and create a private ignored receipt directory. It then launches fixture C with the repository's tools/day5 directory first on the child-only PATH. The shim receives the real executable, full ownership label value, and the existing absolute private receipt directory through POWERSCOPE_REAL_DOCKER, POWERSCOPE_DAY5_DOCKER_LABEL, and POWERSCOPE_DAY5_DOCKER_RECEIPTS. The attempt token is not a secret, but it stays in ignored scratch and is never written to tracked evidence. Failure to read exactly 16 random bytes is INVALID before fixture-C outside work.

The reviewed current inventory has three argument shapes and four expected successful invocations:
- tools/openroad invokes docker run twice, once for the OpenROAD version probe and once for the export. The shim requires first argument run followed by the exact fixed tools/openroad option order: --rm -i --platform linux/amd64, the current HOME/dev bind mount, current HOME environment, current working directory, openroad/orfs:latest, and the fixed OpenROAD executable. Only the OpenROAD arguments after that executable may vary.
- verify_container_input_hashes invokes docker run once. The shim requires the exact fixed order run --rm --platform linux/amd64 --entrypoint /bin/sh openroad/orfs:latest -c followed by exactly one shell-command argument equal to the four frozen input paths rendered by the current harness.
- verify_container_digest invokes docker image inspect once. The shim requires these exact argument tokens: image, inspect, --format, {{index .RepoDigests 0}}, and openroad/orfs:latest. The quote characters used in Rust source are not part of the format token.

No Docker global option may precede run or image. The shim pattern-matches tokens by position and value; it does not guess where a subcommand or image begins. An accepted run receives the full ownership label and a unique cidfile immediately after run.

A pre-implementation audit and committed guard test maintain two separate inventories:
- Fixture-child inventory: exactly the current two Command::new("docker") sites plus the tools/openroad exec docker run site, in the fixed order image inspect, input-hash run, OpenROAD version run, then OpenROAD export run. These calls must resolve docker through the child PATH and may not contain an absolute Docker path, docker-compose, or any other launch.
- Day-5 control inventory: the shim may forward only the three accepted child shapes to POWERSCOPE_REAL_DOCKER. The runner may call that same absolute path only with these exact control forms: container ls --all --quiet --filter label=<full-ownership-label>; container inspect --format {{index .Config.Labels "org.powerscope.day5.run"}} <container-id>; container stop --time 5 <container-id>; container kill <container-id>; container rm --force <container-id>; and container inspect <container-id> for final absence, where only the validated label value and validated Docker container ID tokens vary.

Every control call is built from a fixed argument array, never a shell string. Any inventory, order, or fixed-prefix change must update the guard and receive review before a day-5 run. The runner records the clean commit that was reviewed. The source guard must permit exactly one production direct Cargo process construction, at the opaque fixed fixture-C launch boundary, and reject every additional production Cargo process construction or helper/wrapper that can launch Cargo. It must separately pin the named `#[cfg(test)]` real-machine Cargo identity version probe described below; that test-only probe is not a production fixture-C launch. This source guard covers the current tracked implementation; the design makes no claim that it can detect arbitrary Docker or Cargo execution assembled dynamically by future code.

`FixtureCInputs` owns a private opaque `ResolvedCargo` capability, not a Cargo `PathBuf` or a resolved executable getter. It exposes only the fixed recheck-and-launch operation to the one fixture-C launch request. Resolution records an exact identity snapshot without running or probing Cargo: (1) `symlink_metadata` for the selected launch path, including file type and, on Unix, device, inode, length, mode, mtime seconds, mtime nanoseconds, ctime seconds, and ctime nanoseconds; (2) the raw `read_link` target when that path is a symlink, otherwise an explicit no-link value; (3) the canonical target path; and (4) `metadata` for that canonical target with the same Unix fields. Resolution requires an allowed launch file type (regular file or symlink), a canonical target that is a regular executable file, and every required metadata read to succeed.

Immediately before the sole fixture-C host spawn, `ResolvedCargo` reads the same launch-path and canonical-target snapshot again and requires exact equality, including the raw symlink target and every listed metadata field; it also repeats the allowed-file-type, regular-file, and execute-permission checks. This recheck occurs after label derivation. A retargeted, removed, non-executable, metadata-changed, or symlink-identity-changed path is a NotStarted INVALID before spawn. The runner must then successfully re-query that exact derived label and prove it empty before it can use the safe NotStarted publication path; label-query failure, a match, or any ownership/cleanup uncertainty publishes nothing. A publishable recheck failure still requires final source identity, target vacancy, portability, full A/B group reaping, and cleanup/ownership trust. This detects every observed identity change and fails closed, but does not claim kernel-atomic protection against an adversarial local filesystem race after the last check. Only after that exact recheck does it execute the original name-preserving launch path, with file stem `cargo` as `argv[0]`, the existing exact Cargo argv, and the workspace current directory. It does not special-case rustup, launch the canonical target with a forced argv0, shell out to probe Cargo, alter or add child environment entries, change the solver or Docker path, or change frozen inputs.

The runner then launches the existing ignored fixture-C test as a child:

POWERSCOPE_FIXTURE_C_RAW_DIR=scratch/fixture-c/day5-final-4-raw
POWERSCOPE_FIXTURE_C_EVIDENCE=scratch/fixture-c/day5-final-4-c.txt
POWERSCOPE_DAY5_DOCKER_LABEL=final-4.<32-hex-attempt-token>
POWERSCOPE_DAY5_DOCKER_RECEIPTS=<absolute-private-receipts-directory>
POWERSCOPE_REAL_DOCKER=<absolute-real-docker-path>
PATH=<workspace>/tools/day5:<original-path>
cargo test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture

The existing harness remains authoritative for clean-tree verification, container and OpenROAD identity, host and container input hashes, fresh PDNSim execution, OpenDB/write_pg_spice export, solver benchmark, numerical checks, full PowerScope static solve, compact evidence, and the frozen scalar comparison.

Preflight requires tools/day5 to contain exactly one entry, the tracked executable docker shim, and validates POWERSCOPE_REAL_DOCKER as an absolute executable path whose canonical file is not the shim. It also requires a new, workspace-relative ignored receipt directory. The safe run-label charset in section 4 is the allowed Docker-label value charset; changing one requires changing and reviewing the other.

The C child runs in its own process group with a 45-minute outer timeout. Fresh A and B ngspice children each have a 5-minute timeout. There is no additional global deadline; external children therefore have a combined ceiling of 55 minutes, plus local parsing, solving, and finalization time. These are operational hang limits, not gate thresholds: a timeout is INVALID, never KILL. On timeout the runner sends SIGTERM to the isolated host process group, waits up to five seconds, and sends SIGKILL if any member remains. On every normal exit, nonzero exit, spawn error after a container could start, interruption, or timeout, the runner first stops and reaps the host process group. It then reads every validated cidfile from the private receipts and uses the real Docker executable to enumerate every running or stopped container carrying the exact full ownership label. Cleanup considers the union of those two container-ID sets. Before any stop, kill, or removal, it inspects that container's ownership-label value and requires an exact match to this run's full value. A cidfile ID with a different or missing value is never touched; it makes safe cleanup unprovable, so the run publishes no tracked evidence. For an owned container the runner uses Docker stop with a five-second grace, then Docker kill and Docker rm --force as needed. It re-queries every recorded ID and the full label and requires both sets to be empty. This cidfile set is independent of label lookup and therefore still identifies a current reviewed run container if label-based lookup returns nothing. The high-entropy token prevents two worktrees using the same human run label from sharing ownership. The runner records only counts and whether cleanup was required, never local IDs or the attempt token.

A fixture-C child accepted as either a complete C pass or a valid scalar C failure must produce exactly four completed call receipts: two tools/openroad runs, one input-hash run, and one image inspect; the run receipts must also account for exactly three valid cidfiles in total. The fixed call order is image inspect, input-hash run, OpenROAD version run, then OpenROAD export run. A fixture-C child that fails before a complete scalar comparison may have only a strict prefix of that sequence, but any rejected form, duplicate kind beyond the allowed counts, malformed receipt, missing cidfile after a reported successful run, or receipt/child-status inconsistency makes the attempt INVALID. The runner still performs union cleanup. If the source inventory guard fails before launch, no outside work begins. If after launch the host group cannot be reaped, any recorded container ID cannot be proven absent, or the exact label cannot be queried, the runner stops without publishing tracked evidence because outside work may still be changing scratch artifacts.

When the C child exits normally, the day-5 runner requires its compact evidence to exist even on failure. Its parser follows the approved two-layer report grammar rather than treating repeated keys as accidental duplicates. It requires:
- exactly one outer status line;
- exactly two measured_commit_sha lines, one from the compact harness context and one from the embedded scalar report, both equal to the recorded commit;
- exactly the approved four frozen-reference identity fields: input_hashes_gate_reference, manifest_input_sha256_gate_reference, frozen_reference_sha256, and input_hashes.gate_reference, all equal to section 2's frozen-reference SHA-256 f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c. This exact four-field grammar is observed in the approved 2026-08-24 fixture-C report at lines 9, 39, 171, and 175;
- exactly one summary binding_gate line containing only PASS, FAIL, or UNAVAILABLE;
- exactly one detailed scalar binding_gate row when comparison reached the gate, carrying reference, PowerScope, absolute error, percentage error, and tolerance;
- exactly one status line for every approved fixture-C phase.

The summary and detailed binding verdicts must agree. The detailed row must carry the exact frozen reference-drop token 1.200000000e-3 V and tolerance token 2.400000000e-5 V. Because the approved child report prints rounded scientific-decimal fields, the runner does not pretend those tokens are unrounded. For each printed PowerScope-drop, absolute-error, and percentage-error token, it constructs the decimal rounding interval implied by half of the last displayed unit. From the frozen exact reference and the PowerScope-drop interval it derives possible absolute-error values, then intersects them with the printed absolute-error interval and the absolute-error interval implied by the printed percentage. The intersection must be non-empty, so one common error range is consistent with all three printed values. The frozen inclusive limit is applied to that common interval: PASS when interval.upper <= tolerance, FAIL when interval.lower > tolerance, and INVALID otherwise. A PASS summary requires the entire common interval and the detailed verdict to pass. A FAIL summary is a valid scalar failure only when the entire common interval and detailed verdict fail and complete comparison/gate phases exist. Any reference, tolerance, interval-overlap, or verdict disagreement is INVALID. UNAVAILABLE cannot carry a detailed row. Any unexpected count, conflicting repeated value, missing required field, or extra binding row makes the attempt INVALID.

The runner carries this typed, portable fixture-C classification through report preparation:

```rust
enum FixtureCFailureClass {
    None,
    NotStartedPreflight,
    NotStartedCargoIdentity,
    ChildReportedInvalid,
    ChildEvidenceInvalid,
    ChildTimeout,
    ChildTimeoutForced,
    ChildInterrupted,
    ChildInterruptedForced,
    ChildForcedTermination,
}

impl FixtureCFailureClass {
    const fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::NotStartedPreflight => "NOT_STARTED_PREFLIGHT",
            Self::NotStartedCargoIdentity => "NOT_STARTED_CARGO_IDENTITY",
            Self::ChildReportedInvalid => "CHILD_REPORTED_INVALID",
            Self::ChildEvidenceInvalid => "CHILD_EVIDENCE_INVALID",
            Self::ChildTimeout => "CHILD_TIMEOUT",
            Self::ChildTimeoutForced => "CHILD_TIMEOUT_FORCED",
            Self::ChildInterrupted => "CHILD_INTERRUPTED",
            Self::ChildInterruptedForced => "CHILD_INTERRUPTED_FORCED",
            Self::ChildForcedTermination => "CHILD_FORCED_TERMINATION",
        }
    }
}
```

Classification is deterministic from the typed C launch state and `ProcessOutput`, never raw child text. A valid complete C pass or scalar C failure is `NONE`. A prelaunch failure is `NOT_STARTED_PREFLIGHT`, except the observed post-label `ResolvedCargo` snapshot-recheck failure, which is `NOT_STARTED_CARGO_IDENTITY`. After a Started child is reaped with proven host reap, timeout takes precedence (`CHILD_TIMEOUT` or `CHILD_TIMEOUT_FORCED` when SIGKILL was required), then interruption (`CHILD_INTERRUPTED` or `CHILD_INTERRUPTED_FORCED`), then any other forced termination (`CHILD_FORCED_TERMINATION`). Otherwise a byte-for-byte compact report that parses as INVALID is `CHILD_REPORTED_INVALID`; a missing, unparsable, inconsistent, or child-status-inconsistent compact report is `CHILD_EVIDENCE_INVALID`. A process-runner error without proven host reap publishes nothing, even if Docker cleanup later succeeds.

Classification:
- status PASS, child success, all phases PASS, and binding_gate PASS is a complete C pass.
- complete comparison and gate phases with binding_gate FAIL is a valid C gate failure; section 9 alone combines it with A/B states to choose the whole-run result.
- a missing/malformed report, inconsistent child status, commit/hash mismatch, NOT_RUN phase needed for the gate, or failure before a complete scalar comparison makes the attempt INVALID.

When the compact C evidence exists and parses, it is copied byte-for-byte to the final C report. The approved shared-extraction and single-scalar caveats remain present. Every newly rendered portable C wrapper has status INVALID and `failure_code=<FixtureCFailureClass::as_str()>` for its class-specific stable uppercase code; it never copies raw child output that may contain absolute paths or process identifiers. A copied parseable compact INVALID report is not wrapped or altered and has class `CHILD_REPORTED_INVALID` in the decision report. Relative workspace scratch paths already rendered by the approved C harness are permitted evidence and are not stripped.

## 8. Reports and decision

After fixture C is fully stopped and both label-based and cidfile-based container cleanup are confirmed, the runner performs the final source check: git status --porcelain=v1 --untracked-files=all must still be empty and git rev-parse HEAD must still equal the recorded commit. A tracked edit or HEAD change at any time during measurement makes the attempt INVALID. On this failure, the runner preserves only ignored scratch diagnostics and publishes no tracked A/B/C/decision files, because the measured source tree no longer has trustworthy identity.

The runner prepares four final files only after every possible measurement has finished. Immediately before publication it repeats the occupied-target check for all four names. Each complete temporary file is synced and then published with atomic no-replace hard-link semantics, matching the existing fixture-C writer; ordinary rename is forbidden because it could overwrite a concurrent creator:
- 2026-08-27-week-one-gate-final-4-a.txt
- 2026-08-27-week-one-gate-final-4-b.txt
- 2026-08-27-week-one-gate-final-4-c.txt
- 2026-08-27-week-one-gate-final-4-decision.txt

Those names are the reserved final-4 prefix. The separate final-1, final-2, and final-3 audit names remain non-authoritative evidence and are never reused. If final-4 publishes INVALID evidence or cannot publish, its label and prefix are consumed. README.md and AGENTS.md cite the exact GO-or-KILL decision path from the valid attempt; no INVALID file is renamed, overwritten, or treated as authoritative.

A and B each contain:
- measured commit, tool identity, frozen input hashes, step and window;
- completeness state COMPLETE or INVALID;
- fresh-reference reproduction status and every fresh/frozen mismatch, if any;
- node count and gated count;
- every comparison row from FixtureComparison.render_report;
- the worst gated droop and time mismatches;
- comparison verdict PASS or FAIL when completeness is COMPLETE, otherwise INVALID.

Before any hard-link publication, the runner mechanically scans all four prepared report byte strings and rejects absolute paths, tagged process IDs, session-like identifiers, local PATH values, and secrets, while permitting only the approved workspace-relative scratch paths. A failed scan is INVALID, exits 1, publishes no tracked file, and preserves only ignored scratch diagnostics. C is the complete fresh compact report from the existing harness, not a summary. Its one Node_* scalar is gated; per-instance values remain diagnostic and are not expanded beyond the already approved compact evidence.

The decision report contains:
- measured commit and run label;
- hashes of the final A, B, and C reports;
- A, B, and C completeness and verdicts;
- `fixture_c_failure_class` for every outcome, including `NONE`;
- the exact rule: GO only if every gated A/B row and the C scalar pass;
- result GO, KILL, or INVALID;
- plain caveats from section 8 of the frozen contract.

Reports contain no absolute paths, process IDs, session IDs, local PATH value, or secrets. The relative scratch paths allowed by section 7 are the only path-valued exception. A/B numeric decisions use their unrounded in-memory values. Fixture C uses the conservative decimal intervals defined in section 7, and a verdict is accepted only when display rounding cannot change it.

Exit codes are stable:
- 0 for GO;
- 2 for KILL;
- 1 for INVALID or runner misuse.

Publication order is A, B, C, then decision. The decision file is linked only after all three fixture reports are present, so a partial set can never look like a completed GO or KILL. If any no-replace link fails, the runner does not delete already linked final files: preserving known evidence is safer than racing a concurrent actor during rollback. Private temporary files live beside their final targets under docs/benchmarks/results so hard links cannot cross filesystems. After each successful link, its private temporary name is unlinked. On publication failure the runner removes only remaining private temporary names, reports INVALID on stderr, exits 1, and requires the next attempt to use a new prefix. The absence of a decision file marks the partial set as incomplete.

If a run becomes INVALID after outside work starts, the runner finishes every remaining safe fixture attempt, writes diagnostic A/B reports, preserves any complete C report or writes the portable C diagnostic wrapper described above, and writes an INVALID decision when it can do so safely. The second source check before C and the final source/HEAD check are explicit exceptions: if either fails, the runner skips remaining outside work as applicable, preserves only ignored scratch diagnostics, and writes no tracked file. Clean preflight or output preflight failure also writes nothing because the source or requested evidence location is not trustworthy or is already occupied.

### Task 7 review revision (2026-08-27)

This jointly approved replacement supersedes any inconsistent Task 7 safe-INVALID
publication statement above.

At runner start C host launch state NotStarted; Started immediately before sole fixed host-side C spawn; Cleaned only after C host group+descendants fully stopped/reaped and union cleanup valid. A NotStarted failure may publish portable A/B/C reports with each attempted fixture retaining recorded PASS/valid FAIL/INVALID, unattempted fixture Invalid and reproduction Unavailable, plus INVALID decision, only after final source, target vacancy, portability, ownership trust, full A/B group reaping, cleanup trust. Ownership is vacuously proven when no label derived. Publishable, non-exhaustive safe conditions include interrupt after fully reaped A/B before next child; random fail/short; Cargo/Docker/shim resolution fail; receipt creation/unsafe permissions; and an observed post-label Cargo identity recheck change after the fresh exact-label absence query succeeds. No child after interrupt; pure checks/render/publish allowed; A/B-invalid continue is subordinate. A NotStarted C path has zero fixture-child Docker calls, zero receipts, and zero owned containers; a derived-label absence query is a runner control, not a fixture-child call. Once label derived, label match/query fail/indeterminate => no publish. Unnamed NotStarted unproven ownership/reap/cleanup => no publish. Started publication requires Cleaned valid cleanup+final source+target+portability; missing/different ownership/uncertainty => no publish. Initial/output preflight, second/final source, occupied target, portability fail => no publish. Diagnostics exclude raw output, local/absolute paths, PATH, PIDs, container IDs, token, secrets/private data. A,B,C,decision order.

Implementation consequences/tests:

- Add private typed CLaunchState, transition before fixed launch call. Pre-A interruption no publish.
- Ensure Cargo/Docker/shim resolution occurs before ownership label derivation so those failures use vacuous no-label proof. Random failure before label. Receipt failure after successful label absence query can publish; query failure cannot.
- Safe pre-C INVALID publication helper must run final identity, preserve attempted A/B verdicts, create typed unattempted states, render/scan/vacancy/publish decision last. Never start child after interruption.
- Started launch-call failure still runs empty-set union cleanup and only publishes if Cleaned proof; Started interruption without cleanup proof no publish.
- Add tests: A completed verdict preserved/B+C unattempted; no-label random publishes; derived-label query failure no publish; full process group reaped; NotStarted interruption; Started interruption cleanup gating; launch-call failure transition; pre-A interruption no publish; tool/shim and receipt hazards classification; all existing cases.
- Add exact-byte report tests for every portable C wrapper and decision `fixture_c_failure_class`, including `NONE`, and scan every rendered class for forbidden data. Preserve a parseable compact INVALID C report byte-for-byte while its decision says `CHILD_REPORTED_INVALID`.
- Update previously wrong tests that expected no publication for safe cases. Preexisting label remains no publish.

## 9. Mechanical decision function

A pure decide function receives typed fixture states.

It returns INVALID if any frozen identity, tool identity, coverage, outside run, report, or required phase is incomplete or inconsistent.

Otherwise it returns KILL if:
- any gated A row fails droop or timing;
- any gated B row fails droop or timing; or
- the fixture-C binding row fails its exact 2 percent limit.

Otherwise it returns GO.

Ungated A/B failures remain published but cannot affect the decision. C per-instance diagnostic differences cannot affect the decision. No mean, retry, waived row, backend timing, or human override exists.

## 10. Test-first work

1. Reproduce the cold-worktree symlink test failure, then make both symlink tests create their own shared parent prerequisite and verify isolated plus full-suite behavior.
2. Add literal ngspice-output parser tests for A, all-name generation for B, duplicates, missing rows, unknown rows, malformed fields, non-finite values, and exact time conversion.
3. Add fresh-vs-frozen identity tests, including one changed minimum and one changed peak time producing INVALID. Derive gated rows through the frozen rule and test that drift from 1 of 1 for A or 49 of 100 for B is INVALID.
4. Add A/B report tests that prove every row is kept and stable ordering is used.
5. Add fixture-C compact-evidence tests for PASS, scalar FAIL, early phase failure, missing binding row, all four reference-hash fields, duplicate fields, wrong commit, and child-status disagreement. Test consistent rounded intervals, inconsistent reported error/percentage intervals, wrong frozen reference or tolerance, pass/fail intervals, an interval wholly at or below tolerance including exact upper-end equality, an interval wholly above tolerance, a boundary-straddling interval, and every summary/detailed verdict disagreement; each disagreement is INVALID.
6. Add pure aggregate tests for GO, each separate KILL cause, INVALID precedence, informational A/B failures, and absent fixture evidence.
7. Add atomic output tests proving create-new temporary behavior, atomic hard-link no-replace publication, a competing creator after preflight, partial-set handling, private-temp cleanup, and portable text.
8. Add process tests proving isolated groups, SIGTERM-to-SIGKILL escalation, whole-group reaping, and timeout classification.
9. Invoke tools/day5/docker against a fake real-Docker executable to prove the exact tools/openroad run form and exact input-hash run form each receive one label and one unique cidfile immediately after run; the exact image-inspect form passes through unchanged; expected attempt/completion receipts are created; and every other argument form fails before forwarding. Test Docker global options, reordered fixed options, wrong images, wrong entrypoints, changed hash commands, create/start, container subcommands, compose, stack/service, docker-compose, and unknown forms as rejections. Require an absolute executable real-Docker path distinct from the shim. Audit all tracked current execution sources and require both exact inventories, the exact four-call order, and every fixed child and control argument shape in section 7. Test receipt counts, the valid full order, every valid early prefix, and rejected duplicate, skipped, reordered, and non-prefix sequences as INVALID. Add concurrent same-run-label tests proving different attempt tokens and ownership checks prevent cross-cleanup, and test that a cidfile container with a missing or different ownership value is never touched and prevents publication. Add union cleanup tests for label-only, cidfile-only, overlapping, zero, one, and several containers, plus missing cidfiles, normal-exit sweeps, and unremovable containers.
10. Add preflight rejection tests for invalid run-label characters, canonical or symlinked output-prefix escape, occupied or symlinked output leaves, dirty trees, changed frozen hashes, wrong ngspice version/architecture/solver identity, an extra tools/day5 entry, unsafe scratch aliases, failure to obtain exactly 16 random bytes, and a real-Docker path that is relative, non-executable, or canonicalizes to the shim.
11. Add portability-scan tests covering absolute paths, tagged process and session identifiers, PATH values, secrets, and the exact permitted relative scratch forms. Add injected second-check and final-check failures proving neither path publishes any tracked A/B/C/decision file.
12. Add an ignored live ngspice integration test for A/B that compares minimum volts and peak seconds before conversion, verifies the Homebrew/native-arm64/KLU identity, exact frozen coverage, fresh-reference reproduction, and the existing PowerScope comparisons. The day-5 runner exercises the same live path directly; the ignored test is invoked explicitly during day-5 verification so an ordinary cargo test does not require this one machine's pinned ngspice build.
13. Keep both live outside-tool integration tests ignored in the ordinary cargo test suite. Run A/B through the explicit live test and runner verification, and run fixture C only through the explicit day-5 command.

## 11. Evidence-run workflow

1. Implement with red-green tests. Do not edit frozen inputs.
2. Run cargo fmt --check, cargo test --all-targets, git diff --check, and the isolated cold-parent regression.
3. Obtain independent substantive review and fix all important findings. The reviewer and Codex must agree that each important finding is resolved; uncertainty is treated conservatively as unresolved, so measurement cannot begin.
4. Commit the approved implementation and verify a clean tree.
5. Run the one day-5 command from that clean commit. No file may be edited while it runs.
6. Verify that exactly the four expected tracked evidence files were created, the final post-measurement status and HEAD checks passed, no container with the exact full day-5 ownership label remains, every recorded container ID is absent, and no absolute paths or session-like identifiers appear.
7. Have an independent reviewer check the full evidence and mechanical classification. The reviewer states whether each finding is measurement-affecting in the task record; Codex verifies that classification. Any disagreement or uncertainty is treated conservatively as measurement-affecting. A measurement-affecting fix invalidates the evidence and requires a new clean committed run; text-only status corrections do not.
8. Only after evidence approval, update README.md and AGENTS.md with GO or KILL and all required caveats.
9. Obtain final approval, refresh Graphify once, verify no pending semantic refresh, and commit the status, evidence, and graph.

### Final-2 audit and prior final-3 correction

The single-use final-2 command ran at reviewed commit `f9b2f66a2c8745c5fe3454268b0b584c3a25c823` and is consumed. Its independently approved, non-authoritative INVALID audit reports are `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-a.txt` (SHA-256 `282a3d806c66a7010700661d631cd70fab11b326ff413d9703747594a468b27c`), `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-b.txt` (`a549fdc49a6a3b5a72743996e5c2ed1b8b3c2ac6ab9d8c55b5ab9226a27d84d8`), `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-c.txt` (`31771dab84631180aad421f416ac9a2d5177287fb754f499fd1c21599174d86a`), and `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-decision.txt` (`090993bd577c29469e4e5f134d57e7fdb70270e455045e23b82989a625763dc8`). A and B passed; C was INVALID before Docker, with zero Docker receipts and zero owned containers.

The diagnosis is that fixture-C Cargo resolution canonicalized the selected Cargo launch path. On this machine the name-preserving Cargo path is a rustup-shaped `cargo` symlink/proxy; invoking its canonical target loses the `cargo` argv0 identity, so fixture C cannot start and produces no compact evidence. This is a launch-identity defect, not a fixture, solver, Docker, or frozen-input result. The final-2 files remain byte-for-byte audit evidence and do not authorize GO or KILL.

The proposed corrective implementation formally amends the completed Task 5 and Task 7 contracts. `PreflightContext` receives injectable `cargo: Option<OsString>` and `InitialPreflight` retains the captured value; production captures it once without resolving Cargo, while tests inject it without changing process-global environment. After A/B and the second source check, `FixtureCInputs` owns an opaque `ResolvedCargo` capability rather than a Cargo `PathBuf`. It holds launch path, canonical target, and snapshots privately and exposes only fixed recheck-and-launch behavior, with no getter, serialization, conversion, general spawn reuse, or child-environment operation.

Cargo/Docker/shim resolution completes before label derivation. Those failures are unnamed NotStarted failures under the existing vacuous ownership policy. In contrast, a pre-spawn Cargo recheck failure happens after label derivation: it is NotStarted, starts no C child, and may publish only after a successful post-failure exact-label absence re-query plus final source, target vacancy, portability, full A/B group reaping, and cleanup/ownership trust. A query failure, match, or uncertainty publishes nothing.

Ordinary, non-live TDD first demonstrates the present rustup-shaped `cargo`-to-fake-rustup symlink failure, then demonstrates actual-child success only when the child sees argv0 file stem `cargo`; an ordinary real-Cargo-shaped fake must also succeed. It covers `CARGO` precedence, invalid-present-CARGO rejection without PATH fallback, invalid-first PATH candidates without skipping, and absolute PATH entries. Actual-child tests prove exact unchanged Cargo argv, workspace cwd, exactly six installed child environment entries with no further child-environment change, and exactly one direct child. Snapshot-mutation tests prove retarget, removal, loss of execute permission, metadata change, and symlink-identity change fail before spawn, with both the publishable proven-absence and no-publication query-failure/match/uncertainty paths. Source-guard tests permit exactly the one production fixed Cargo launch, reject any added production Cargo process, and separately pin the named test-only probe. No live tool, Docker, fixture-C, final gate, Graphify, or hook operation is part of implementation.

Before final-3, run the ignored, `#[cfg(test)]` side-effect-free real-machine `real_machine_name_preserving_cargo_version_probe`: it resolves and rechecks the name-preserving Cargo identity, runs only fixed `--version`, and requires stdout beginning `cargo `. It starts no fixture-C target child, Docker, or fixture-C harness. The source guard pins this named test-only probe separately from the exactly one production Cargo launch. Also run a fake-shim boundary check that proves the unchanged absolute private receipt-directory value reaches the existing shim boundary. These checks do not run Docker or fixture C. The independent pre-final-3 review must also read-only confirm the final-1 attribution: at final-1 HEAD the resolver canonicalized PATH Cargo before C, `21bfbad` did not change that resolver, and final-1/final-2 receipts were empty with raw and compact leaves absent.

That prior correction was approved and implemented, and its single-use final-3 command is now consumed. The final-3 audit record above remains non-authoritative evidence. The next correction is specified below and requires a new joint approval record before implementation.

### Final-4 R1 cidfile-format compatibility correction (2026-08-27)

The final-3 audit commit `a1428e159b817f8156864c10f16b864c14d1186e` and its four published reports remain byte-for-byte unchanged, non-authoritative `INVALID` evidence. The run produced no GO/KILL decision. Its ignored private fixture-C scratch report is not authority. A read-only diagnosis preflight must re-read that scratch report and the private receipt diagnostics and confirm that the parser enumerated every invalidation cause before the next run; this diagnosis preflight does not become evidence and does not alter the old reports. The only observed root cause is that all three cidfiles contained exactly 64 lowercase-hex bytes at EOF with no LF, while `parse_day5_cidfile` required those bytes followed by one LF. No other cause is promoted by this correction.

The correction is intentionally narrow. It may change only `parse_day5_cidfile`, focused parser helpers and tests, factual status documentation, and the final-4 protocol below. The frozen fixtures, solver, thresholds, Docker commands, shim forwarding, child argv/cwd/environment, receipt format, receipt order and count, receipt namespace, cleanup ownership, label checks, publication rules, and source guards remain unchanged. `tools/day5/docker` is not changed and no artifact is normalized or rewritten after Docker returns.

`parse_day5_cidfile` keeps the cidfile path requirement that the path be a regular non-symlink file. It reads the file exactly once and accepts exactly one of these byte forms: exactly 64 ASCII bytes, all in `[0-9a-f]`, ending at EOF; or those same 64 bytes followed by exactly one LF byte at EOF. It strips only that one final LF before constructing the ID. It performs no general whitespace trim. It rejects an empty file, a 12-byte ID, every length at or below 63, a 65-byte all-hex ID, a 128-byte ID, uppercase or mixed-case hex, any non-hex or non-ASCII byte, a leading or embedded LF, CR or CRLF, two LF bytes, spaces or tabs, a `sha256` prefix, NUL or other padding, a directory, a symlink, a missing path, or an unreadable file. `ContainerId::parse` is unchanged; this cidfile reader alone requires the full 64-byte form. The reader makes no writes. Parsing occurs only after the host fixture-C child has been reaped, as in the existing receipt lifecycle.

The fake real-Docker test writes the observed Docker form with `printf '%s'` and runs the full four-call sequence, producing three no-LF cidfiles. A separate test keeps the one-final-LF form green for compatibility. Tests snapshot every accepted file's bytes before and after parsing and prove unchanged bytes. Malformed and empty cidfiles remain INVALID and fail closed. Receipt/order/count, namespace, ownership, label, cleanup, publication, and source-guard tests remain in force, including exact four-call and three-cidfile requirements for a complete scalar comparison.

Before implementation, reserve the exact single-use run label `final-4` and output prefix `docs/benchmarks/results/2026-08-27-week-one-gate-final-4`; the reservation date is 2026-08-27 even if the run happens later. Before the one-shot command, require a clean reviewed HEAD, absent final-4 output and scratch/receipt paths, an absent exact ownership label, absent `post-commit` and `post-checkout` hooks, a registered `graphify-out/graph.json merge=graphify` driver, and an unused label/prefix. The exact command is:

```sh
PATH=/Users/bhrugusetlur/.cargo/bin:$PATH cargo run --release --bin week_one_gate -- --run-label final-4 --output-prefix docs/benchmarks/results/2026-08-27-week-one-gate-final-4
```

It may run once only. Exit 0 is GO, exit 2 is KILL, and exit 1 is INVALID; an INVALID attempt consumes the label and prefix and never authorizes a decision. There is no guaranteed outcome. A later format change must fail closed and receive a new design approval. General whitespace handling, rewriting cidfiles, changing `tools/day5/docker`, changing `ContainerId::parse`, or inferring success from the private final-3 PASS report are rejected alternatives.

The implementation uses red-green tests, then a fresh independent `gpt-5.6-sol` review at high effort. Fixes are test-first and must end in a clean review-record commit before the command runs. Graphify remains deferred under the existing approved Task 9 ruling; no Graphify refresh or hook installation occurs in this correction. Claude Opus returned `APPROVE` with no blocking issues for this exact R1 revision, and Codex independently approved the same unchanged R1 requirements. The exact post-edit design and plan SHA-256 values are recorded in `AGENTS.md`; those hashes describe the approved post-edit files and are not invented before the edits exist.

A KILL result stops PowerScope and directs subsequent project work to TraceWeaver. A GO result permits post-gate v1 planning but proves only the narrow statement in section 8 of the frozen contract.

### Final-4 result and evidence review (2026-08-27)

The exact final-4 command ran once at measured commit
`8b881caa3d355b3d488a1a8b0834b8f91ede51df` and exited 0. The mechanical
decision was `GO`. Fixture A was `COMPLETE`/`PASS` with 1/1 gated row and
worst gated droop and time errors of `3.610358e-5 V` and `0.670 ps`.
Fixture B was `COMPLETE`/`PASS` with 100 rows, 49/49 gated rows passing, and
worst gated droop and time errors of `1.035370e-5 V` and `0.990 ps`.
Fixture C was `COMPLETE`/`PASS` through all 11 phases and its binding gate:
reference `1.200000000e-3 V`, PowerScope `1.195623234e-3 V`, absolute error
`4.376765867e-6 V`, percentage error `0.364730489%`, and tolerance
`2.400000000e-5 V`. Docker evidence had 4 attempts, 4 completions, and 3
cidfiles; receipts were valid, owned containers were 0, cleanup was not
required, recorded IDs were absent, and the exact label set was empty.

A fresh independent `gpt-5.6-sol` high-effort evidence review approved the
four reports and the GO classification with no Critical, Important, or Minor
findings. The reports are `docs/benchmarks/results/2026-08-27-week-one-gate-final-4-a.txt`
(SHA-256 `4c9beb92284b9747cdc8adb8c8e78d2e78ee259e431bc004c44c9a3632414dc0`),
`...-b.txt` (SHA-256
`0e5924dec2b4b68102d8c0b9e91455eccfe8879b80670be2aa934822ea91cd59`),
`...-c.txt` (SHA-256
`f499b945992d554a25c8e575f385563e490d3138776a8a363cbb0557fca1b27a`), and
`...-decision.txt` (SHA-256
`aeb8dc5dab2c5e5d291ab08dd05c17eefbb95664b1cc17fd5b29f55ae69173b9`).

This GO supports only the statement that, with frozen inputs, PowerScope
matches the reference tools within the frozen limits on the three frozen
networks. The stimulus is not validated as real-chip behavior; no general
accuracy, speed, scale, or signoff claim is made. Fixture C is static and
does not validate real-design transient behavior. PowerScope and PDNSim share
OpenROAD `write_pg_spice` extraction, so physical extraction is not
independently validated. Only the one frozen `Node_*` worst-drop scalar is
gated; per-instance values remain diagnostic. Final-4's label and prefix are
consumed, and no rerun is permitted.

## 12. Alternatives rejected

A shell orchestrator plus a small Rust verdict tool was considered. It keeps process order visible, but the frozen contract says the harness is code with tests, shell behavior is harder to unit-test, and it adds a second place for evidence rules. The chosen Rust binary keeps shell use to the documented invocation.

One giant ignored Rust integration test was considered. It offers one cargo test command, but it would duplicate or reach deeply into the 6,000-line fixture-C integration test and makes partial evidence harder to preserve.

Refactoring the fixture-C harness into shared production modules was considered. It would improve reuse, but it is a broad gate-day change to already approved evidence code and is not needed for a trustworthy result.

## 13. Completion condition

The design is implemented only when the clean baseline passes, the new tests pass, a separate reviewer approves the code, a valid clean day-5 run produces all four reports, the evidence reviewer approves the classification, project status matches the evidence without overclaiming, and Graphify is current.

Day 5 is complete only when the valid decision report says GO or KILL. INVALID never completes day 5.
