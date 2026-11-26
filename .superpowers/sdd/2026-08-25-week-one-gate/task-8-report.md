# Task 8 Step 9 report

## Scope

Implemented only the approved final-3 Cargo launch identity correction and the
portable fixture-C failure-class rendering. No Docker, fixture-C test, gate,
Graphify, hook, or ignored real-machine probe ran.

## RED then GREEN

RED: `cargo test --bin week_one_gate
cargo_identity_launches_the_name_preserving_path_with_exact_child_boundary --
--nocapture` failed because the old canonicalized Cargo target did not retain a
`cargo` argv0.

GREEN: the same actual-child test passed after preserving the selected absolute
launch path, snapshotting launch/link/target metadata, and rechecking it before
the single fixed fixture-C spawn. The focused Cargo, failure-class, and source
inventory tests passed. The ignored `real_machine_name_preserving_cargo_version_probe`
was added for Step 10 but was not run.

## Changes

- Initial preflight captures `CARGO`; fixture-C resolution honors valid absolute
  `CARGO` without PATH fallback, otherwise chooses the first existing absolute
  PATH candidate.
- The private Cargo capability holds both the name-preserving launch path and
  its link/canonical identity snapshot. Removal, retargeting, and executable
  changes fail closed before fixture-C launch.
- Fixture-C report and decision rendering now carry every approved stable
  `FixtureCFailureClass`, while valid compact reports remain unchanged.
- The source inventory pins the named ignored test-only Cargo `--version` probe.

## Verification

- `cargo fmt --check`
- `cargo test --bin week_one_gate cargo_identity -- --nocapture`
- `cargo test --test week_one_gate report_fixture_c -- --nocapture`
- `cargo test --test week_one_gate docker_inventory -- --nocapture`
- `cargo test --all-targets --quiet` passed; the intended ignored tests stayed
  ignored.
- `git diff --check`

## Follow-up

Task 8 Step 10 remains required: run the ignored real-machine probe, complete
ordinary verification from a clean tree, obtain fresh independent review, and
record a clean review commit before final-3.

## Fix round 1

RED: `cargo test --test week_one_gate
fixture_c_parser_preserves_a_valid_child_reported_early_invalid -- --nocapture`
failed because the parser discarded a valid child `status=INVALID` report.

GREEN: the parser now retains only the reviewed early INVALID phase prefix as
portable evidence, and the old decision renderer always writes
`fixture_c_failure_class=NONE`. The Cargo recheck is now carried inside the
one-use launch request and executes immediately before the fixed process call.
The source guard also pins the test-only probe's sole `--version` argument and
its `cargo ` stdout assertion. No ignored probe or live tool was run.

## Fix-round verification record

All commands below used `/Users/bhrugusetlur/.cargo/bin/cargo` in the day5-gate
worktree. No ignored test or live tool was invoked.

```text
cargo test --test week_one_gate fixture_c_parser_preserves_a_valid_child_reported_early_invalid -- --nocapture
1 passed; 0 failed; 158 filtered out

cargo test --test week_one_gate report_render_decision -- --nocapture
3 passed; 0 failed; 156 filtered out

cargo test --bin week_one_gate cargo_identity -- --nocapture
2 passed; 0 failed; 65 filtered out

cargo test --test week_one_gate docker_inventory -- --nocapture
8 passed; 0 failed; 151 filtered out

cargo test --all-targets --quiet
ordinary library, fixture-C boundary, bin, and integration target groups passed;
the intended ignored tests remained ignored

git diff --check
passed
```

## Fix round 2

The producer-shaped early `status=FAIL` report with an unavailable binding is
now retained byte-for-byte only after commit, frozen-hash, layer/order, phase,
binding, and child-status checks pass; it maps to `CHILD_REPORTED_INVALID`.
The prior invented `status=INVALID` input is rejected. The opaque fixed launch
request now invokes the Cargo identity recheck immediately before its sole
process call and uses a spawn callback so the runner reaches `Started` only at
that boundary. Focused parser, started-launch, Cargo identity, and source guard
tests passed, followed by `cargo test --all-targets --quiet`; intended ignored
tests stayed ignored. No live tool ran.

## Fix round 3 boundary verification

`cargo test --bin week_one_gate orchestration_started -- --nocapture` passed
3 tests, and `cargo test --all-targets --quiet` passed after the fixed-launch
callback was moved through `run_fixture_c_process` to the process runner's
post-spawn hook. This means a Cargo recheck error, already-recorded
interruption, or spawn failure cannot report a started fixture-C host process.
No ignored or live test ran.

## Fix round 4 — complete Step 9 escalation

Round 4 started from `1ede5ae352bf8f7834123931f95cefcaf69e550b` and
treated its uncommitted binary-test edits as incomplete round-3 work. The
complete round-4 code and tests are committed in
`5023688266cd67a1ae15ff107498f3f2e2905f35`.

### RED evidence

All commands used `/Users/bhrugusetlur/.cargo/bin/cargo` in the day5-gate
worktree.

```text
cargo test --test week_one_gate fixture_c_parser_preserves_the_real_producer_early_failure_bytes -- --nocapture
FAILED: the real one-layer producer report returned an empty portable report

cargo test --quiet --bin week_one_gate cargo_selection_matrix_is_fail_closed_without_process_environment_mutation
FAILED to compile until the OS-aware platform Cargo filename was implemented;
the first executable run then exposed a non-canonical expected symlink target

cargo test --quiet --bin week_one_gate orchestration_post_label
FAILED: the old NotStarted path made three exact-label queries and entered the
cleanup helper; the approved path permits only the initial query plus one fresh
absence query

cargo test --quiet --bin week_one_gate orchestration_fixture_c_failure_classification_and_precedence_matrix_is_exact
FAILED: runner interruption plus required SIGKILL published CHILD_INTERRUPTED
instead of CHILD_INTERRUPTED_FORCED
```

### GREEN changes

- The parser accepts the exact real `render_fixture_c_failure_evidence(...,
  rendered_report=None)` one-layer bytes only with one matching commit, the
  actual outer frozen-reference fields, one ordered FAIL transition, prior
  PASS, later NOT_RUN, unavailable binding, and failed child status. Every
  wrong, missing, duplicate, reordered, or layer-inconsistent form remains
  empty `CHILD_EVIDENCE_INVALID`. Complete PASS and scalar FAIL remain strict.
- Both an ordinary Cargo file and a rustup-shaped Cargo symlink run as the
  actual child with the exact nine arguments, workspace directory, six
  installed values, no extra fixture-specific key, and one marker. Injected
  tests cover all approved `CARGO` and PATH selection cases without changing
  process-global environment state.
- Removal, retarget, non-executable, executable metadata-only change, and
  delete/recreate-same-target symlink identity all fail the final recheck with
  no child marker and no Started callback.
- A post-label Cargo identity failure publishes
  `NOT_STARTED_CARGO_IDENTITY` only after a fresh normal empty query for the
  exact label. Query error, match, malformed output, or abnormal completion
  publishes nothing and performs no inspect, stop, kill, or remove.
- Full orchestration covers timeout plus forced termination, timeout,
  interruption plus forced termination from both child and runner flags,
  interruption, other forced termination, complete PASS/scalar FAIL `NONE`,
  real producer early FAIL, malformed evidence, layer/hash inconsistency, and
  child-status inconsistency. Unproven host reaping still publishes nothing.
- The behavioral source guard rejects an added second production Cargo launch
  and separately pins the named ignored probe's name, ignore reason, sole
  argument, and stdout prefix. PATH selection now uses `cargo` or `cargo.exe`
  according to the target OS.

### GREEN commands and exact results

```text
cargo test --quiet --test week_one_gate fixture_c_parser
22 passed; 0 failed; 140 filtered out

cargo test --quiet --test week_one_gate
163 passed; 0 failed; 0 ignored

cargo test --quiet --bin week_one_gate
70 passed; 0 failed; 2 intended ignored

cargo test --quiet --test week_one_gate source_guard_rejects_a_second_production_cargo_launch_and_pins_the_ignored_probe
1 passed; 0 failed; 162 filtered out

cargo fmt --check
passed

cargo test --all-targets --quiet
all ordinary target groups passed: 147; 3; 70 with 2 intended ignored; 1; 52
with 1 intended ignored; 13; and 163 tests

shasum -a 256 docs/superpowers/plans/2026-08-25-week-one-gate.md
8eace18f9be06e97753f9a66adc47e0ca9cc1e8dde395d717d6bf16b6ad06e41

git diff --check
passed
```

No ignored real-machine probe, Docker command, fixture-C ignored test, final
gate, Graphify command, hook, or ignored-scratch cleanup ran. Task 8 Step 10
still owns the separate real-machine probe, fresh independent review, and clean
review record before any final-3 attempt.

## Fix round 5 — final three Step 9 findings

Round 5 started from
`88aac2267e9b24bc339fe08de62a73aff0ea20b1`. The code, tests, and living-guide
update are committed in
`c0b9983450fdd1aef68f38fd963af51306dd8f2e`.

### RED evidence

All commands used `/Users/bhrugusetlur/.cargo/bin/cargo` in the day5-gate
worktree.

```text
/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate fixture_c_parser_rejects_producer_failure_header -- --nocapture
FAILED: 2 tests; missing, duplicate, reordered, malformed, or mismatched
failure_code/failure_reason fields still returned nonempty portable evidence

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate process_group_spawn_state_ -- --nocapture
FAILED: 1 of 4 tests; immediate post-spawn interruption captured child stdout,
proving the callback ran after pipe setup instead of at successful OS spawn

/Users/bhrugusetlur/.cargo/bin/cargo test --bin week_one_gate orchestration_post_label -- --nocapture
FAILED TO COMPILE: four E0599 errors because the fake runtime had neither the
five-mutation ALL matrix nor its mutation setup helper

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate fixture_c_parser_rejects_producer_failure_header_code_reason_mismatches -- --nocapture
FAILED: 1 test; the first portability fix rejected the producer's approved
scratch/fixture-c/day5-producer-early-raw path
```

### GREEN changes

- Producer early-failure evidence now requires exactly one ordered
  `failure_phase`, `failure_code`, and nonempty portable single-line
  `failure_reason` before the outer run context. Its code must equal the
  uppercase failed phase plus the producer's exact stable reason category.
  Existing commit, hash, phase, binding, layer, and order checks remain in
  force.
- A successful Unix OS spawn is retained and immediately reported through the
  Started callback before the second interruption check and before pipes are
  taken or readers start. Callback failure uses the existing bounded cleanup
  and reaps the real child; pre-spawn interruption and spawn failure remain
  NotStarted.
- Full `Runtime::run` tests now apply removal, retarget, non-executable,
  executable metadata-only, and delete/recreate-same-target-symlink mutations.
  All five publish `NOT_STARTED_CARGO_IDENTITY` only after a fresh normal empty
  exact-label query, with no child, receipt, or owned container. For each
  mutation, query error, nonempty match, malformed output, and abnormal
  completion publish nothing and perform no inspect, stop, kill, or remove.

### GREEN commands and exact results

```text
/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate fixture_c_parser_rejects_producer_failure_header -- --nocapture
2 passed; 0 failed; 166 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate process_group_spawn_state_ -- --nocapture
4 passed; 0 failed; 164 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo test --bin week_one_gate orchestration_post_label_cargo_identity_failure_publishes_only_after_exact_absence -- --nocapture
1 passed; 0 failed; 71 filtered out; internally exercised all 5 mutations

/Users/bhrugusetlur/.cargo/bin/cargo test --bin week_one_gate orchestration_uncertain_post_label_observation_never_publishes_or_cleans -- --nocapture
1 passed; 0 failed; 71 filtered out; internally exercised 20
mutation/observation combinations

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate source_guard_rejects_a_second_production_cargo_launch_and_pins_the_ignored_probe -- --nocapture
1 passed; 0 failed; 167 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo fmt --check
passed

/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet
all ordinary target groups passed: 147; 3; 70 with 2 intended ignored; 1; 52
with 1 intended ignored; 13; and 168 tests

git diff --check
passed
```

No ignored real-machine probe, Docker command, fixture-C ignored test, final
gate, Graphify command, hook, or scratch cleanup ran. The approved requirements
did not change. Task 8 Step 10 still owns the separate real-machine probe, fake
shim check, fresh independent review, and clean review record before final-3.

## Step 10 final-review fix wave — typed NotStarted cause and one-use Cargo

This wave started from
`5988b2a73dccebee0f76ea5ddfdfc1e533363c79`. The implementation, tests, design
status, and living-guide update are committed in
`957a5d1d04ffda6e81a107c2cc8d9147990e9f57`.

### RED commands and exact results

All Cargo commands used `/Users/bhrugusetlur/.cargo/bin/cargo` in the
`day5-gate` worktree.

```text
/Users/bhrugusetlur/.cargo/bin/cargo test --bin week_one_gate orchestration_non_identity_pre_spawn -- --nocapture
FAILED: 1 failed; 1 passed; the exact-absence case published
NOT_STARTED_CARGO_IDENTITY for interruption, OS spawn failure, and request
validation instead of NOT_STARTED_PREFLIGHT

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate source_guard_rejects_a_second_fixture_c -- --nocapture
FAILED: 2 failed; the source guard accepted a second request execution and a
second FixtureCLaunchRequest::new call

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate source_guard_rejects_a_wrapper_around_fixture_c_request_execution -- --nocapture
FAILED: 1 failed; the source guard accepted an execute_system wrapper

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate source_guard_rejects_added_args_on_the_ignored_cargo_probe -- --nocapture
FAILED: 1 failed; the ignored-probe guard accepted an added .args(...) call

/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet
FAILED TO COMPILE: 2 E0599 errors found two remaining library-test callers
that still treated FixtureCExecutionOutcome as Result
```

### GREEN changes

- `FixtureCExecutionOutcome` carries a typed `FixtureCPreSpawnCause` across the
  fixed request/runtime boundary. Only the resolved Cargo identity recheck maps
  to `NOT_STARTED_CARGO_IDENTITY`; request validation, already-recorded or
  racing pre-spawn interruption, and real OS spawn failure map to
  `NOT_STARTED_PREFLIGHT`. A successful OS spawn remains Started.
- `ResolvedCargo` no longer implements `Clone`. `FixtureCInputs` holds it once
  and surrenders it with `Option::take`; its private launch path and complete
  snapshot move into the sole `FixtureCLaunchRequest`, while Docker and
  ownership stay available for exact absence proof or later cleanup.
- Full orchestration proves the exact preflight class after normal empty label
  absence for interruption, spawn failure, and request validation. Each of
  those causes also fails closed for query error, nonempty match, malformed
  output, and abnormal completion, with zero C child calls, receipts, owned
  containers, inspection, stop, kill, remove, or publication. The prior five
  Cargo-identity mutation matrix remains green.
- The behavioral source guard pins production request construction,
  `runtime.launch_fixture_c`, `FixtureCLaunchRequest::execute_system`,
  `run_fixture_c_process`, and the lower runner. Controlled mutations prove it
  rejects a second request creation or execution, an execution wrapper, and
  any added ignored-probe `.args(...)` call.
- The approved design requirements are unchanged; only its status now says
  Step 9 is complete and Step 10 fixes/re-review are in progress.

### GREEN commands and exact results

```text
/Users/bhrugusetlur/.cargo/bin/cargo test --bin week_one_gate orchestration_post_label_cargo_identity_failure_publishes_only_after_exact_absence -- --nocapture
1 passed; 0 failed; 73 filtered out; internally exercised all 5 identity
mutations

/Users/bhrugusetlur/.cargo/bin/cargo test --bin week_one_gate orchestration_non_identity_pre_spawn -- --nocapture
2 passed; 0 failed; 72 filtered out; internally exercised 3 publishable
pre-spawn causes and 12 fail-closed cause/label-observation combinations

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate process_group_spawn_state -- --nocapture
4 passed; 0 failed; 168 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate fixed_fixture_c_launch_does_not_spawn_cargo_after_a_pre_recorded_interruption -- --nocapture
1 passed; 0 failed; 171 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate source_guard_rejects_ -- --nocapture
5 passed; 0 failed; 167 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo test --test week_one_gate docker_inventory -- --nocapture
8 passed; 0 failed; 164 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo fmt --check
passed

/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet
all ordinary target groups passed: 147; 3; 72 with 2 intended ignored; 1; 52
with 1 intended ignored; 13; and 172 tests

git diff --check
passed
```

No ignored real-machine probe, Docker command, fixture-C ignored test, final
gate, Graphify refresh, hook, or scratch cleanup ran. A read-only query against
the already stale graph was used only for context; no graph artifact was
refreshed or hand-edited. Step 10 still requires its separate real-machine
probe, fake-shim check, fresh independent re-review, and clean review record
before final-3. The current plan SHA-256 after this unchanged-requirements
record is `3790bb6335ab6dd741a9e7c74ae2212713a90473515abeda779eec9b525bb982`.

## Step 10 final verification and independent re-review

At code HEAD `5371da4e99b2d97374593fccb26a182a769a5c01`, the ignored
`real_machine_name_preserving_cargo_version_probe` passed once. The fake
`docker_shim_injects_only_the_reviewed_arguments_and_records_receipts` check
passed once without real Docker, and `source_guard_rejects_` passed five
tests. `cargo fmt --check` exited 0; fresh `cargo test --all-targets --quiet`
exited 0 with groups 147; 3; 72 with 2 intended ignored; 1; 52 with 1
intended ignored; 13; and 172. `git diff --check` passed and full porcelain
status was empty.

Read-only attribution confirmed that final-1 canonicalized PATH Cargo before C,
`21bfbad` did not change that resolver, and final-1/final-2 raw and compact
leaves were absent with receipt directories empty. No Docker, fixture C, final
gate, Graphify refresh, or scratch cleanup ran. The final-3 label and prefix
remain unused.

Fresh independent whole-change review found two Important issues. One fix wave
at `957a5d1d04ffda6e81a107c2cc8d9147990e9f57` and code HEAD
`5371da4e99b2d97374593fccb26a182a769a5c01` addressed both. The sole scoped
re-review reported exact-approved-plan compliance YES and Ready for final-3 YES,
with no Critical, Important, or Minor findings. Graphify refresh remains deferred
to Task 9 after final evidence; hooks remain absent and the merge driver remains
registered.
