# PowerScope Day-5 Week-One Gate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build one tested command that runs the frozen A, B, and C checks from a clean committed checkout, publishes portable evidence without replacing files, and returns the mechanical GO, KILL, or INVALID result.

**Architecture:** Add a library module for typed measurements, strict parsers, decision logic, process control, Docker ownership cleanup primitives, report rendering, and no-replace publication. The binary owns CLI parsing, clean-checkout preflight, outside-process order, and exit codes, exactly as the approved design requires; its private orchestration is unit-tested beside the binary through an injected runtime. Reuse `TransientSolver`, `GATE_CONFIG`, `compare_fixture`, and the ignored fixture-C test without changing their numerical behavior. Add a narrow PATH-scoped Docker shim and test it with a fake Docker executable before the live run.

**Tech Stack:** Rust 1.97, standard Unix process APIs, `libc` for group signals, `signal-hook` for interruption flags, `sha2` for runtime identities, POSIX shell for the Docker shim, existing faer solver, ngspice 47, Docker, and the ORFS OpenROAD image.

**Spec:** `docs/superpowers/specs/2026-08-25-week-one-gate-design.md` (jointly approved final-4 R1 cidfile-format corrective revision; SHA-256 `8d67e7e0d8274f94057b56f8eb1d84e0e7f9793360b918a869d83fe47c89b299`)

## Global Constraints

- Do not edit `fixtures/a_single_node.cir`, `fixtures/b_mesh10x10.cir`, `fixtures/c_cpu/analyze.tcl`, `fixtures/gate-reference.txt`, or `docs/superpowers/specs/2026-08-20-gate-contract.md`.
- Do not change the numerical solver, tolerances, gating rule, fixture-C operating point, backend choice, or Docker/OpenROAD image.
- Keep both outside-tool tests ignored in the ordinary suite. Run them explicitly only at the verification checkpoints below.
- Every INVALID path must keep diagnostic state separate from a valid frozen-criterion failure. Only complete data can produce KILL.
- Never use `rename` for final evidence. Use create-new temporary files, `sync_all`, and hard-link no-replace publication.
- Never remove a Docker container until its exact `org.powerscope.day5.run` label value has been checked against this attempt.
- Commit after each task only when its focused tests and `git diff --check` pass. Do not commit live day-5 evidence until it has been independently reviewed. If an attempt publishes portable INVALID evidence, review and commit those files explicitly as non-authoritative INVALID evidence before another attempt, because the next preflight still requires a clean tree. Never rename or reuse that attempt's files.
- Re-read and update `AGENTS.md` in every Task 1–8 commit so its dependency, implementation, format, test, workflow, and progress statements match that commit. Keep final GO/KILL measurements and the completed week-one status reserved for Task 9 after evidence review. Do not defer intermediate guide updates merely because the final Graphify refresh is deferred.
- Every production behavior follows a strict red-green sequence: write the focused test, run it and record the expected failure, implement only enough to pass, rerun it, then run the task's regression set. Mark that task's completed checkboxes in this plan and include the plan update in the task commit. After Task 8 Step 4 creates the clean measurement commit, do not edit this plan or any other file during measurement.

---

### Task 1: Fix the cold-checkout tests and add the runner skeleton

**Files:**

- Modify: `tests/fixture_c_openroad.rs:4924`
- Modify: `tests/fixture_c_openroad.rs:4968`
- Modify: `Cargo.toml:7`
- Modify: `Cargo.lock`
- Modify: `src/lib.rs:1`
- Create: `src/week_one_gate.rs`
- Create: `src/bin/week_one_gate.rs`
- Create: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Freeze Graphify-hook behavior, confirm the C environment seam, and reproduce the cold-parent failure**

The 2026-08-25 planning check found both Graphify `post-commit` and `post-checkout` hooks installed. The plan deliberately defers the substantive implementation refresh until independent approval, so record `graphify hook status`, run `graphify hook uninstall` before the first implementation commit, and confirm `graphify hook status` reports both absent. Do not reinstall them until Task 9 Step 4. Also confirm `tests/fixture_c_openroad.rs` still defines and reads both `POWERSCOPE_FIXTURE_C_RAW_DIR` and `POWERSCOPE_FIXTURE_C_EVIDENCE`, requires their exact validated workspace-relative values, and rejects absolute values before Docker. Confirm its `prepare_fixture_c_output_paths` creates the raw target itself through `claim_fixture_c_raw_leaf`. The day-5 request keeps its canonical absolute raw/evidence paths internally, but its sole fixed child launch must pass only the validated workspace-relative raw/evidence values; the runner must leave that raw leaf absent for the harness to claim. If either environment seam, its relative-value validation, or that raw-directory ownership rule is missing, stop and revise this plan rather than silently changing the harness.

Remove only the ignored `scratch/fixture-c` test parent if it exists in the isolated worktree, then run each affected test alone:

```sh
cargo test --test fixture_c_openroad fixture_c_output_preflight_rejects_a_symlink_parent_that_escapes_the_workspace -- --exact
cargo test --test fixture_c_openroad fixture_c_output_preflight_rejects_an_in_workspace_symlink_alias_of_evidence -- --exact
```

Record that at least one currently fails while creating its symlink. Do not delete any path other than this worktree's ignored `scratch/fixture-c` parent.

- [x] **Step 2: Make the two tests self-contained**

Immediately after each `let root = repository_root();`, add:

```rust
fs::create_dir_all(root.join("scratch/fixture-c"))
    .expect("shared ignored fixture-C test parent is created");
```

Keep existing cleanup limited to each test's unique symlink and unique real directory. Do not remove the shared parent.

- [x] **Step 3: Prove the isolated correction**

Run the two exact tests again. Expected result: both pass from a cold worktree. Then require the shared parent to be empty, remove it with non-recursive `rmdir scratch/fixture-c`, and run `cargo test --all-targets` from the same cold state. Stop rather than deleting anything if `rmdir` reports that the directory is not empty.

- [x] **Step 4: Add only the dependencies required by production code**

Move `sha2 = "0.10"` from `[dev-dependencies]` into `[dependencies]`, then add:

```toml
libc = "0.2"
signal-hook = "0.3"
```

Run `cargo check --all-targets` to update `Cargo.lock` and confirm the minimum Rust version remains accepted.

- [x] **Step 5: Write the first failing library and binary tests**

Create `tests/week_one_gate.rs` with assertions for the three outcome types and timeout/count constants below. Create `src/bin/week_one_gate.rs` with a `#[cfg(test)]` module that calls still-missing private `parse_cli(&[OsString])` and `exit_code(GateDecision)`. Test exact two-flag success, missing/duplicate/unknown flags, `args_os().skip(1)` semantics, and GO/KILL/INVALID codes 0/2/1.

Run `cargo test --test week_one_gate` and `cargo test --bin week_one_gate cli_`. Record the expected compile failures because the module and binary functions do not exist yet.

- [x] **Step 6: Add the smallest compiling module and binary boundary**

Export `pub mod week_one_gate;` from `src/lib.rs`. Start `src/week_one_gate.rs` with the stable library-owned types and constants:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness { Complete, Invalid }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureVerdict { Pass, Fail, Invalid }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateDecision { Go, Kill, Invalid }

pub const A_EXPECTED_ROWS: usize = 1;
pub const A_EXPECTED_GATED: usize = 1;
pub const B_EXPECTED_ROWS: usize = 100;
pub const B_EXPECTED_GATED: usize = 49;
pub const NGSPICE_TIMEOUT: Duration = Duration::from_secs(5 * 60);
pub const FIXTURE_C_TIMEOUT: Duration = Duration::from_secs(45 * 60);
```

Define `GateRunError` with stable `InvalidRequest`, `Preflight`, `Process`, `Parse`, `Evidence`, `Publication`, and temporary `NotImplemented` variants, plus `Display` and `std::error::Error`.

Keep the binary-owned request, completion, CLI, exit-code, and temporary orchestrator stub private in `src/bin/week_one_gate.rs`:

```rust
struct RunRequest { run_label: String, output_prefix: PathBuf }
struct RunCompletion { decision: GateDecision, published: Vec<PathBuf> }

fn parse_cli(args: &[OsString]) -> Result<RunRequest, GateRunError> {
    let mut run_label = None;
    let mut output_prefix = None;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index]
            .to_str()
            .ok_or_else(|| GateRunError::InvalidRequest("flag is not UTF-8".into()))?;
        let value = args.get(index + 1)
            .ok_or_else(|| GateRunError::InvalidRequest(format!("missing value for {flag}")))?;
        match flag {
            "--run-label" if run_label.is_none() => run_label = Some(value.to_str()
                .ok_or_else(|| GateRunError::InvalidRequest("run label is not UTF-8".into()))?
                .to_owned()),
            "--output-prefix" if output_prefix.is_none() => output_prefix = Some(PathBuf::from(value)),
            "--run-label" | "--output-prefix" => return Err(GateRunError::InvalidRequest(format!("duplicate {flag}"))),
            _ => return Err(GateRunError::InvalidRequest(format!("unknown flag {flag}"))),
        }
        index += 2;
    }
    Ok(RunRequest {
        run_label: run_label.ok_or_else(|| GateRunError::InvalidRequest("missing --run-label".into()))?,
        output_prefix: output_prefix.ok_or_else(|| GateRunError::InvalidRequest("missing --output-prefix".into()))?,
    })
}

fn exit_code(decision: GateDecision) -> i32 {
    match decision { GateDecision::Go => 0, GateDecision::Kill => 2, GateDecision::Invalid => 1 }
}
fn run_week_one_gate(_request: RunRequest) -> Result<RunCompletion, GateRunError> {
    Err(GateRunError::NotImplemented)
}
```

`main` collects `std::env::args_os().skip(1)`, calls the private parser and stub, and maps through `exit_code`; no CLI crate is added. Rerun the exact red commands and require them to pass, then run:

```sh
cargo test --bin week_one_gate cli_ -- --nocapture
cargo test --test fixture_c_openroad fixture_c_output_preflight_rejects_ -- --nocapture
git diff --check
```

- [x] **Step 7: Commit**

```sh
git add Cargo.toml Cargo.lock src/lib.rs src/week_one_gate.rs src/bin/week_one_gate.rs tests/week_one_gate.rs tests/fixture_c_openroad.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "test: establish day 5 runner foundation"
```

---

### Task 2: Implement strict frozen-reference and live ngspice handling

**Files:**

- Modify: `src/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Write parser failures first**

Add literal stdout tests for `vmin = value at= time` and `vmin_row_column = value at= time`. Cover the one A name, all 100 B names, stable lexical node ordering, duplicate names, unknown names, missing rows, absent `at=`, extra tokens, malformed numbers, NaN, and infinity.

Use these exact types:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct NgspiceMetric {
    pub node: String,
    pub minimum_volts: f64,
    pub peak_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntheticFixture { A, B }

pub fn parse_ngspice_measurements(
    fixture: SyntheticFixture,
    stdout: &str,
) -> Result<Vec<NgspiceMetric>, GateRunError>;
```

The parser must accept only the exact measurement name and five-token logical shape after whitespace splitting. Fixture B actually declares `vmin_<row>_<column>` in `fixtures/b_mesh10x10.cir`; map that exact form to `n<row>_<column>` by stripping `vmin_` and prepending `n`. Map exact A name `vmin` to `n1`. Reject every other measurement name, then sort by node after exact-set validation.

- [x] **Step 2: Implement the live-output parser and make the tests green**

Do not parse prose around the rows as data. Reject any second recognized row for the same node even if the values match. The live-run wrapper in Task 7 checks successful child status and rechecks the pinned version banner before it calls this pure parser; the parser deliberately owns only measurement text. Run:

```sh
cargo test --test week_one_gate ngspice_parser_ -- --nocapture
```

- [x] **Step 3: Write failing frozen-parser tests, then add the independent parser**

First add tests for the exact header/columns, all A/B/C coverage, duplicates, unknown rows, non-finite fields, rail disagreement, and deterministic node ordering. Run `cargo test --test week_one_gate frozen_parser_` and record the expected failure because `parse_frozen_ab_references` does not exist. Then define:

Define:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct FrozenAbMetric {
    pub node: String,
    pub minimum_volts: f64,
    pub peak_seconds: f64,
    pub minimum_token: String,
    pub peak_token: String,
}

pub struct FrozenAbReferences {
    pub a: Vec<FrozenAbMetric>,
    pub b: Vec<FrozenAbMetric>,
}

pub fn parse_frozen_ab_references(text: &str) -> Result<FrozenAbReferences, GateRunError>;
```

Require the exact frozen header and columns, exactly five fields for A/B rows, exact A/B node sets, the 1.8 V rail relation, and the full four-key C section even though this function returns only A/B. Preserve the two source tokens for diagnostics but compare the independently parsed `f64` values. Sort both frozen fixture vectors by node before returning, matching the live parser's normalization before element-wise reproduction checks. Rerun the red command and require green.

- [x] **Step 4: Test and implement exact fresh/frozen reproduction**

Write the mismatch, structural-error, and 202-token success tests first. Run `cargo test --test week_one_gate frozen_reference_` and record the expected failure because the reproduction types/function are absent. Then define:

Define:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceMismatch {
    pub node: String,
    pub fresh_minimum_volts: f64,
    pub frozen_minimum_volts: f64,
    pub fresh_peak_seconds: f64,
    pub frozen_peak_seconds: f64,
}

pub struct ReferenceReproductionFailure {
    pub mismatches: Vec<ReferenceMismatch>,
    pub structural_error: Option<String>,
}

pub fn reproduce_frozen_reference(
    fresh: &[NgspiceMetric],
    frozen: &[FrozenAbMetric],
) -> Result<(), ReferenceReproductionFailure>;
```

Defensively reject a length or sorted-node-sequence difference through `structural_error`, even though both parsers already require exact sets. Otherwise assert `fresh.minimum_volts == frozen.minimum_volts` and `fresh.peak_seconds == frozen.peak_seconds` before any subtraction or unit conversion. Rerun the red command and require one changed minimum, one changed peak, both fields changed on one node, missing/extra/reordered structural input, and all 202 unchanged decimal tokens to pass.

- [x] **Step 5: Write failing solver-comparison tests, then reuse the current APIs**

Add tests for the exact rail shape, initial voltage, sample count, A/B row and gated counts, stable row order, and a gated failure. Run `cargo test --test week_one_gate synthetic_comparison_` and record the expected failure. Then implement:

Implement:

```rust
pub fn compare_synthetic_fixture(
    fixture: SyntheticFixture,
    netlist_text: &str,
    fresh: &[NgspiceMetric],
) -> Result<FixtureComparison, GateRunError>;
```

Parse with `parse`, require exactly one 1.8 V source to ground, run `TransientSolver::new(&net, GATE_CONFIG)?.run()`, require 1501 samples and every reference node to start at 1.8 V, convert `peak_seconds * 1e12` only when creating `ReferenceMetric`, derive droop as `1.8 - minimum_volts`, and call existing `compare_fixture`. Treat drift from 1 gated of 1 row for A, or 49 gated of 100 rows for B, as INVALID by checking the named constants. Rerun the red command and require green.

- [x] **Step 6: Write failing synthetic-state tests, then add state without a second gate rule**

First add state-construction tests for complete pass, complete gated failure, reproduction mismatch, structural mismatch, and local solver error. Run `cargo test --test week_one_gate synthetic_state_` and record the expected failure. Then use one typed result:

Use one typed result:

```rust
pub struct SyntheticResult {
    pub fixture: SyntheticFixture,
    pub completeness: Completeness,
    pub verdict: FixtureVerdict,
    pub comparison: Option<FixtureComparison>,
    pub reference_mismatches: Vec<ReferenceMismatch>,
    pub diagnostics: Vec<String>,
}
```

Call `reproduce_frozen_reference` before any unit conversion or comparison. If it returns any mismatch or structural error, set `completeness = Completeness::Invalid`, `verdict = FixtureVerdict::Invalid`, leave `comparison = None`, and do not call `compare_synthetic_fixture`. `verdict` is Pass/Fail only when completeness is Complete and reproduction succeeded; Fail is `!comparison.passes()`. Keep every comparison row, including informational rows. Rerun the red command and require a test in which one changed frozen token would otherwise yield a passing comparison to return INVALID, not PASS.

- [x] **Step 7: Run focused tests and commit**

```sh
cargo test --test week_one_gate ngspice_ -- --nocapture
cargo test --test week_one_gate frozen_ -- --nocapture
cargo test --test week_one_gate synthetic_ -- --nocapture
cargo test gate:: --lib
git diff --check
git add src/week_one_gate.rs tests/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "feat: validate fresh synthetic references"
```

---

### Task 3: Parse fixture-C evidence conservatively and decide mechanically

**Files:**

- Modify: `src/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Write exact decimal and interval tests red, then implement**

Add all interval cases below in `src/week_one_gate.rs`'s internal `#[cfg(test)]` module before defining the private decimal types/functions. Run `cargo test --lib decimal_interval_` and record the expected compile failure. Then implement decimal parsing without `f64` decisions:

Implement decimal parsing without `f64` decisions:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Decimal { mantissa: i128, exponent: i32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DecimalInterval { lower: Decimal, upper: Decimal }

fn displayed_interval(token: &str) -> Result<DecimalInterval, GateRunError>;
fn common_fixture_c_error_interval(
    reference: Decimal,
    powerscope: DecimalInterval,
    displayed_error: DecimalInterval,
    displayed_percentage: DecimalInterval,
) -> Result<DecimalInterval, GateRunError>;
```

Normalize all values to a checked common base-10 exponent before comparisons. A displayed token's interval is center ± half its last printed unit. Intersect the error implied by `abs(reference - powerscope)`, the printed absolute-error interval, and `reference * percentage / 100`. Reject overflow, non-finite syntax, negative error/percentage, or empty intersection.

Rerun the red command and require a consistent interval, inconsistent error token, inconsistent percentage token, `upper == tolerance` PASS, `upper < tolerance` PASS, `lower > tolerance` FAIL, and a boundary-straddling INVALID result to pass.

- [x] **Step 2: Write strict two-layer report grammar tests**

Use the approved fixture-C report as the complete fixture, replacing its measured commit with a test commit before parsing. Mutate one field per test. Require exactly:

- one outer `# status=`;
- two `# measured_commit_sha=` values, both equal to the expected commit;
- the four frozen-reference fields named in the design, all equal to the frozen hash;
- one summary `# binding_gate=`;
- one detailed `# binding_gate reference=...` row only after comparison;
- one status for each of the 11 `phase_*` keys already rendered by the harness.

Define:

```rust
pub struct FixtureCResult {
    pub completeness: Completeness,
    pub verdict: FixtureVerdict,
    pub scalar_phases_complete: bool,
    pub portable_report: String,
    pub diagnostics: Vec<String>,
}

pub fn parse_fixture_c_evidence(
    text: &str,
    expected_commit: &str,
    child_succeeded: bool,
) -> FixtureCResult;
```

Test PASS, valid scalar FAIL, UNAVAILABLE after an early phase, missing detailed row, extra detailed row, duplicate/wrong hash, wrong commit, wrong frozen reference token, wrong tolerance token, missing phase, NOT_RUN comparison/gate, outer/child-status disagreement, and every summary/detail verdict disagreement. `scalar_phases_complete` is true whenever the strict phase parser proves both comparison and gate phases completed, even when a later verdict inconsistency makes the overall result INVALID; it is false for an early-phase INVALID. Receipt expectation reads only this typed field and never rescans report prose.

- [x] **Step 3: Implement the parser and interval verdict, then make grammar tests green**

Require exact reference `1.200000000e-3` and tolerance `2.400000000e-5`. Accept a scalar failure only if both comparison and gate phases completed and the full common interval lies above tolerance. Return INVALID for every incomplete or inconsistent form. Preserve the input report byte-for-byte only when it parses. Run `cargo test --test week_one_gate fixture_c_parser_` and require every Step 2 red test to pass.

- [x] **Step 4: Write aggregate decision tests red, then implement the pure function**

First add tests for GO, each separate KILL cause, multiple KILL causes, INVALID precedence, absent evidence, and informational A/B failures. Run `cargo test --test week_one_gate decision_` and record the expected failure. Then define a minimal view so decision tests cannot depend on report prose:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureState { pub completeness: Completeness, pub verdict: FixtureVerdict }

pub fn decide(a: FixtureState, b: FixtureState, c: FixtureState) -> GateDecision {
    if [a, b, c].iter().any(|x| x.completeness == Completeness::Invalid || x.verdict == FixtureVerdict::Invalid) {
        GateDecision::Invalid
    } else if [a, b, c].iter().any(|x| x.verdict == FixtureVerdict::Fail) {
        GateDecision::Kill
    } else {
        GateDecision::Go
    }
}
```

Rerun the red command and require every case to pass.

- [x] **Step 5: Run focused tests and commit**

```sh
cargo test --lib decimal_interval_ -- --nocapture
cargo test --test week_one_gate fixture_c_parser_ -- --nocapture
cargo test --test week_one_gate decision_ -- --nocapture
git diff --check
git add src/week_one_gate.rs tests/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "feat: classify the frozen gate mechanically"
```

---

### Task 4: Render portable reports and publish them without replacement

**Files:**

- Modify: `src/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Write stable report-rendering tests red, then implement names and bytes**

Before defining the report types/renderers, add exact expected-byte tests for A PASS/FAIL/INVALID, B complete coverage, copied C, wrapped C INVALID, and GO/KILL/INVALID decision fields including commit, run label, report hashes, receipt counts, and cleanup proof. Run `cargo test --test week_one_gate report_render_` and record the expected compile failure. Then define:

Define:

```rust
pub struct ReportSet {
    pub a: Vec<u8>,
    pub b: Vec<u8>,
    pub c: Vec<u8>,
    pub decision: Vec<u8>,
}

pub struct ReportTargets {
    pub a: PathBuf,
    pub b: PathBuf,
    pub c: PathBuf,
    pub decision: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContainerId(String);

pub struct DockerEvidenceSummary {
    pub receipts_valid: bool,
    pub attempt_count: usize,
    pub completion_count: usize,
    pub cidfile_count: usize,
    pub owned_container_count: usize,
    pub cleanup_required: bool,
    pub all_recorded_ids_absent: bool,
    pub label_set_empty: bool,
}

pub struct FrozenHashSummary {
    pub gate_contract: String,
    pub fixture_a: String,
    pub fixture_b: String,
    pub fixture_c_analysis: String,
    pub reference: String,
}

pub fn render_synthetic_report(
    measured_commit: &str,
    tool_fields: [(&str, &str); 4],
    hashes: &FrozenHashSummary,
    result: &SyntheticResult,
) -> Vec<u8>;

pub fn render_fixture_c_report(result: &FixtureCResult) -> Vec<u8>;

pub fn render_decision_report(
    measured_commit: &str,
    run_label: &str,
    a: FixtureState,
    b: FixtureState,
    c: FixtureState,
    fixture_reports: [&[u8]; 3],
    docker: &DockerEvidenceSummary,
    decision: GateDecision,
) -> Vec<u8>;
```

Keep the `ContainerId` tuple field private, but expose named entry points:

```rust
impl ContainerId {
    pub fn parse(token: &str) -> Result<ContainerId, GateRunError>;
    pub fn as_str(&self) -> &str;
}

pub fn coalesce_container_ids(
    ids: &BTreeSet<ContainerId>,
) -> Result<BTreeSet<ContainerId>, GateRunError>;
```

`ContainerId::parse` accepts only the 12-character lowercase-hex short ID emitted by `docker container ls --quiet` or the 64-character lowercase-hex full ID emitted by cidfiles, rejecting every other token with `GateRunError::Evidence`. `coalesce_container_ids` replaces a short ID with the unique full ID having that prefix, so label and cidfile discovery of the same container is cleaned once; an ambiguous prefix returns `Err` and the attempt is INVALID before any container is touched. Write parse-accept, parse-reject, coalesce-unique, coalesce-ambiguous, and coalesce-disjoint tests in `tests/week_one_gate.rs` under `report_container_id_`; run `cargo test --test week_one_gate report_container_id_` and record the expected failure before implementing, then rerun green. Derive suffixes `-a.txt`, `-b.txt`, `-c.txt`, and `-decision.txt` from the validated prefix. A/B render measured commit, the exact portable fields `package_manager=homebrew`, `version=47`, `architecture=arm64`, and `direct_solver=KLU`, all five frozen hashes under logical labels without rendering their file paths, step/window, completeness, fresh/frozen mismatches, exact counts, `FixtureComparison::render_report()`, worst gated rows, and PASS/FAIL/INVALID. C is copied byte-for-byte when parsed or uses the fixed portable INVALID wrapper. Decision accepts `DockerEvidenceSummary` and renders measured commit, safe run label, hashes of the exact A/B/C bytes, the typed states, receipt validity plus attempt/completion/cidfile counts, owned-container count, whether cleanup was required, recorded-ID absence, final label-set emptiness, the all-pass rule, result, and frozen caveats. It never renders container IDs or the private attempt token. Do not render any final evidence target path. Rerun the red command and require exact bytes to pass.

- [x] **Step 2: Test the portability scanner before implementing it**

Define a typed scan context and pass it with the reports:

```rust
pub struct PortabilityContext<'a> {
    pub attempt_token: Option<&'a str>,
    pub observed_container_ids: &'a BTreeSet<ContainerId>,
    pub approved_scratch_paths: [&'a str; 3],
}

pub fn validate_portable_reports(
    reports: &ReportSet,
    context: &PortabilityContext<'_>,
) -> Result<(), GateRunError>;
```

Tests build every `BTreeSet<ContainerId>` through `ContainerId::parse` and read IDs through `ContainerId::as_str`; no test constructs the private field directly.

Reject `/Users/`, any other absolute path token, `pid=`, `process_id=`, `session=`, `session_id=`, `PATH=`, known secret-environment names, the exact Docker attempt token, and every exact observed container ID. Do not use a generic 32- or 64-hex rejection because frozen hashes, commits, report hashes, and image digests are legitimate. The only permitted path-valued fields are the three exact workspace-relative scratch paths supplied by the context:

```text
scratch/fixture-c/day5-<safe-run-label>-raw
scratch/fixture-c/day5-<safe-run-label>-c.txt
scratch/fixture-c/day5-<safe-run-label>-docker
```

Write every rejection and allowed-report test before implementing the scanner. Run `cargo test --test week_one_gate report_portability_` and record the expected failure. Then implement the typed scan. Verify each rejection independently and require all four frozen-data reports—A, B, the approved compact C report with its new scratch paths, and decision—to pass without live tools. This explicitly scans the verbatim `FixtureComparison::render_report()` bytes embedded in A/B. If any prepared report fails this scan, classify the attempt INVALID, publish no tracked file, preserve only ignored scratch diagnostics, and exit 1 exactly as approved design section 8 requires; do not replace a rejected report with a wrapper. Rerun the red command and require green.

- [x] **Step 3: Write no-replace publication tests red**

In `tests/week_one_gate.rs`, add hook-driven race tests between final preflight and first link and between C and decision, covering a competing creator, occupied directory, symlink leaf, hard-link failure, partial A/B/C set without decision, temp cleanup, and exact reread bytes. In `src/week_one_gate.rs`'s internal `#[cfg(test)]` module, add temp-write and temp-sync failure tests against a still-missing private writer trait. Run `cargo test --test week_one_gate publication_race_` and `cargo test --lib publication_io_`; record both expected failures because the publisher does not exist.

- [x] **Step 4: Implement the two-phase publisher and make tests green**

Use:

```rust
pub fn publish_report_set(
    targets: &ReportTargets,
    reports: &ReportSet,
) -> Result<Vec<PathBuf>, GateRunError> {
    publish_report_set_with_hook(targets, reports, &mut |_| Ok(()))
}

pub fn publish_report_set_with_hook(
    targets: &ReportTargets,
    reports: &ReportSet,
    before_link: &mut dyn FnMut(&Path) -> Result<(), GateRunError>,
) -> Result<Vec<PathBuf>, GateRunError>;
```

For all four reports, first lstat every final leaf and create each private create-new temp in that target leaf's parent directory so the hard link cannot cross filesystems. Production targets therefore use `docs/benchmarks/results`; publication tests must use only their own temporary directories and must never write under the tracked results directory. Write bytes, `sync_all`, and close all four temps. Recheck all final leaves. Link in A, B, C, decision order, calling `before_link(target)` immediately before each link. The A callback is the post-vacancy/pre-first-link race window; the decision callback is the C-to-decision window. After each successful link, unlink its temp. If a link fails, keep already linked final files, delete only remaining private temps, and return INVALID. Do not roll back linked evidence and never call `rename`. Route write/sync through a private writer trait implemented by the production filesystem writer and the internal failure-injection tests; external race tests use only the public hook. Unexpected private temporaries left by a crash are not valid evidence and are never silently deleted by preflight; stop for manual review. Rerun both Step 3 red commands and require every race/I/O case to pass.

- [x] **Step 5: Run focused tests and commit**

```sh
cargo test --test week_one_gate report_ -- --nocapture
cargo test --test week_one_gate publication_ -- --nocapture
git diff --check
git add src/week_one_gate.rs tests/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "feat: publish portable gate evidence safely"
```

---

### Task 5: Add clean-checkout, tool-identity, path, and process controls

**Files:**

- Modify: `src/week_one_gate.rs`
- Modify: `src/bin/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Write failing binary-owned preflight tests around a temporary Git repository**

Inside `src/bin/week_one_gate.rs`'s `#[cfg(test)]` module, use temporary Git repositories plus fake executables on an explicitly injected test PATH. Never mutate the process-global current directory or PATH. Cover initial-preflight failures for empty/unsafe labels, relative and absolute output-prefix escapes, symlinked parent escape, occupied/symlink leaves, dirty tracked and untracked files, HEAD mismatch, each frozen hash mismatch, and wrong ngspice identity. Separately cover fixture-C input-resolution failures for unsafe scratch aliases, invalid real-Docker paths, unsafe receipt directories, random-source error, and short randomness. Run `cargo test --bin week_one_gate preflight_` and record the expected compile failure because the private preflight types/functions are not defined yet. Shim inventory and preexisting ownership need Task 6's Docker primitives, so their red tests stay in Tasks 6 and 7 rather than being faked here.

- [x] **Step 2: Implement the two preflight stages and pinned ngspice identity**

Keep orchestration ownership in the binary with these private types and functions:

```rust
struct InitialPreflight {
    root: PathBuf,
    commit: String,
    run_label: String,
    targets: ReportTargets,
    ngspice: NgspiceIdentity,
    original_path: OsString,
    cargo: Option<OsString>,
}

struct FixtureCInputs {
    scratch: ScratchPaths,
    cargo: ResolvedCargo,
    docker: ResolvedDocker,
    attempt_token: String,
    ownership_value: String,
}

struct PreflightContext {
    root: PathBuf,
    path: OsString,
    cargo: Option<OsString>,
}

fn initial_preflight(request: &RunRequest) -> Result<InitialPreflight, GateRunError>;
fn initial_preflight_with_context(
    request: &RunRequest,
    context: &PreflightContext,
) -> Result<InitialPreflight, GateRunError>;
struct FixtureCResolvedTools { /* private opaque resolved Cargo/Docker/shim */ }

fn resolve_fixture_c_tools(
    initial: &InitialPreflight,
) -> Result<FixtureCResolvedTools, GateRunError>;
fn finalize_fixture_c_inputs(
    initial: &InitialPreflight,
    tools: FixtureCResolvedTools,
    random: &mut dyn Read,
) -> Result<FixtureCInputs, GateRunError>;
fn verify_source_identity(initial: &InitialPreflight) -> Result<(), GateRunError>;
```

`initial_preflight` owns only clean source/HEAD, run label, output targets, five frozen hashes, ngspice, immutable original PATH, and injected `cargo: Option<OsString>`. Production captures `env::var_os("CARGO")` once while constructing `PreflightContext`; tests pass `cargo` directly and never mutate process-global environment. It stores `context.path.clone()` and `context.cargo.clone()` in `InitialPreflight`. The delegated form must run every child process with `current_dir(&context.root)` and `env("PATH", &context.path)`; tests inject a temporary root, PATH, and CARGO value without changing process-global state, so they remain safe under Cargo's default parallel test runner. Neither initial form may resolve Cargo or Docker, read randomness, create receipts, or validate fixture-C scratch. `resolve_fixture_c_tools` is called only after A and B plus the second source check; it resolves opaque Cargo, real Docker, and the one-entry shim before random bytes or an ownership label exist. Only then does `finalize_fixture_c_inputs` validate scratch/receipt paths, use `Read::read_exact` for exactly 16 random bytes, and construct the ownership value. The C child receives `<workspace>/tools/day5` prepended to that same captured original PATH; it must not reread process-global PATH or CARGO. Production opens `/dev/urandom`; tests inject complete, short, and failing readers. The later Task 7 preflight performs the real-Docker zero-preexisting-ownership query only after the label exists. Require `git status --porcelain=v1 --untracked-files=all` to be empty and `git rev-parse HEAD` to remain unchanged. Resolve every existing parent component with `symlink_metadata` and `canonicalize`; never trust lexical `starts_with` alone.

Resolve `brew`, require `brew list --versions ngspice` to report exactly formula version 47, require `which ngspice` to canonicalize to the Homebrew formula executable, require `file -b` to say Mach-O arm64, and require the ngspice banner to contain both version 47 and `Compiled with KLU Direct Linear Solver`. Store:

```rust
pub struct NgspiceIdentity {
    pub executable: PathBuf,
    pub package_manager: &'static str,
    pub version: &'static str,
    pub architecture: &'static str,
    pub direct_solver: &'static str,
}
```

`executable` is initial-preflight-only and is never rendered. A/B reports render only the other four fixed fields. Rerun `cargo test --bin week_one_gate preflight_` and require green; ordinary tests must not depend on Homebrew. Also assert that the resolved executable path appears in none of the four prepared reports.

The short, non-interactive preflight probes (`git`, `brew`, `which`, `file`, and the ngspice identity banner) use direct `Command::output()` with captured output and checked status. The 5-minute process-group runner is reserved for the actual A/B measurement children; Docker controls use their one fixed Task 6 spawn path.

- [x] **Step 3: Write failing interruptible process-group tests**

In `tests/week_one_gate.rs`, use temporary shell fixtures that spawn a grandchild. Add tests for normal capture, nonzero exit, timeout, SIGTERM success, SIGTERM-resistant escalation, wrapper exit with a live descendant, interruption flag, and a post-spawn failure seam. Each test must assert that both child and grandchild are absent before return. Run `cargo test --test week_one_gate process_group_` and record the expected compile failure because `run_process_group` is not implemented.

- [x] **Step 4: Implement the smallest process-group runner and make tests green**

Use `std::os::unix::process::CommandExt::process_group(0)`. Drain piped stdout and stderr on reader threads to avoid child blockage. Poll `try_wait`; on timeout or a `signal-hook` SIGINT/SIGTERM/SIGHUP flag, send SIGTERM to `-pgid`, wait up to five seconds while checking the whole group, then SIGKILL if needed. Normal direct-child exit is not enough: check the process group after `try_wait` returns the child's status, and if any descendant remains, send the same SIGTERM then five-second SIGKILL sequence until the whole group is gone. Preserve the direct child's exit result and do not mark that normal-exit cleanup as timed out or interrupted; `required_sigkill` may still record escalation. Join both reader threads only after the group is proven gone.

```rust
pub struct ProcessOutput {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub timed_out: bool,
    pub interrupted: bool,
    pub required_sigkill: bool,
}

pub fn run_process_group(
    command: &Path,
    args: &[OsString],
    cwd: &Path,
    env: &[(OsString, OsString)],
    timeout: Duration,
    interrupted: &AtomicBool,
) -> Result<ProcessOutput, GateRunError>;
```

Rerun the exact Step 3 command and require green.

- [x] **Step 5: Test the exact runner timing constants and commit**

Assert A and B each use 300 seconds, C uses 2700 seconds, termination gets a five-second grace before SIGKILL, and the orchestrator defines no global deadline. Ensure the fixture-C-input red/green set includes receipt-directory rejection for an existing path, a path outside the workspace, a path Git does not ignore, and a symlinked path.

```sh
cargo test --bin week_one_gate preflight_ -- --nocapture
cargo test --test week_one_gate process_group_ -- --nocapture
git diff --check
git add src/week_one_gate.rs src/bin/week_one_gate.rs tests/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "feat: guard gate inputs and outside processes"
```

---

### Task 5 review hardening: anchor scratch creation and bound process cleanup

**Files:**

- Modify: `src/bin/week_one_gate.rs`
- Modify: `src/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 6: Add the review-finding red tests**

Add binary-private fixture-C cases for aliases from `scratch` or
`scratch/fixture-c` into `.git` and a tracked source directory, plus a
post-validation parent swap. Run the new test first and record the missing
anchored-create method. Add private injected process-control tests for a stale
`ps` PID, released leader identity, TERM/KILL failures, and bounded post-KILL
expiry; run them first and record their missing lifecycle seam. Add an
integration test where a descendant escapes its process group while retaining a
pipe, and require a bounded error without targeting that escaped process.

- [x] **Step 7: Retain a no-follow scratch-directory anchor**

Reject every existing symlink in the fixed `scratch/fixture-c` ancestry before
canonical workspace checks, including aliases whose target remains inside the
repository. Keep Unix directory descriptors opened with `O_NOFOLLOW` for the
workspace and any existing fixed ancestors. Future receipt creation uses
`openat`/`mkdirat` through that anchor with one fixed component at a time: an
existing validated directory remains the target after a lexical-parent swap,
and a newly swapped symlink is rejected rather than followed. The derived
receipt leaf remains create-new and owner-only (`0700`).

- [x] **Step 8: Keep the group leader unreaped and make every cleanup path bounded**

Observe the direct leader with `waitid(..., WNOWAIT)` and do not consume its
wait status until process-group membership checks and every owned signal are
complete. The held leader keeps the PGID stable. Use a fixed five-second
confirmation window after SIGKILL and return a process error if live members
remain. Reader pipes are nonblocking, stop-flag driven, and joined only through
a one-second bounded deadline; a still-open pipe after group cleanup returns an
incomplete-output error instead of hanging. Failed TERM/KILL cleanup never
performs a blocking child wait.

- [x] **Step 9: Verify and commit the hardening**

```sh
cargo test --bin week_one_gate preflight_ -- --nocapture
cargo test --lib process_group_ -- --nocapture
cargo test --test week_one_gate process_group_ -- --nocapture
cargo fmt --all -- --check
cargo test --all-targets
git diff --check
```

Update `AGENTS.md` with the no-follow scratch and bounded-cleanup behavior,
recompute every recorded plan SHA-256, and commit only these Task 5 changes.

---

### Task 5 final review hardening: fail closed on EPERM and cap reader output

**Files:**

- Modify: `src/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 10: Add the remaining red process tests**

Add a private injected `EPERM` case whose listed member can change after a
membership observation; it must return a permission error without querying or
signaling any numeric member PID. Add a deterministic continuous-successful
reader test that observes a joined completion after a stop request, and a
small-limit capture-overflow test. Add an escaped continuous-writer integration
case that returns within the bounded reader deadline without targeting the
writer. Run the private test set first and record the missing completion/cap
helpers before implementation.

- [x] **Step 11: Remove numeric member fallback and bound all reader paths**

On group `EPERM`, fail closed with an explicit cleanup error; never enumerate,
revalidate, or signal a numeric member PID. The direct leader remains unreaped
through the group attempt, then may be terminated and reaped only through its
owned `Child` handle with a one-second bounded reap. Reader loops check their
stop flag before every read, keep at most 8 MiB per stream, and report an
explicit capture-overflow error. After known group cleanup they first receive a
short EOF-drain window, then a stop request and join within the existing
one-second total reader bound. This preserves normal captured output while an
escaped pipe holder returns a bounded incomplete-output error with no detached
reader growing memory.

- [x] **Step 12: Re-run the process matrix and update durable status**

```sh
cargo test --lib process_cleanup_tests -- --nocapture
cargo test --test week_one_gate process_group_ -- --nocapture
cargo fmt --all -- --check
cargo test --all-targets
git diff --check
```

Record the fail-closed EPERM and bounded-capture behavior in `AGENTS.md`,
recompute every plan hash reference, and commit only these Task 5 changes.

#### Task 5 final-3 Cargo-context amendment (approved)

This is a formal amendment to the completed Task 5 contract. The original `PathBuf` Cargo field is superseded for final-3. `PreflightContext`
receives injectable `cargo: Option<OsString>`; production captures it once from
`CARGO`, while tests pass it directly without process-global environment
mutation. `InitialPreflight` retains that captured value beside `original_path`.
It does not resolve Cargo during initial preflight. After A/B and the second
source check, fixture-C preparation resolves private `ResolvedCargo` from that
captured value or the captured absolute PATH. `FixtureCInputs` owns this opaque
capability; it exposes no launch-path, canonical-target, metadata, or general
spawn getter, conversion, serialization, or environment operation. It owns only
the fixed snapshot recheck-and-launch behavior required by Task 7.

Cargo, Docker, and shim resolution all finish before random bytes or an
ownership label are derived. Thus their failures remain unnamed NotStarted
failures under the existing vacuous ownership rule. Tests inject `Some` and
`None` CARGO values through `PreflightContext`, including present-invalid
rejection without PATH fallback, invalid-first PATH candidates that must not be
skipped, and absolute PATH entries, and never mutate the test process
environment.

---

### Task 6: Guard Docker calls, receipts, ownership, and cleanup

**Files:**

- Create: `tools/day5/docker`
- Modify: `src/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Write source-inventory and control-rendering tests red**

Add tests that read tracked source text and require exactly two `Command::new("docker")` sites in `tests/fixture_c_openroad.rs` at the image-inspect and input-hash functions, and exactly one `exec docker run` site in `tools/openroad`. This source audit proves only the fixed set of spawn sites; Step 4's receipt classifier proves the runtime order image inspect, input-hash run, OpenROAD version, then OpenROAD export. Reject absolute Docker paths, docker-compose, and any other child launch site. Add exact argv tests for every control variant below, then run `cargo test --test week_one_gate docker_inventory_` and record the expected failure because `DockerControl` is absent.

Separately encode the runner control allowlist as typed variants:

```rust
pub enum DockerControl<'a> {
    ListByLabel(&'a str),
    InspectOwnership(&'a str),
    Stop(&'a str),
    Kill(&'a str),
    Remove(&'a str),
    InspectAbsent(&'a str),
}

pub fn run_docker_control(
    real_docker: &Path,
    control: DockerControl<'_>,
) -> Result<ProcessOutput, GateRunError>;

pub fn verify_day5_shim_inventory(root: &Path) -> Result<(), GateRunError>;
```

Implement each variant to render one fixed argument array from design section 7. Validate label and container-ID tokens before constructing it. `run_docker_control` is the sole source location that spawns the already resolved real-Docker path; it passes the fixed rendered argv directly without a shell. Task 7 calls this primitive rather than adding another Docker spawn site.

`ListByLabel` receives the full `org.powerscope.day5.run=<run-label>.<token>` key/value token and renders `container ls --all --quiet --filter label=<that-token>`. The shim environment `POWERSCOPE_DAY5_DOCKER_LABEL` receives only the value `<run-label>.<token>`. `verify_day5_shim_inventory` requires `tools/day5` to contain exactly one entry named `docker`, which must be a regular non-symlink file with its owner-execute bit set. Git tracking is proven later by the clean-tree preflight rather than queried here. Extend the source guard to read `src/week_one_gate.rs` and `src/bin/week_one_gate.rs`: require exactly one runner process-spawn path for the already resolved real-Docker executable, inside `run_docker_control`, and require every call there to obtain arguments from `DockerControl`. Reject any process-spawn site outside `run_docker_control` that names Docker, any shell-built Docker process command, any absolute Docker executable path used as a spawn target, and any `docker-compose` process reference. Explicitly allow the exact shim inventory entry name `docker`, the `tools/day5` PATH prefix, the `POWERSCOPE_REAL_DOCKER` environment name, Docker type/function identifiers, and test strings that do not spawn a process. The inventory test stays red until Step 3 creates and marks the shim executable; rerun it after Step 3 and require green.

- [x] **Step 2: Write fake-Docker rejection and injection tests**

The fake executable writes its received argv to a private test log. Invoke the shim with the exact three accepted shapes and verify:

- one ownership label and one unique cidfile occur immediately after `run`;
- remaining fixed tokens are unchanged;
- image inspect is unchanged;
- an attempt receipt exists before fake Docker runs;
- a completion receipt appears only after exit 0.

Reject Docker global options, reordered options, wrong mount/HOME/PWD/image/executable, changed hash command, wrong entrypoint, create/start/container/compose/stack/service/docker-compose, and unknown forms before the fake log changes. Also reject a relative, missing, non-executable, or self-canonicalizing `POWERSCOPE_REAL_DOCKER`, an unsafe label, and a missing or non-private receipt directory before the fake log changes.

Run `cargo test --test week_one_gate docker_shim_` and record the expected failure because `tools/day5/docker` does not exist yet.

- [x] **Step 3: Implement the narrow POSIX shim**

Use `umask 077` and `set -eu`. Require absolute executable `POWERSCOPE_REAL_DOCKER`, safe ownership label, and a private receipt directory. Canonicalize the real executable with `cd -P` plus basename and reject the shim's own canonical path. Select one of four fixed call slots: image inspect, input-hash run, OpenROAD version run, OpenROAD export run. The first accepted tools/openroad-shaped call claims the version slot, the second claims the export slot, and a third is rejected before forwarding. Claim each slot with an explicit `if mkdir ...; then ...; else` branch that prints a stable rejection instead of relying on `set -e`. Write a create-new attempt receipt and allocate a cidfile for run forms. POSIX `sh` has no arrays: rebuild the reviewed forwarded positional parameters with `set --`, never `eval`, and use `if "$POWERSCOPE_REAL_DOCKER" "$@"; then write_completion_receipt; else status=$?; exit "$status"; fi` so `errexit` cannot skip status handling. Use temp-plus-hard-link no-replace receipt publication. Immediately run `chmod 0755 tools/day5/docker`, assert `test -x tools/day5/docker`, add the third-tools/openroad-call rejection, and rerun all Step 1/2 tests green.

- [x] **Step 4: Write receipt tests red, then parse and classify**

Add tests for the full four-call sequence, every strict early prefix, duplicate/skipped/reordered calls, malformed metadata, missing cidfiles, child-status disagreement, and a complete scalar FAIL that still requires all receipts. Run `cargo test --test week_one_gate docker_receipt_` and record the expected failure. Receipt collection must never short-circuit owned-container cleanup. Then define:

```rust
pub enum DockerCallKind { ImageInspect, InputHashRun, OpenroadVersionRun, OpenroadExportRun }
pub struct DockerReceipt { pub kind: DockerCallKind, pub completed: bool, pub cidfile: Option<PathBuf> }
pub struct ReceiptCollection {
    pub observations: Vec<DockerReceipt>,
    pub valid_cidfile_ids: BTreeSet<ContainerId>,
    pub diagnostics: Vec<String>,
}
pub enum ReceiptExpectation { CompleteScalarComparison, EarlyExit }
pub struct ReceiptOutcome {
    pub valid: bool,
    pub attempt_count: usize,
    pub completion_count: usize,
    pub cidfile_count: usize,
    pub diagnostics: Vec<String>,
}

pub fn collect_docker_receipts(directory: &Path) -> ReceiptCollection;
pub fn classify_docker_receipts(
    directory: &Path,
    expectation: ReceiptExpectation,
    child_succeeded: bool,
) -> ReceiptOutcome;
```

`collect_docker_receipts` returns every safely parseable container ID plus diagnostics and never returns `Err`; malformed receipt metadata cannot hide a valid cidfile or stop cleanup. After cleanup and C parsing, classify with `CompleteScalarComparison` when the evidence reached complete comparison and gate phases, for either PASS or valid scalar FAIL; otherwise use `EarlyExit`. Accept the full exact order for a complete scalar result and only strict prefixes for earlier INVALID exits. Require four completions and three valid cidfiles for a complete scalar result. Reject duplicate, skipped, reordered, malformed, unexpected, missing-cidfile, and child-status-inconsistent receipts, but only after cleanup has run. Rerun the red command and require green.

- [x] **Step 5: Write ownership/cleanup tests red, then implement union cleanup**

Before implementing cleanup, add the library-level fake-Docker cases listed in Step 6, including the malformed-receipt live-container case and distinct ownership values. Run `cargo test --test week_one_gate docker_cleanup_` and record the expected failure. Then implement:

Tests build every `BTreeSet<ContainerId>` through `ContainerId::parse` and read IDs through `ContainerId::as_str`; no test constructs the private field directly.

Reuse Task 5's exact 16-byte attempt token and `<run-label>.<token>` ownership value. Before launch, list by full label and require zero matches. After host-group reaping, union valid cidfile IDs with label-list IDs. For each ID, inspect the ownership label and touch it only on exact match. Stop with five seconds, then kill/remove as needed. Re-query the full label and every recorded ID and require both sets empty.

Return a separate `CleanupProof`:

```rust
pub struct CleanupProof {
    pub owned_container_count: usize,
    pub cleanup_required: bool,
    pub all_recorded_ids_absent: bool,
    pub label_set_empty: bool,
}

pub fn clean_owned_containers(
    real_docker: &Path,
    ownership_value: &str,
    recorded: &BTreeSet<ContainerId>,
) -> Result<CleanupProof, GateRunError>;
```

A missing/different label on a cidfile ID is never touched and blocks tracked publication.

- [x] **Step 6: Make cleanup safety and concurrency tests green**

Rerun the Step 5 red command. With fake Docker state, require label-only, cidfile-only, overlapping, zero/one/several containers, failed stop requiring kill, unremovable container, label query failure, missing/different ownership, and final absence failure to pass. Prove a malformed receipt directory with a live owned container still yields a complete cleanup proof before INVALID classification. Test a run receipt with a missing cidfile while a label-only sweep still runs and a clean normal cleanup whose label sweep finds zero containers. At this library layer, prove `run_docker_control(DockerControl::ListByLabel(..))` reports a preexisting match and prove cleaning ownership value A never touches containers owned by distinct value B. Task 7's binary `FakeRuntime` owns the PATH/C-launch/publication assertions, random error/short-read cases, and two-attempt token construction.

- [x] **Step 7: Commit the executable shim and controls**

```sh
chmod 0755 tools/day5/docker
test -x tools/day5/docker
git add tools/day5/docker
git ls-files -s tools/day5/docker | grep '^100755 '
cargo test --test week_one_gate docker_ -- --nocapture
git diff --check
git add tools/day5/docker src/week_one_gate.rs tests/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "feat: contain day 5 Docker ownership"
```

#### Task 6 post-review hardening addendum (2026-08-26)

This corrects Task 6 implementation details without changing the frozen gate
contract or adding any Task 7 behavior:

- A recorded cidfile ID that Docker confirms absent (the normal `--rm` case)
  is already clean. An ownership inspect distinguishes that confirmed absence
  from a real daemon/query failure; only extant containers with the exact label
  can receive stop, kill, or remove controls, and final proof still requires
  every recorded ID absent plus an empty label query.
- The source guard structurally removes only `#[cfg(test)] mod ...` bodies,
  then inventories all remaining production text in both the library runner
  and binary. It has no helper-boundary cutoff and rejects raw Docker spawns
  appended after a test module or after the former `checked_source_text`
  boundary.
- Each run claims its reviewed `slot-<n>-<kind>` directory atomically at mode
  `0700`; its Docker-created leaf is exactly `container-id` below that directory
  and is never pre-created or checked before forwarding. Receipts bind the
  exact relative leaf path. The shim verifies the claimed directory identity
  and permissions before execution and after return, so occupation or
  replacement prevents forwarding or completion publication.
- The resolved real-Docker path is now an opaque `ResolvedDocker` capability
  with private storage and no public path getter, conversion, serialization,
  or shim-environment append operation. Fixture-C input resolution confines
  the raw path to the immediate canonicalize-and-wrap helper. Task 7 does not
  yet receive a Docker path; it must later add a separately reviewed opaque
  fixture-C launch request at its one fixed launcher. The full-production
  source audit inventories all direct process construction plus exact allowed
  call counts for `checked_probe` and the generic process-group helpers. It
  rejects qualified and aliased `Command` paths, raw real-Docker environment
  reads, wrappers, generic-runner aliases, raw pre-wrap probe reuse, and path
  serialization while still permitting the reviewed non-Docker tool probes.
- Docker controls use the existing capped isolated-process-group runner with a
  fixed ten-second local control timeout and `LC_ALL=C`, not an unbounded
  `Command::output` call or the gate deadline. The timeout is separate from
  fixture limits and covers the reviewed five-second Docker stop grace plus a
  bounded daemon margin. After the runner has reaped its group,
  `run_docker_control` rejects timed-out, interrupted, or SIGKILL-escalated
  metadata before any label or absence stdout parser can treat empty output as
  a success.
- `InspectAbsent` is a successful exact-ID `container ls --all --quiet --filter
  id=<validated-id>` query. Absence requires zero status, empty stderr, and
  empty stdout; daemon text is never parsed as proof. Cleanup rechecks exact
  ownership immediately before every destructive action, accepts a container
  that auto-removes after stop or kill, aggregates diagnostics while continuing
  with later independently proved owners, and always runs final label and
  per-ID absence proofs.

---

### Task 7: Orchestrate the complete attempt and all INVALID paths

**Files:**

- Modify: `src/week_one_gate.rs`
- Modify: `src/bin/week_one_gate.rs`
- Modify: `tests/week_one_gate.rs`
- Modify: `AGENTS.md`

- [x] **Step 1: Write the failing binary-owned orchestration tests**

Inside `src/bin/week_one_gate.rs`'s `#[cfg(test)]` module, define a private `FakeRuntime` that will implement the still-missing private `Runtime` trait for command execution, Git/source checks, randomness, Docker control, filesystem publication, and interruption. Add every orchestration test listed in Step 3 against the still-missing `run_week_one_gate_with_runtime`. Run `cargo test --bin week_one_gate orchestration_` and record the expected compile failure. Keep numerical parsing, decisions, report bytes, cleanup primitives, and publication primitives in the library; only binary sequencing is tested here.

Tests build every `BTreeSet<ContainerId>` through `ContainerId::parse` and read IDs through `ContainerId::as_str`; no test constructs the private field directly.

- [x] **Step 2: Implement the private runtime seam and exact binary sequence**

Define private `Runtime`, production `SystemRuntime`, `run_week_one_gate_with_runtime<R: Runtime>`, and the non-generic `run_week_one_gate` wrapper in `src/bin/week_one_gate.rs`. `Runtime` exposes a bounded `random_bytes(16)` operation; `SystemRuntime` fulfills it from `/dev/urandom`, while `FakeRuntime` returns exact, short, or failed results. Keep the final binary-owned C preflight explicit:

```rust
fn fixture_c_preflight<R: Runtime>(
    runtime: &R,
    initial: &InitialPreflight,
) -> Result<FixtureCInputs, GateRunError> {
    let tools = resolve_fixture_c_tools(initial)?;
    let bytes = runtime.random_bytes(16)?;
    let mut reader = Cursor::new(bytes);
    let inputs = finalize_fixture_c_inputs(initial, tools, &mut reader)?;
    require_no_preexisting_ownership(runtime, &inputs)?;
    Ok(inputs)
}

fn prepare_fixture_c_attempt_directories(
    initial: &InitialPreflight,
    inputs: &FixtureCInputs,
) -> Result<(), GateRunError>;
```

`require_no_preexisting_ownership` must call Task 6's `run_docker_control`/fixed `DockerControl::ListByLabel` path through the runtime rather than spawning Docker elsewhere. `prepare_fixture_c_attempt_directories` runs only after that preflight has proved the derived scratch leaves absent. It safely creates the shared `scratch/fixture-c` parent if needed, then atomically creates the receipts leaf with owner-only mode `0700` and verifies no group/other permission bits are set. Revalidate every existing ancestor against the canonical workspace before and after creation. Leave the derived raw leaf absent: the confirmed fixture-C harness owns its atomic creation through `prepare_fixture_c_output_paths` and `claim_fixture_c_raw_leaf`. If directory creation, permissions, or ancestor validation fails, do not launch C and classify the attempt INVALID under the safe reporting rules. Keep the exact production A/B operation in one private helper returning the live rows and typed result:

```rust
struct SyntheticAttempt {
    fresh: Vec<NgspiceMetric>,
    result: SyntheticResult,
    reproduced_decimal_fields: usize,
}

fn run_synthetic_fixture<R: Runtime>(
    runtime: &R,
    initial: &InitialPreflight,
    fixture: SyntheticFixture,
    interrupted: &AtomicBool,
) -> Result<SyntheticAttempt, GateRunError>;
```

Implement this order:

1. initial clean/output/hash/ngspice preflight only; do not resolve Cargo, Docker, randomness, fixture-C scratch, or receipts;
2. A ngspice child with 5-minute timeout, parse, exact frozen reproduction, local solve/compare;
3. B ngspice child with 5-minute timeout, parse, exact frozen reproduction, local solve/compare;
4. second clean-tree and HEAD check;
5. run `fixture_c_preflight`: resolve opaque `ResolvedCargo`, real Docker, and the one-entry shim before random bytes or ownership-label derivation. Those resolution failures have no label and use vacuous no-label safe-INVALID policy. Only after they succeed validate scratch/receipt paths, read the token, derive the label, and prove zero preexisting ownership; call `prepare_fixture_c_attempt_directories` and prove the receipts leaf exists with mode `0700` while the raw leaf is still absent. Immediately before the sole host C spawn, call only `ResolvedCargo`'s fixed snapshot recheck-and-launch boundary. Its observed identity failure is NotStarted after label derivation: do not spawn C, re-query that exact label, and publish only if it is proven empty and final source, target vacancy, portability, full A/B reaping, and cleanup/ownership trust also hold; a query failure, label match, or uncertainty publishes nothing. On success launch the exact ignored fixture-C child with a 45-minute timeout and child-only PATH. The request retains absolute canonical raw/evidence paths internally, but the exact child entries are `POWERSCOPE_FIXTURE_C_RAW_DIR=<validated workspace-relative derived raw>` and `POWERSCOPE_FIXTURE_C_EVIDENCE=<validated workspace-relative derived compact C>`; no absolute raw/evidence value may cross the launch boundary. The remaining exact entries are `POWERSCOPE_DAY5_DOCKER_LABEL=<run-label>.<32-hex-token>`, `POWERSCOPE_DAY5_DOCKER_RECEIPTS=<absolute private receipts directory>`, `POWERSCOPE_REAL_DOCKER=<absolute resolved path>`, and `PATH=<workspace>/tools/day5:<original PATH>`. Use the name-preserving Cargo launch path only through `ResolvedCargo` with argv `test --release --test fixture_c_openroad fixture_c_static_gate -- --ignored --exact --nocapture`; set no other Docker-related environment variable;
6. reap the host group; collect every parseable cidfile ID without returning early; union-clean the cidfile and label sets and build `CleanupProof`; parse or wrap C with the strict Task 3 grammar; choose `ReceiptExpectation::CompleteScalarComparison` from `FixtureCResult.scalar_phases_complete`, otherwise `EarlyExit`; then classify receipts and child-status consistency. Receipt diagnostics may make the attempt INVALID only after cleanup is proven;
7. final clean-tree and HEAD check;
8. render all four reports, including typed receipt counts/validity and `CleanupProof` fields in the decision; build `PortabilityContext` from the exact attempt token, every observed container ID, and exact approved scratch paths; scan portability, repeat target vacancy check, and publish A/B/C/decision;
9. return the typed decision.

Delete the temporary `GateRunError::NotImplemented` variant and the Task 1 orchestrator stub when this real wrapper lands; no compiled path may retain or return it.

A/B PASS, valid FAIL, or INVALID does not skip later safe fixture work. A preflight failure publishes nothing. The second or final source check failure publishes nothing. Unsafe Docker cleanup proof publishes nothing. Other post-start INVALID states publish portable diagnostics when final source identity and cleanup are trustworthy.

An interruption is not a safe reason to start another outside process. Check the shared interruption flag before B and again before C; if it is set, do not spawn the next child, mark every unattempted fixture INVALID, clean any already-started resources, and follow the safe INVALID reporting rules.

- [x] **Step 3: Run the red tests green and verify every stop/continue rule**

Cover GO, A KILL, B KILL, C KILL, multiple KILL, A INVALID while B/C still run, B INVALID while C still runs, early C INVALID with strict-prefix receipts, malformed receipts with cleanup still completed, complete four-call receipts on both C PASS and valid C FAIL, timeout wrapper, preflight failure, second source-check failure, final source/HEAD failure, unprovable cleanup, portability failure, occupied final target, partial publication, interruption during A that prevents B/C launch, and interruption after B that prevents C launch. Add `FakeRuntime` cases for a random-source error, fewer than 16 bytes, a pre-launch label match, receipt-directory creation failure, and unsafe receipt permissions; each must become INVALID before C launch or tracked publication. Add pre-spawn Cargo snapshot-change cases after label derivation: proven post-failure exact-label absence plus every safe proof publishes NotStarted INVALID, while label-query failure, match, or uncertainty publishes nothing, and no case starts C. In the successful launch case, inspect the temporary workspace at the launch boundary and assert that the receipts directory exists with mode `0700` while the raw leaf is absent for the harness to claim. Run two orchestration attempts with the same human label and distinct injected 16-byte values and prove their ownership values differ and one cannot clean the other's containers. Assert the fake runtime receives exactly the six named C-child environment entries, the exact Cargo argv, and no other Docker-related variable.

Assert call order and that no outside command occurs after a source-identity failure. Assert decision publication is always last. Add an actual fixed-launch-boundary red/green regression: construct the request with absolute internal raw/evidence paths, require the child to reject absolute values, then require it to observe exactly the validated workspace-relative `POWERSCOPE_FIXTURE_C_RAW_DIR` and `POWERSCOPE_FIXTURE_C_EVIDENCE` values.

Rerun `cargo test --bin week_one_gate orchestration_ -- --nocapture` and require all cases to pass.

- [x] **Step 4: Finish CLI behavior**

Print one plain final line to stdout for GO or KILL and one stable diagnostic line to stderr for INVALID/misuse. Do not print local paths, PATH, process IDs, container IDs, attempt tokens, or child raw output. Return codes: GO 0, KILL 2, INVALID/misuse 1.

- [x] **Step 5: Run focused and ordinary suites, then commit**

```sh
cargo fmt --check
cargo test --bin week_one_gate orchestration_ -- --nocapture
cargo test --all-targets
git diff --check
git add src/week_one_gate.rs src/bin/week_one_gate.rs tests/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "feat: run the complete week one gate"
```

**Task 7 implementation addendum (2026-08-26).** The red orchestration seam
was first compiled without its runtime implementation, then brought green with
24 fake-runtime cases. The binary keeps `Runtime`, `SystemRuntime`, and the
orchestrator private. The library supplies a separately reviewed opaque
`FixtureCLaunchRequest`: it owns `ResolvedDocker`, exposes only fixed safe
launch metadata to the fake runtime, launches only the frozen fixture-C Cargo
argv, filters inherited `DOCKER_*`, `COMPOSE_*`, and `POWERSCOPE_*` variables,
and installs exactly the six approved child names. The source guard inventories
that fixed-launch helper and rejects a second such process path. No live
ngspice, Docker, fixture-C, or gate decision was run while implementing Task 7.
Verification before this commit: `cargo fmt --check`, the 24-case focused
orchestration suite, and `cargo test --all-targets` all passed; the ordinary
suite retained one intentionally ignored live check.

#### Task 7 review revision (2026-08-27, jointly approved)

This revision replaces the former Task 7 safe-INVALID publication rules.

At runner start C host launch state NotStarted; Started immediately before sole fixed host-side C spawn; Cleaned only after C host group+descendants fully stopped/reaped and union cleanup valid. A NotStarted failure may publish portable A/B/C reports with each attempted fixture retaining recorded PASS/valid FAIL/INVALID, unattempted fixture Invalid and reproduction Unavailable, plus INVALID decision, only after final source, target vacancy, portability, ownership trust, full A/B group reaping, cleanup trust. Ownership is vacuously proven when no label derived. Publishable, non-exhaustive safe conditions include interrupt after fully reaped A/B before next child; random fail/short; Cargo/Docker/shim resolution fail; receipt creation/unsafe permissions; and an observed post-label Cargo identity recheck change after a fresh exact-label absence query succeeds. No child after interrupt; pure checks/render/publish allowed; A/B-invalid continue is subordinate. A NotStarted C path has zero fixture-child Docker calls, zero receipts, and zero owned containers; a derived-label absence query is a runner control, not a fixture-child call. Once label derived, label match/query fail/indeterminate => no publish. Unnamed NotStarted unproven ownership/reap/cleanup => no publish. Started publication requires Cleaned valid cleanup+final source+target+portability; missing/different ownership/uncertainty => no publish. Initial/output preflight, second/final source, occupied target, portability fail => no publish. Diagnostics exclude raw output, local/absolute paths, PATH, PIDs, container IDs, token, secrets/private data. A,B,C,decision order.

Implementation consequences/tests:

- Add private typed CLaunchState, transition before fixed launch call. Pre-A interruption no publish.
- Ensure Cargo/Docker/shim resolution occurs before ownership label derivation so those failures use vacuous no-label proof. Random failure before label. Receipt failure after successful label absence query can publish; query failure cannot.
- Safe pre-C INVALID publication helper must run final identity, preserve attempted A/B verdicts, create typed unattempted states, render/scan/vacancy/publish decision last. Never start child after interruption.
- Started launch-call failure still runs empty-set union cleanup and only publishes if Cleaned proof; Started interruption without cleanup proof no publish.
- Add tests: A completed verdict preserved/B+C unattempted; no-label random publishes; derived-label query failure no publish; full process group reaped; NotStarted interruption; Started interruption cleanup gating; launch-call failure transition; pre-A interruption no publish; tool/shim and receipt hazards classification; all existing cases.
- Add exact-byte portable-C wrapper and decision cases for every `FixtureCFailureClass`, including `NONE`, and scan every rendered class for forbidden data. A parseable compact INVALID C report remains byte-for-byte while the decision says `CHILD_REPORTED_INVALID`.
- Update previously wrong tests that expected no publication for safe cases. Preexisting label remains no publish.

**Host-reap implementation note (2026-08-27; no semantic change).** The
private `Runtime` C-launch boundary returns a typed outcome with explicit host
reap proof. A completed process-runner result is proven; the current production
mapping treats every `run_process_group` error as unproven unless a lower layer
later supplies an explicit proof. The runner still collects receipts and runs
union Docker cleanup after every Started outcome, but transitions to Cleaned
only when both the typed host proof and Docker cleanup proof are valid.

**Task 7 post-review boundary hardening (2026-08-27; no semantic change).**
`ResolvedDocker` captures one private sanitized Docker-daemon base environment
when the opaque capability is resolved. Every Docker control and the fixed
fixture-C shim use that same captured base: inherited `DOCKER_*`, `COMPOSE_*`,
and stale `POWERSCOPE_*` names are removed, locale is fixed to `LC_ALL=C`, and
the control keeps the captured PATH while fixture C replaces PATH with its
reviewed child-only path before adding its unchanged exact six named entries.
Tests inject this base directly rather than mutating Cargo's process-global
environment. The process-group runner returns a typed interruption without a
spawn when the flag was already recorded, then checks once more immediately
after the owned spawn and reaps the group before touching output if the flag
arrived during that boundary. This guarantees no target command starts after
an already-recorded flag; it does not claim kernel-atomic handling of a signal
that races the check. A and B now prove their host groups immediately after
each attempt: an unproven attempt stops before any later child or tracked
publication, while parse, reference, numerical, and verdict INVALID results
with proven reaping continue through the safe later fixtures.

#### Task 7 final-3 Cargo-launch amendment (approved)

This is a formal amendment to the completed Task 7 contract. It replaces only fixture-C Cargo resolution and launch behavior. `Runtime`,
`SystemRuntime`, fake runtime metadata, Docker controls, the exact Cargo argv,
workspace cwd, and the six installed fixture-C environment entries remain
otherwise unchanged. `FixtureCInputs` carries private `ResolvedCargo`, which
owns the absolute name-preserving launch path, canonical target, and the full
launch/target identity snapshot described in the final-3 design: file type,
raw symlink target, canonical path, and Unix device/inode/length/mode/mtime
seconds+nanoseconds/ctime seconds+nanoseconds for both launch and target. It exposes no
getter or reusable process interface: its one operation rechecks then launches
the fixed C command.

Resolve `ResolvedCargo`, Docker, and shim before token/label derivation. A
resolution failure has no label and follows the existing vacuous NotStarted
publication policy. After label derivation and the zero-preexisting-ownership
query, `ResolvedCargo` performs its immediate snapshot recheck. An observed
identity change is NotStarted, starts no C process, and must perform a new
exact-label absence query. It may publish only after that query proves empty
plus final source, target vacancy, portability, full A/B group reaping, and
cleanup/ownership trust; query failure, a match, or uncertainty publishes
nothing. The check is fail-closed for observed change, not kernel-atomic.

TDD separates actual-child success from snapshot-mutation zero-spawn cases.
Actual-child tests cover rustup-shaped Cargo with argv0 file stem `cargo`, an
ordinary Cargo-shaped fake, exact argv/cwd, exactly six installed environment
entries with no additional child-environment change, and exactly one direct
child. Mutation tests cover retarget, removal, non-executable, metadata, and
symlink-identity changes, plus publish/no-publish outcomes and no C spawn. Add
a source guard that permits only the one production direct Cargo launch at this
boundary, rejects any additional production Cargo process, and separately pins
the named `#[cfg(test)]` `real_machine_name_preserving_cargo_version_probe`.

The portable C state carries a typed `FixtureCFailureClass`: `NONE`,
`NOT_STARTED_PREFLIGHT`, `NOT_STARTED_CARGO_IDENTITY`,
`CHILD_REPORTED_INVALID`, `CHILD_EVIDENCE_INVALID`, `CHILD_TIMEOUT`,
`CHILD_TIMEOUT_FORCED`, `CHILD_INTERRUPTED`, `CHILD_INTERRUPTED_FORCED`, and
`CHILD_FORCED_TERMINATION`. Deterministic classification first distinguishes
NotStarted causes; then uses typed timeout/interruption/SIGKILL metadata; then
uses the compact report only to distinguish parseable INVALID from missing,
unparsable, or inconsistent evidence. A process-runner error with unproven host
reap publishes nothing. New portable C wrappers render their class discriminant
as `failure_code`; a copied parseable compact INVALID report remains byte-for-byte
unchanged and the decision reports `CHILD_REPORTED_INVALID`. Every decision
always renders `fixture_c_failure_class`, including `NONE`. Exact-byte wrapper
and decision tests cover every class and scan for forbidden data.

- [x] **Step 6: Implement the approved review revision**

Write the listed failing orchestration cases first, observe the existing
no-publication behavior where the revised policy permits portable INVALID
reports, then implement the private launch-state transitions and safe pre-C
publication path. Run the focused orchestration and source-guard suites,
formatting, all ordinary targets, and `git diff --check`; do not run live tools.

---

### Task 8: Prove the live A/B path and the clean committed runner

**Files:**

- Modify: `src/bin/week_one_gate.rs`
- Modify if a defect is found: `src/week_one_gate.rs`, `src/bin/week_one_gate.rs`, `tools/day5/docker`
- Modify: `AGENTS.md`

- [x] **Step 1: Add the ignored pinned-ngspice integration test**

Add beside the private binary implementation so the test calls the same initial preflight and `run_synthetic_fixture` helper as production:

```rust
#[test]
#[ignore = "requires Homebrew ngspice 47, native arm64, built with KLU"]
fn live_day5_ab_reproduces_all_frozen_rows_and_comparisons() {
    let request = RunRequest {
        run_label: "live-ab-check".into(),
        output_prefix: PathBuf::from(
            "docs/benchmarks/results/live-ab-check-unused",
        ),
    };
    let preflight = initial_preflight(&request).expect("pinned live preflight passes");
    let interrupted = AtomicBool::new(false);
    let runtime = SystemRuntime::new();
    let a = run_synthetic_fixture(&runtime, &preflight, SyntheticFixture::A, &interrupted)
        .expect("live fixture A completes");
    let b = run_synthetic_fixture(&runtime, &preflight, SyntheticFixture::B, &interrupted)
        .expect("live fixture B completes");
    let a_comparison = a.result.comparison.as_ref().expect("A comparison exists");
    let b_comparison = b.result.comparison.as_ref().expect("B comparison exists");
    assert_eq!((a.fresh.len(), a_comparison.rows.len(), a_comparison.gated_count()), (1, 1, 1));
    assert_eq!((b.fresh.len(), b_comparison.rows.len(), b_comparison.gated_count()), (100, 100, 49));
    assert_eq!(a.reproduced_decimal_fields + b.reproduced_decimal_fields, 202);
}
```

It must call the same production preflight and A/B functions as the binary, reproduce all 101 rows and 202 decimal fields exactly by comparing minimum volts and peak seconds before unit conversion, then test the converted `ReferenceMetric` values separately and assert A 1/1 and B 49/100 gated counts. It must not write tracked evidence.

Mark Step 1 complete and commit the test before running it, because the test's own `initial_preflight` requires a clean tree:

```sh
git add src/bin/week_one_gate.rs docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "test: add live A/B reproduction check"
```

- [x] **Step 2: Verify from a cold ordinary checkout**

Before running the live test's clean-tree preflight, inspect every status entry:

```sh
git status --porcelain=v1 --untracked-files=all
```

Account for every entry. Each entry must be committed, added to `.gitignore` as a reviewed tracked change, or removed after inspection. Known Graphify planning scratch includes `graphify-out/.graphify_learning.json`, `graphify-out/.vocab.txt`, and `graphify-out/reflections/`; inspect and remove only those exact untracked paths when they remain tool-generated scratch, never with a broad clean command. Task 1 has already uninstalled the Graphify hooks, so the task commits must not recreate the tracked graph or these scratch files. Confirm that the same status command is empty before continuing.

```sh
cargo fmt --check
cargo test --all-targets
cargo test --test fixture_c_openroad fixture_c_output_preflight_rejects_a_symlink_parent_that_escapes_the_workspace -- --exact
cargo test --test fixture_c_openroad fixture_c_output_preflight_rejects_an_in_workspace_symlink_alias_of_evidence -- --exact
git status --porcelain=v1 --untracked-files=all
cargo test --release --bin week_one_gate live_day5_ab_reproduces_all_frozen_rows_and_comparisons -- --ignored --exact --nocapture
git diff --check
```

Expected: ordinary tests pass without outside tools; both isolated regressions pass; the status command immediately before the live test prints nothing; the explicit A/B test reports exact 101-row reproduction and passing frozen comparisons. If that status command prints any entry, stop, inspect and account for it under the same exact-path rule above, and do not run the live test until the command is empty.

**Verified 2026-08-27 at HEAD `264ba51d7ff452214155e20aee52392302932ef2`:** the clean live A/B run passed with fresh rows A=1 and B=100; comparison rows/gated counts A=1/1 and B=100/49; and all 202 frozen decimal fields reproduced exactly. The status was clean immediately before and after the run. This completes only Step 2; Steps 3–4 remain pending reviewer reapproval and the final clean review record.

- [x] **Step 3: Obtain independent implementation review before measurement**

Give the reviewer the frozen contract, approved design, this plan, full diff, and verification output. Address every Important finding. Measurement may not begin until the independent reviewer and Codex both confirm every Important finding is resolved; any uncertainty counts as unresolved. Re-run all affected tests after each fix. Do not refresh Graphify between review rounds.

- [x] **Step 4: Commit reviewed implementation and prove cleanliness**

First inspect the status. If review caused changes, commit them with a focused message such as:

```sh
git status --short
git add Cargo.toml Cargo.lock src/lib.rs src/week_one_gate.rs src/bin/week_one_gate.rs tests/week_one_gate.rs tests/fixture_c_openroad.rs tools/day5/docker docs/superpowers/plans/2026-08-25-week-one-gate.md AGENTS.md
git commit -m "fix: close day 5 runner review findings"
```

Then prove the reviewed tree is clean and record its commit:

```sh
git status --short
git log -1 --format=%H
```

The final status command must print nothing.

Mark every completed checkbox through this Step 4 in the plan and include the plan in the reviewed implementation commit. Before that commit, run `git status --porcelain=v1 --untracked-files=all` and account for every entry: each must be committed, added to `.gitignore` as a reviewed tracked change, or removed after inspection. Known Graphify planning scratch includes `graphify-out/.graphify_learning.json`, `graphify-out/.vocab.txt`, and `graphify-out/reflections/`; inspect and remove only those exact untracked paths when they remain tool-generated scratch, never with a broad clean command. Task 1 uninstalled the Graphify hooks, so task commits must not regenerate tracked graph files. After the measurement commit, require status to be empty and do not edit the plan or any other file until the measurement command has exited.

**`final-1` INVALID attribution and corrective history (2026-08-27):** The clean attempt at HEAD `78583124fadbe94af3152c4014c7d05d2e931a62` produced four non-authoritative INVALID audit reports: `docs/benchmarks/results/2026-08-25-week-one-gate-a.txt`, `docs/benchmarks/results/2026-08-25-week-one-gate-b.txt`, `docs/benchmarks/results/2026-08-25-week-one-gate-c.txt`, and `docs/benchmarks/results/2026-08-25-week-one-gate-decision.txt`. Fixture A and B completed PASS, but C stopped before its test and before Docker because that HEAD already canonicalized the selected PATH `cargo` candidate, losing the rustup-shaped launch path's cargo argv0 identity. Final-1 therefore did not observe an absolute raw/evidence-path rejection; its receipt directory was empty and its raw and compact leaves were absent. The absolute raw/evidence mismatch was a latent defect found by inspection: `FixtureCLaunchRequest` kept validated absolute internal paths but would have passed them in `POWERSCOPE_FIXTURE_C_RAW_DIR` and `POWERSCOPE_FIXTURE_C_EVIDENCE`, which the fixture test would reject unless workspace-relative. Commit `21bfbad1a5cc993a231a17fce68fd85c4a87b679` fixed that latent child-boundary defect while preserving absolute internal validation; it did not change Cargo resolution, and its review missed the already-existing launch-identity defect. Preserve all four files byte-for-byte as non-authoritative audit evidence. This history does not complete the final measurement or authorize a GO/KILL decision.

- [x] **Step 4a: Complete and record the focused actual-boundary correction**

The latent output-path correction was completed red then green in commit `21bfbad1a5cc993a231a17fce68fd85c4a87b679` (`fix: pass relative fixture-c outputs`). Its regression constructs the fixed launch request with absolute internal raw/evidence paths, first fails because the child sees absolute values, then passes only when the actual child boundary receives the validated workspace-relative values. It did not reproduce final-1, which had already stopped at Cargo launch identity. Focused fixture-output, source-guard, and orchestration checks, `cargo fmt --check`, `git diff --check`, and `cargo test --all-targets` passed without Docker, fixture C, a final gate run, or Graphify.

- [x] **Step 4b: Independently review and approve the final-1 audit evidence**

The independent evidence review approved preserving the four exact final-1 files as non-authoritative INVALID audit evidence: A SHA-256 `25c7d3e32d01262a253a48c01a611b2614ab99b7f39904934083b1137bf2ddd6`, B `1b261e6327f8c229712fdf47478d3dd0a80aba87abf09c8bd9310bb3d5daa3c0`, C `31771dab84631180aad421f416ac9a2d5177287fb754f499fd1c21599174d86a`, and decision `6ae8b5ac2055140d24de71fd423d13e6f4e85f9b102fb3ec412af9d16a96a8fc`. Stage only these four unchanged files with `AGENTS.md` and this plan in the focused audit-evidence commit; do not stage the results directory as a whole.

- [x] **Step 4c: Obtain fresh independent review of the corrective implementation and plan**

Give the reviewer commit `21bfbad1a5cc993a231a17fce68fd85c4a87b679`, its actual-boundary red/green evidence, the full non-live verification output, and this corrective plan revision. Resolve every Important finding and rerun affected checks. The prior implementation review at `986b627a71e73585f56aa70c85bf8810e1511517` predates the correction and is not approval of this code/plan revision; final-2 may not run until this fresh review is approved.

**Approved 2026-08-27 at HEAD `96b5ff34d276b9070df2c39f6d0f6bf2c7c9e29a`:** The independent Codex reviewer **APPROVED** the corrective implementation with no Critical, Important, or Minor findings. `cargo fmt --check`, `cargo test --all-targets` (434 active passed; 2 intended live tests ignored), `git diff --check`, and `git status --porcelain=v1 --untracked-files=all` passed or were empty.

- [x] **Step 4d: Commit the final clean review record and prove cleanliness**

After Step 4c approval, record the reviewer decision and any fixes in a focused commit. Then record its SHA and prove `git status --porcelain=v1 --untracked-files=all` is empty. This clean reviewed state is required before final-2.

**Plan approval record:** Claude Opus explicitly **APPROVED** the complete exact plan revision SHA-256 `52ad72e86608d98f3c69e8eaa4672ca10a0a6df6d2f3a8393fd2cf76e3cca738` with no blocking issues. Codex independently approves the same requirements unchanged. No non-blocking wording suggestion changed the approved revision.

- [x] **Step 5: Run the consumed final-2 day-5 command**

The single-use final-2 command ran at reviewed commit `f9b2f66a2c8745c5fe3454268b0b584c3a25c823`:

```sh
PATH=/Users/bhrugusetlur/.cargo/bin:$PATH cargo run --release --bin week_one_gate -- --run-label final-2 --output-prefix docs/benchmarks/results/2026-08-27-week-one-gate-final-2
```

It published non-authoritative INVALID evidence. A and B passed; C was INVALID before Docker with zero receipts and zero owned containers. This label and prefix are consumed even though the run did not produce a valid measurement.

- [x] **Step 6: Independently approve final-2 audit evidence and record the diagnosis**

The reviewer approved these unchanged final-2 audit files: `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-a.txt` SHA-256 `282a3d806c66a7010700661d631cd70fab11b326ff413d9703747594a468b27c`; `...-b.txt` `a549fdc49a6a3b5a72743996e5c2ed1b8b3c2ac6ab9d8c55b5ab9226a27d84d8`; `...-c.txt` `31771dab84631180aad421f416ac9a2d5177287fb754f499fd1c21599174d86a`; and `...-decision.txt` `090993bd577c29469e4e5f134d57e7fdb70270e455045e23b82989a625763dc8`. The root cause is a Cargo launch-identity defect: canonicalization replaced a rustup-shaped name-preserving `cargo` launch path with its canonical target, losing cargo argv0 before the fixture-C process could create evidence. This is not a Docker, solver, fixture, or frozen-input result. Preserve all four files byte-for-byte as non-authoritative audit evidence.


- [x] **Step 7: Obtain joint approval of the final-3 Cargo-launch design revision**

Initial preflight captures injectable `CARGO` but does not resolve it. After A/B and the second source check, Cargo/Docker/shim resolution completes before random bytes or label derivation, so failure has vacuous no-label ownership. If captured CARGO is present, it must be a nonempty absolute OS-aware Cargo filename and validate or fail with no PATH fallback; otherwise selection uses the first existing `cargo` candidate from absolute PATH entries and fails if that candidate is invalid. `FixtureCInputs` owns opaque `ResolvedCargo`, with a full launch `symlink_metadata`/raw-link/canonical-target/target-metadata identity snapshot and no path getter or general spawn reuse. Immediately before the sole fixture-C host spawn it rereads and exactly compares that snapshot, failing closed for any observed retarget, removal, non-executable, metadata, or link-identity change; it does not claim kernel-atomic protection against a local race after that check. This after-label failure is NotStarted: it starts no C child and may publish only after a new exact-label absence query succeeds plus final source, target vacancy, portability, A/B reaping, and cleanup/ownership trust; a query failure, match, or uncertainty publishes nothing. It executes only the unchanged name-preserving launch path with argv0 file stem `cargo`, the exact existing Cargo argv, and workspace cwd. It does not special-case rustup, shell out or probe Cargo in production, launch canonical rustup with forced argv0, add any further child-environment change, change the solver or Docker path, or change frozen inputs. The source guard permits exactly one production direct Cargo launch at the fixed fixture-C boundary, rejects any added production Cargo process, and separately pins the named test-only version probe. Send this exact design/plan revision to Claude Opus and obtain explicit approval; Codex must approve the same unchanged revision. AGENTS.md and the approval commit message, rather than this self-referential plan text, record the exact approved design and plan SHA-256 values. Do not implement before both approvals.

**Joint approval record (2026-08-27):** Claude Opus **APPROVED** the exact final-3 design SHA-256 `3fc640990c1cdfc8c2fd402a5ddb49206a0adcb31ad1057033b27a5f405ad19b` and plan SHA-256 `40521acd840d11325304d9afca7e6ce72c8b29e4bfc160676651c3c4d9da4714` with no blocking issues. Codex independently approves the same requirements unchanged. No non-blocking wording suggestion changed the approved revision.

- [x] **Step 8: Commit the approved final-3 design and audit evidence before implementation**

Only after Step 7, record the exact approved design and plan SHA-256 values in `AGENTS.md` and the approval/audit commit message. Stage `AGENTS.md`, this design, this plan, and exactly `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-a.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-b.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-c.txt`, and `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-decision.txt`. Verify the four audit hashes again, commit this joint approval record, and prove `git status --porcelain=v1 --untracked-files=all` is empty. Do not edit or stage any other evidence path and do not begin implementation before this clean documentation/evidence commit.

- [x] **Step 9: TDD the final-3 Cargo-launch identity correction**

First add ordinary actual-process tests and observe the current red behavior: a rustup-shaped `cargo`-to-fake-rustup symlink fails because current resolution loses the cargo argv0 identity. Make it green only when the actual child sees argv0 file stem `cargo`. Add an ordinary real-Cargo-shaped fake actual-child success case; exact unchanged Cargo argv, workspace cwd, exactly six installed child environment entries with no further child-environment change, and exactly one direct child; `CARGO` precedence, invalid-present-`CARGO` rejection without PATH fallback, invalid-first-PATH-no-skip, and absolute-entry cases. Separately add snapshot-mutation zero-spawn cases for retarget, removal, non-executable, metadata, and symlink-identity changes; each proves no C spawn, and covers both publishable post-failure exact-label absence and no-publication label-query failure/match/uncertainty. Add source-guard cases that pin the sole production direct Cargo launch, reject an added production Cargo process, and separately pin the named test-only version probe. Add exact-byte portable-C wrapper and decision cases for every `FixtureCFailureClass`, including `NONE`; prove copied parseable compact INVALID reports remain unchanged while the decision says `CHILD_REPORTED_INVALID`, and scan every class for forbidden data. Implement only the approved two-identity selection/recheck and portable failure-class behavior. Keep every test non-live; do not run Docker, fixture C, the gate, Graphify, or hooks.

**RED/GREEN evidence (2026-08-27):** `cargo test --bin week_one_gate cargo_identity_launches_the_name_preserving_path_with_exact_child_boundary -- --nocapture` first failed because the canonicalized fake rustup target saw a non-`cargo` argv0. After the name-preserving `ResolvedCargo` snapshot/recheck boundary and typed C failure renderers, that command passed, as did `cargo test --bin week_one_gate cargo_identity -- --nocapture`, `cargo test --test week_one_gate report_fixture_c -- --nocapture`, and `cargo test --test week_one_gate docker_inventory -- --nocapture`. The ignored real-machine version probe was added but not run; no Docker, fixture C, gate, Graphify, or hooks ran.

**Fix-round RED/GREEN evidence (2026-08-27):** the ordinary child-INVALID parser regression first failed because portable evidence was empty; it now passes only for the reviewed early INVALID phase prefix. The decision renderer now always appends the stable failure class, including `NONE`, and the Cargo snapshot recheck is consumed at the opaque fixed-launch process boundary. The ignored probe remains unrun.

**Fix-round 4 RED/GREEN evidence (2026-08-27):** the literal report produced by `render_fixture_c_failure_evidence(..., rendered_report=None)` first failed with empty portable evidence; the post-label identity test then failed because the old path performed three label queries and cleanup instead of one fresh absence query, and the classification matrix exposed runner interruption plus SIGKILL as `CHILD_INTERRUPTED` instead of `CHILD_INTERRUPTED_FORCED`. Commit `5023688266cd67a1ae15ff107498f3f2e2905f35` makes those tests green and completes the actual ordinary/symlink child boundary, injected Cargo-selection matrix, five launch-boundary mutations, post-label no-publication matrix, orchestration failure-class matrix, second-production-Cargo source-guard mutation, and OS-aware `cargo`/`cargo.exe` candidate. `/Users/bhrugusetlur/.cargo/bin/cargo test --quiet --test week_one_gate` passed 163 tests; `/Users/bhrugusetlur/.cargo/bin/cargo test --quiet --bin week_one_gate` passed 70 with the two intended probes ignored; and the fresh `/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet` passed every ordinary target with three intended ignored tests. The ignored real-machine probe, Docker, fixture C, final gate, Graphify, and hooks remained unrun.

**Fix-round 5 RED/GREEN evidence (2026-08-27):** parser mutations first remained portable when producer `failure_code` or `failure_reason` was missing, duplicated, reordered, malformed, or mismatched; the immediate-post-spawn test captured child output because the Started callback still ran after interruption and pipe setup; and the full orchestration matrix did not compile until all five Cargo identity mutations were exposed by the fake runtime. A further RED self-review case rejected the producer's exact approved relative scratch path before portability context was derived from its exact command. Commit `c0b9983450fdd1aef68f38fd963af51306dd8f2e` makes every case green: the producer header and stable category are exact, the callback runs immediately after the retained successful OS spawn, and all five mutations cover exact-label absence plus query error, match, malformed output, and abnormal completion through `Runtime::run`. Focused results were 2 parser tests, 4 spawn-state tests, 5 publishable mutation attempts, 20 fail-closed mutation/observation attempts, and 1 source-guard test. `/Users/bhrugusetlur/.cargo/bin/cargo fmt --check` and `git diff --check` passed. The fresh `/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet` passed target groups 147; 3; 70 with 2 intended ignored; 1; 52 with 1 intended ignored; 13; and 168. The ignored real-machine probe, Docker, fixture C, final gate, Graphify, hooks, and scratch cleanup remained unrun.

- [x] **Step 10: Fresh independent review and clean final-3 review record**

Run the focused ordinary tests, source guard, formatting, all ordinary targets, and `git diff --check`. Before final-3, run the ignored `#[cfg(test)]` side-effect-free `real_machine_name_preserving_cargo_version_probe` with fixed `--version` and require stdout `cargo `; it starts no fixture-C target child. Also run a fake-shim boundary check proving the unchanged absolute private receipt directory reaches the existing shim boundary without Docker or fixture C. Read-only confirm final-1 attribution: final-1 HEAD canonicalized PATH Cargo before C, `21bfbad` did not change that resolver, and final-1/final-2 receipt directories were empty with raw and compact leaves absent. Obtain fresh independent review of the code, tests, and exact approved plan. Resolve findings, then commit the reviewed correction and prove `git status --porcelain=v1 --untracked-files=all` is empty. Do not run final-3 until that clean review-record commit exists.

**Step 10 verification and review record (2026-08-27 at code HEAD `5371da4e99b2d97374593fccb26a182a769a5c01`):** The ignored `real_machine_name_preserving_cargo_version_probe` passed (1); the fake `docker_shim_injects_only_the_reviewed_arguments_and_records_receipts` check passed (1) without real Docker; and `source_guard_rejects_` passed (5). `cargo fmt --check` exited 0; fresh `cargo test --all-targets --quiet` exited 0 with groups 147, 3, 72 with 2 intended ignored, 1, 52 with 1 intended ignored, 13, and 172; `git diff --check` passed; and full porcelain status was empty. Read-only attribution confirmed final-1 canonicalized PATH Cargo before C while `21bfbad` left that resolver unchanged, and final-1/final-2 raw and compact leaves were absent with receipt directories empty. Fresh independent whole-change review found two Important issues; the fix wave at `957a5d1d04ffda6e81a107c2cc8d9147990e9f57`/`5371da4e99b2d97374593fccb26a182a769a5c01` addressed both. Its sole scoped re-review found exact-approved-plan compliance YES and Ready for final-3 YES, with no Critical, Important, or Minor findings. Graphify refresh remains deferred to Task 9 after final evidence; hooks remain absent and the merge driver registered. At this pre-run checkpoint no Docker, fixture C, final gate, Graphify refresh, or scratch cleanup had run and the final-3 label and prefix were unused. Final-3 subsequently ran once under Step 11; its non-authoritative INVALID audit record is below.

**Step 10 final-review fix RED/GREEN record (2026-08-27):** whole-change review found that every no-callback launch was still rendered as `NOT_STARTED_CARGO_IDENTITY`, `ResolvedCargo` remained cloneable/reusable, the production launch-chain guard was incomplete, and the design status was stale. The new orchestration tests first reported the wrong Cargo-identity class for interruption, OS spawn failure, and request validation; source mutations for a second request creation/execution, an execution wrapper, and an extra ignored-probe `.args(...)` call were all accepted. Commit `957a5d1d04ffda6e81a107c2cc8d9147990e9f57` makes those tests green with a typed pre-spawn cause, consumes non-clone `ResolvedCargo` into the sole request, and pins the exact request creation, runtime handoff, request execution, fixture process, and lower runner counts. Focused results were 5 source-mutation tests, 8 full source-inventory tests, 3 publishable non-identity pre-spawn attempts, 12 fail-closed pre-spawn/label-observation attempts, 5 publishable identity mutations, 20 fail-closed identity-mutation/label-observation attempts, and all 4 OS-spawn boundary tests. `/Users/bhrugusetlur/.cargo/bin/cargo fmt --check` passed; the fresh `/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet` passed target groups 147; 3; 72 with 2 intended ignored; 1; 52 with 1 intended ignored; 13; and 172; and `git diff --check` passed. Approved requirements are unchanged. No ignored probe, Docker, fixture C, final gate, Graphify refresh, hook, or scratch cleanup ran; Step 10 re-review and its clean review record remain open.

- [x] **Step 11: Run the one approved final-3 day-5 command (consumed INVALID)**

After Step 10 only, use the reserved single-use label and prefix:

```sh
PATH=/Users/bhrugusetlur/.cargo/bin:$PATH cargo run --release --bin week_one_gate -- --run-label final-3 --output-prefix docs/benchmarks/results/2026-08-27-week-one-gate-final-3
```

Do not edit any file while it runs. This label and prefix are single-use even if publication fails or the terminal result is INVALID; any later attempt needs a newly jointly approved label and output prefix. Expected terminal result is exactly one of GO (0), KILL (2), or INVALID (1). INVALID does not authorize a decision.

**Step 11 run record (2026-08-27):** The command above ran once at code HEAD `3644f2d89ac4246ed557e67bcc96a68a81f644ad`, exited 1, and printed `PowerScope week-one gate: INVALID`. A and B were `COMPLETE`/`PASS`; the published C report was `CHILD_EVIDENCE_INVALID`; and the aggregate result was `INVALID`. The private ignored scratch report `scratch/fixture-c/day5-final-3-c.txt` said `PASS`, but it is non-authoritative. The sole observed cause was three 64-byte lowercase-hex cidfiles with no LF while the parser required one LF. The exact final-3 label query was empty, and read-only inspection found all three IDs absent. No GO/KILL decision was produced.

- [x] **Step 12: Verify and preserve the consumed final-3 INVALID audit evidence**

The four published reports are preserved byte-for-byte as non-authoritative audit evidence. Their verified SHA-256 values are: A `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-a.txt` `37e1d077b0fcb43587612f3c235c623dea2d3f12b418367924d819277c895a66`; B `...-b.txt` `49b6951eaf88912e805cdf0ea884da38555d857d39ff69bc21f0a46d4b8a8c29`; C `...-c.txt` `e584eb178606929692da77e280f90ce505bdae59ae8d1bfd417b242950fd75fe`; and decision `...-decision.txt` `6a3fcb3447cfa95e92e8f0097d9762355e4f47249c7be95370f835187bb866d7`. The published C is the `CHILD_EVIDENCE_INVALID` wrapper, not the private scratch PASS. The exact run label and output prefix are consumed. This is not valid gate evidence and does not authorize GO/KILL. Any final-4 attempt requires new joint Claude/Codex approval and a new single-use label and output prefix. Graphify remains deferred to Task 9 under the approved ruling.

### Final-3 audit record

Final-3 produced four portable files and no authoritative decision:

- A: `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-a.txt` — SHA-256 `37e1d077b0fcb43587612f3c235c623dea2d3f12b418367924d819277c895a66`
- B: `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-b.txt` — SHA-256 `49b6951eaf88912e805cdf0ea884da38555d857d39ff69bc21f0a46d4b8a8c29`
- C: `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-c.txt` — SHA-256 `e584eb178606929692da77e280f90ce505bdae59ae8d1bfd417b242950fd75fe`
- decision: `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-decision.txt` — SHA-256 `6a3fcb3447cfa95e92e8f0097d9762355e4f47249c7be95370f835187bb866d7`

The exact final-3 label query was empty, and all three IDs found in the private cidfiles were absent on read-only inspection. The four files are audit evidence only. Do not rerun or reuse this label or prefix. A later final-4 attempt needs a newly jointly approved design and plan plus a new label and output prefix.

### Final-4 R1 correction: accept the observed Docker cidfile EOF form

The final-3 audit is preserved in commit `a1428e159b817f8156864c10f16b864c14d1186e` and in the four unchanged, non-authoritative `INVALID` reports listed above. It produced no GO/KILL decision. The private final-3 C scratch report remains non-authoritative. Before implementation, perform a read-only diagnosis preflight that re-reads the final-3 receipt diagnostics and private scratch artifacts, confirms that the parser enumerated every invalidation cause, and records that diagnosis without treating the scratch `PASS` as evidence. The only observed cause is three cidfiles containing exactly 64 lowercase-hex bytes with no LF while `parse_day5_cidfile` required one LF. Do not infer any other cause.

This R1 correction is limited to `parse_day5_cidfile`, focused helpers and tests, factual documentation/status, and the final-4 protocol. It does not change frozen fixtures, the solver, thresholds, Docker commands, shim forwarding, child argv/cwd/environment, receipt format, receipt order or counts, cidfile namespace, cleanup ownership, label checks, publication rules, or source guards. Do not edit `tools/day5/docker`; do not rewrite or normalize a cidfile after Docker returns. Keep `ContainerId::parse` unchanged. Parse cidfiles only after the host fixture-C child has been reaped.

The parser contract is exact and byte-based:

- `parse_day5_cidfile` first requires `symlink_metadata` to identify a regular, non-symlink file. A directory, symlink, missing path, or unreadable path is invalid.
- It reads the file once. It accepts either exactly 64 bytes at EOF, all ASCII `[0-9a-f]`, or exactly those 64 bytes followed by one LF byte at EOF. It strips only that one LF before passing the full 64-byte token to the unchanged `ContainerId::parse`.
- It rejects empty input, 12 bytes, every length at or below 63, 65 all-hex bytes, 128 bytes, uppercase or mixed-case hex, any non-hex or non-ASCII byte, leading or embedded LF, CR or CRLF, two LF bytes, spaces or tabs, a `sha256` prefix, NUL or other padding, and every other length or byte form. It does not trim whitespace and it makes no writes.

The focused fake-Docker test must write the real observed form with `printf '%s'` and exercise the complete four-call sequence with three no-LF cidfiles. A separate explicit unit case keeps the one-final-LF form compatible. Both accepted forms must be byte-identical before and after parsing. Malformed and empty inputs remain `INVALID` and fail closed. Existing receipt/order/count, namespace, ownership, label, cleanup, publication, and source-guard tests remain required; a complete scalar comparison still requires four completed calls and three valid cidfiles.

Claude Opus returned `APPROVE` with no blocking issue for this exact R1 revision. Codex independently approved the same unchanged requirements. The post-edit design and plan hashes are recorded in `AGENTS.md` after the edits; they describe the exact approved files after this update.

- [x] **Step 13: Record the approved R1 design and reserve final-4**

Record the joint approval in the design and plan, update the factual status in `AGENTS.md`, and reserve these single-use values:

```text
run label: final-4
output prefix: docs/benchmarks/results/2026-08-27-week-one-gate-final-4
reservation date: 2026-08-27
```

The reservation date remains 2026-08-27 even if the command runs later. Do not reuse final-3's label or prefix. Do not claim a GO/KILL result from final-3 or from any private scratch report. After this documentation edit, compute both file hashes and put the exact values in `AGENTS.md`; do not invent implementation or review commit hashes.

- [x] **Step 14: Run diagnosis insurance before touching code**

Read only `scratch/fixture-c/day5-final-3-c.txt`, the final-3 private Docker receipt directory, and the four final-3 published reports. Confirm the observed three no-LF 64-byte cidfiles, the complete private C `PASS` scratch, the wrapper's `CHILD_EVIDENCE_INVALID`, and the absence of all final-3 owned containers. Confirm that the final-3 label query and every recorded-ID absence check succeeded. Record this as a preflight diagnosis in the task ledger/`AGENTS.md`; do not change the reports, delete scratch, run Docker, run fixture C, or treat the private C report as authority. If the read-only diagnosis finds another invalidation cause, stop and reopen the R1 approval rather than broadening this plan.

**Step 14 diagnosis record (2026-08-27):** The preserved private C report
`scratch/fixture-c/day5-final-3-c.txt` is a complete `PASS` report: all eleven
phases are `PASS`, the binding gate is `PASS`, and the frozen scalar comparison
is `PASS`. It remains non-authoritative because the outer final-3 run did not
validate its receipts. The preserved Docker receipt directory has four
`FORWARDED` attempts and four `SUCCESS` completions in the required order. Its
three cidfiles are regular files containing exactly 64 lowercase-hex ASCII
bytes with no final LF:

- `slot-2-input-hash-run/container-id` — exactly 64 lowercase-hex ASCII bytes, no final LF; its preserved prior absence check succeeded
- `slot-3-openroad-version-run/container-id` — exactly 64 lowercase-hex ASCII bytes, no final LF; its preserved prior absence check succeeded
- `slot-4-openroad-export-run/container-id` — exactly 64 lowercase-hex ASCII bytes, no final LF; its preserved prior absence check succeeded

The published C wrapper is `status=INVALID` with
`failure_code=CHILD_EVIDENCE_INVALID`; its `docker_receipts_valid=false` and
`docker_cidfile_count=0` are the downstream result of the current parser
requiring one final LF, which rejected each observed no-LF cidfile. The full
preserved diagnostic inventory is:

1. Receipt-collection `slot-2-input-hash-run/container-id`: `does not end with one newline`.
2. Receipt-collection `slot-3-openroad-version-run/container-id`: `does not end with one newline`.
3. Receipt-collection `slot-4-openroad-export-run/container-id`: `does not end with one newline`.
4. Cidfile-binding validation `slot-2-input-hash-run/container-id`: `does not end with one newline`.
5. Cidfile-binding validation `slot-3-openroad-version-run/container-id`: `does not end with one newline`.
6. Cidfile-binding validation `slot-4-openroad-export-run/container-id`: `does not end with one newline`.
7. `strict receipt event prefix permits 3 through 3 valid cidfile IDs but has 0`.
8. `complete scalar comparison requires the exact four-call receipt sequence`.

Items 7–8 are downstream consequences of the same three cidfile parse
rejections, not independent root causes. The four
published final-3 reports remain byte-identical at their recorded hashes. The
preserved final-3 diagnostics record four attempts, four completions, zero
accepted cidfiles, zero owned containers, no cleanup requirement, an empty
exact-label query, and successful absence checks for every recorded ID. No new
Docker query was run for this diagnosis. No invalidation cause beyond the
cidfile EOF-form mismatch and its resulting accepted-cidfile count of zero was
found; attempts, completions, label absence, ID absence, ownership, and
cleanup were all otherwise valid. This is the sole root cause, and the
approved final-4 R1 correction may proceed.

Commit the diagnosis record alone before implementation, for example:

```sh
git add AGENTS.md docs/superpowers/plans/2026-08-25-week-one-gate.md .superpowers/sdd/2026-08-25-week-one-gate/progress.md
git commit -m "docs: record final-3 cidfile diagnosis"
```

- [x] **Step 15: Add the raw-byte RED tests for `parse_day5_cidfile`**

In the private unit-test module beside `src/week_one_gate.rs:parse_day5_cidfile`, add a table-driven test named `parse_day5_cidfile_accepts_exact_64_lower_hex_at_eof` with a no-LF 64-byte token. Add `parse_day5_cidfile_accepts_exact_64_lower_hex_with_one_lf` for the explicit compatibility form, and `parse_day5_cidfile_rejects_every_non_contract_form` for the complete rejection list: empty, 12, 63 and shorter, 65 all-hex, 128, uppercase/mixed case, non-hex/non-ASCII, leading/embedded LF, CR/CRLF, two LF, spaces/tabs, `sha256` prefix, NUL/padding, directory, symlink, missing, and unreadable. Add `parse_day5_cidfile_preserves_bytes_and_makes_no_writes`, which snapshots each accepted file before and after the call. Keep a direct assertion that the unchanged `ContainerId::parse` contract still accepts its existing forms while the cidfile reader requires 64 bytes.

Run the new no-LF test before changing production code:

```sh
/Users/bhrugusetlur/.cargo/bin/cargo test --lib parse_day5_cidfile_accepts_exact_64_lower_hex_at_eof -- --nocapture
```

Expected RED result: the test fails because the current parser requires a final LF. Do not accept a compile-only result as RED; the test must reach the current parser and fail on the observed behavior. Commit the focused RED test and plan/guide checkbox update with `test: cover final-4 cidfile forms` only after `git diff --check` passes.

**Step 15 RED record (2026-08-27):** Added only private `#[cfg(test)]`
helpers and tests beside `parse_day5_cidfile` in `src/week_one_gate.rs`.
The required command reached the existing parser and failed as required:

```text
running 1 test
thread 'week_one_gate::tests::parse_day5_cidfile_accepts_exact_64_lower_hex_at_eof' panicked:
an exact 64-byte lowercase-hex cidfile at EOF is accepted: "does not end with one newline"
test result: FAILED. 0 passed; 1 failed
```

The initial table was tightened before implementation: every raw payload now
stores and asserts its intended byte length before parsing. Bare 12-byte,
1-through-63-byte, 65-byte, and 128-byte all-hex payloads contain no LF;
content-invalid 64-byte envelopes use replacement bytes, with selected
65-byte one-final-LF variants; CRLF and two-LF cases are exactly 66 bytes;
prefix cases are exactly 71 or 72 bytes; and trailing space, tab, NUL, and
padding after a valid ID are exactly 65 bytes without an LF. The malformed and
filesystem rejection test passes against the unchanged parser. The
one-final-LF acceptance test and unchanged `ContainerId::parse` boundary test
also pass. The byte-preservation test remains intentionally RED when it
reaches the no-LF form. No production parser, Docker shim, integration fake,
fixture, or gate code changed. The follow-up remains test/docs only under
`test: tighten final-4 cidfile forms`; Step 16 remains pending.

- [x] **Step 16: Implement the smallest GREEN parser correction**

Change only `src/week_one_gate.rs:parse_day5_cidfile` and any private helper needed for its byte check. The implementation must read once, accept only total length 64 or total length 65 with byte 64 equal to LF, validate the first 64 bytes as lowercase ASCII hex, construct the token, and call unchanged `ContainerId::parse`. Do not use general `trim`, UTF-8 whitespace handling, a prefix parser, a 12-byte fallback, or a second read. Do not change `tools/day5/docker` or the receipt parser and do not add a write.

Run the focused tests in GREEN:

```sh
/Users/bhrugusetlur/.cargo/bin/cargo test --lib parse_day5_cidfile -- --nocapture
/Users/bhrugusetlur/.cargo/bin/cargo test --lib parse_day5_cidfile_preserves_bytes_and_makes_no_writes -- --nocapture
```

Expected GREEN result: both exact accepted forms pass, every listed malformed form fails, accepted bytes are unchanged, and no write occurs. Commit the implementation separately with `fix: accept Docker cidfiles at EOF` after the focused tests and `git diff --check` pass.

**Step 16 GREEN record (2026-08-27):** Changed only `parse_day5_cidfile`.
The parser retains the regular non-symlink check, reads the cidfile once,
accepts exactly 64 lowercase ASCII hex bytes at EOF or those bytes followed by
one LF, validates the selected bytes before converting them to UTF-8, and
passes the unchanged token to `ContainerId::parse`. It does not trim,
normalize, write, reread, accept a short ID, or change the Docker/receipt
paths. The required focused checks passed:

```text
/Users/bhrugusetlur/.cargo/bin/cargo test --lib parse_day5_cidfile -- --nocapture
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 148 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo test --lib parse_day5_cidfile_preserves_bytes_and_makes_no_writes -- --nocapture
running 1 test
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 151 filtered out

/Users/bhrugusetlur/.cargo/bin/cargo fmt --check
passed

git diff --check
passed
```

No Docker, fixture C, final-4 command, Graphify refresh, or hook installation
ran. Step 17 remains pending.

- [x] **Step 17: Prove receipt compatibility and unchanged boundaries**

Update only focused test fixtures/helpers in `tests/week_one_gate.rs` and private parser tests as needed. Change the fake real-Docker writer to `printf '%s' "$id"` and add/adjust `docker_shim_accepts_no_newline_cidfiles_in_the_full_four_call_sequence` so it records image inspect, input-hash run, OpenROAD version run, and OpenROAD export run, with exactly three no-LF cidfiles. Keep `docker_receipt_collection_accepts_one_final_lf_for_compatibility` explicit. Add `docker_receipt_collection_rejects_malformed_cidfiles_fail_closed` and ensure missing, directory, symlink, unreadable, short, and padded forms cannot become valid IDs. Snapshot bytes around collection and prove receipt counts, call order, namespace ownership, cleanup, exact-label absence, publication, child argv/cwd/environment, and source guards are unchanged. Keep every test non-live.

Run the focused receipt and source-boundary checks:

```sh
/Users/bhrugusetlur/.cargo/bin/cargo test --quiet --test week_one_gate docker_receipt -- --nocapture
/Users/bhrugusetlur/.cargo/bin/cargo test --quiet --test week_one_gate docker_shim_accepts_no_newline_cidfiles_in_the_full_four_call_sequence -- --exact --nocapture
/Users/bhrugusetlur/.cargo/bin/cargo test --quiet --test week_one_gate source_guard_rejects_ -- --nocapture
/Users/bhrugusetlur/.cargo/bin/cargo fmt --check
git diff --check
```

Expected result: the no-LF full sequence is valid with three IDs; the explicit LF form is also valid; every malformed case is invalid/fail-closed; no Docker, fixture C, final gate, Graphify, or hooks run. Commit focused test changes separately from the parser if they are non-mechanical.

**Step 17 verification record (2026-08-27):** Updated only the focused
`tests/week_one_gate.rs` Docker fixtures and tests. The fake real-Docker
writer now uses `printf '%s'` and the renamed
`docker_shim_accepts_no_newline_cidfiles_in_the_full_four_call_sequence`
test proves the unchanged image-inspect, input-hash, OpenROAD-version, and
OpenROAD-export order, four attempts, four completions, three exact 64-byte
no-LF IDs, the complete classification, existing argv/receipt/namespace
assertions, and byte preservation through collection. The explicit
`docker_receipt_collection_accepts_one_final_lf_for_compatibility` test keeps
all three one-final-LF receipt fixtures valid for both child-status outcomes
and snapshots their bytes before and after collection. The new malformed
collection test covers empty, 12-byte short, 65-byte padded, missing,
directory, and symlink cidfiles: the two untouched safe IDs remain
collectable, the complete classification is invalid with diagnostics, and a
case with all three malformed forms collects zero IDs and remains invalid.
The existing private `parse_day5_cidfile_rejects_every_non_contract_form`
test covers the unreadable filesystem case and the full raw-byte rejection
table without a root-sensitive integration assumption. Final checks passed:

```text
cargo test --quiet --test week_one_gate docker_receipt -- --nocapture: 8 passed
cargo test --quiet --test week_one_gate docker_shim_accepts_no_newline_cidfiles_in_the_full_four_call_sequence -- --exact --nocapture: 1 passed
cargo test --quiet --test week_one_gate source_guard_rejects_ -- --nocapture: 5 passed
cargo fmt --check: passed
git diff --check: passed
cargo test --quiet --test week_one_gate: 173 passed
```

No Docker, fixture C, final gate, Graphify, hooks, cleanup, publication, or
source-boundary implementation changed or ran. Step 18 remains pending.

**Step 17 review-fix record (2026-08-27):** Independent review found that
the symlink case pointed at slot 3's already-collected ID, so it could not
distinguish symlink rejection from symlink following plus a duplicate-ID set.
The focused test was tightened only: its slot-2 symlink now targets a unique
64-byte lowercase-hex file under the disposable test root but outside the
scanned receipts directory, and it requires the exact slot-2 diagnostic
`is not a regular non-symlink file`. The expected safe-ID set remains slot 3
plus slot 4; a parser that follows the symlink would collect the unique third
ID, while a count-only check would miss the required diagnostic. The focused
malformed test passed 1/1, the receipt filter passed 8/8, the ordinary
`week_one_gate` test passed 173/173, and formatting/diff checks passed. No
production parser, Docker shim, fixture, cleanup, publication, source guard,
Docker, fixture C, final gate, Graphify, or hook behavior changed or ran.
Step 18 remains pending.

- [x] **Step 18: Obtain fresh independent review and close the review record**

Run the focused tests, `/Users/bhrugusetlur/.cargo/bin/cargo test --all-targets --quiet`, `/Users/bhrugusetlur/.cargo/bin/cargo fmt --check`, and `git diff --check`. Ask a fresh independent `gpt-5.6-sol` reviewer at high effort to inspect the exact R1 design/plan, changed parser/helpers/tests, unchanged Docker boundary, receipt/order/count/cleanup/publication/source guards, and diagnosis insurance. The reviewer must confirm the code changes stay within the approved scope and that the no-LF parser form is accepted without broad whitespace handling or artifact rewriting. Fix every finding test-first, rerun affected tests, and obtain a clean review-record commit. Do not refresh Graphify or install hooks; the approved ruling defers that until Task 9 after final evidence.

Before the review-record commit, require `git status --porcelain=v1 --untracked-files=all` to be empty. Record the review result and the final reviewed commit in the plan and SDD ledger. The reviewer must be different from the implementer; no measurement may start while a Critical or Important issue, or any unresolved uncertainty, remains.

**Step 18 review record (2026-08-27 at reviewed code HEAD `59a1fc3`):** A fresh independent `gpt-5.6-sol` whole-change review at high effort found no Critical, Important, or Minor findings. Exact approved-plan compliance is **YES**, and the reviewer marked **Ready for final-4 preflight: YES**. The implementation commits reviewed were `7a47d6e`, `50fb597`, `100aef0`, `ccdf83e`, and `59a1fc3`. Verification evidence was parser boundary 4/4, receipt boundary 8/8, exact no-LF shim boundary 1/1, source-guard rejection filter 5/5, and fresh `cargo test --all-targets --quiet` exit 0 with target groups 152, 3, 72, 1, 52, 13, and 173, including 3 intended ignored tests. `cargo fmt --check` and `git diff --check` passed, and the full porcelain status was clean before this documentation-only record. The four final-3 report hashes were unchanged and no Docker container IDs were tracked. All final-4 report paths and the final-4 scratch paths were absent; hooks were absent and `graphify-out/graph.json merge=graphify` was registered. The live Docker exact-label query was deliberately deferred to Step 19 and was not run. This documentation-only review record is the only change after reviewed code HEAD `59a1fc3`; its final narrow wording check passed; the clean commit containing it becomes the prospective measured HEAD. Graphify remains deferred under the approved Task 9 ruling. No Docker, fixture C, final-4 command, GO/KILL decision, or status publication ran in Step 18.

- [x] **Step 19: Run the one clean final-4 command**

Before the run, verify from the reviewed clean HEAD that all of these are true: the final-3 reports and commit `a1428e159b817f8156864c10f16b864c14d1186e` are unchanged; final-4 output files, `scratch/fixture-c/day5-final-4-raw`, `scratch/fixture-c/day5-final-4-c.txt`, and `scratch/fixture-c/day5-final-4-docker` are absent; no container carries the exact final-4 ownership label; the label and prefix have not been used; `post-commit` and `post-checkout` hooks are absent; and `graphify-out/graph.json merge=graphify` is registered. Do not edit any file while the command runs.

Run exactly once:

```sh
PATH=/Users/bhrugusetlur/.cargo/bin:$PATH cargo run --release --bin week_one_gate -- --run-label final-4 --output-prefix docs/benchmarks/results/2026-08-27-week-one-gate-final-4
```

The expected terminal mapping is exit 0 = GO, exit 2 = KILL, and exit 1 = INVALID. Never rerun this label or prefix, regardless of publication or exit status. A later INVALID attempt needs a new jointly approved design and new single-use label/prefix. If final-4 is INVALID, preserve its reports as non-authoritative evidence and do not make a GO/KILL decision. If it is GO or KILL, proceed to Task 9's independent evidence review before changing public status. No outcome is guaranteed by this correction.

**Step 19 run record (2026-08-27):** The exact command ran once from the
clean reviewed tree at measured commit
`8b881caa3d355b3d488a1a8b0834b8f91ede51df`, exited 0, and printed
the exact terminal line `PowerScope week-one gate decision: GO`. Final-4 is the authoritative valid attempt;
its label and output prefix are consumed and must not be reused. The four
published report hashes are A
`4c9beb92284b9747cdc8adb8c8e78d2e78ee259e431bc004c44c9a3632414dc0`, B
`0e5924dec2b4b68102d8c0b9e91455eccfe8879b80670be2aa934822ea91cd59`, C
`f499b945992d554a25c8e575f385563e490d3138776a8a363cbb0557fca1b27a`, and
decision
`aeb8dc5dab2c5e5d291ab08dd05c17eefbb95664b1cc17fd5b29f55ae69173b9`.
The run recorded A `COMPLETE`/`PASS` with 1/1 gated row, B
`COMPLETE`/`PASS` with 100 rows and 49/49 gated rows passing, and C
`COMPLETE`/`PASS` through all 11 phases and the binding gate. Docker recorded
4 attempts, 4 completions, and 3 cidfiles; receipts were valid, owned
containers were 0, cleanup was not required, all recorded IDs were absent,
and the exact label set was empty. Final-1, final-2, and final-3 remain
non-authoritative INVALID audit evidence and were not renamed or rerun.

---

### Task 9: Review evidence, publish project status, and refresh project knowledge

**Files:**

- Modify: `README.md`
- Modify: `AGENTS.md`
- Modify: `docs/superpowers/specs/2026-08-25-week-one-gate-design.md` (status and final-result sections only)
- Modify: this plan's checkbox state
- Add: the exact A/B/C/decision files named by the reviewed valid later attempt (final-4 or later)
- Preserve and separately commit as audit evidence: `docs/benchmarks/results/2026-08-25-week-one-gate-a.txt`, `docs/benchmarks/results/2026-08-25-week-one-gate-b.txt`, `docs/benchmarks/results/2026-08-25-week-one-gate-c.txt`, `docs/benchmarks/results/2026-08-25-week-one-gate-decision.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-a.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-b.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-c.txt`, and `docs/benchmarks/results/2026-08-27-week-one-gate-final-2-decision.txt`
- Preserve and separately review/commit as non-authoritative INVALID audit evidence: `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-a.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-b.txt`, `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-c.txt`, and `docs/benchmarks/results/2026-08-27-week-one-gate-final-3-decision.txt`
- Refresh: `graphify-out/graph.json`, `graphify-out/manifest.json`, `graphify-out/GRAPH_REPORT.md`, `graphify-out/graph.html`, and tracked Graphify metadata

- [x] **Step 1: Obtain independent evidence review**

The reviewer checks the four reports, commit/tool/hash identities, A/B full coverage, fixture-C interval classification, report hashes, cleanup proof, and final GO/KILL logic. Record every finding and its measurement-affecting or text-only label in the task record. Codex verifies each classification; treat uncertainty or disagreement as measurement-affecting.

**Task 9 Step 1 evidence-review record (2026-08-27):** A fresh independent
`gpt-5.6-sol` reviewer at high effort checked the final-4 reports, measured
commit and tool identities, frozen hashes, A/B coverage, fixture-C interval
classification, report hashes, Docker cleanup proof, and the mechanical
decision. Evidence approval was **YES**. The reviewer found no Critical,
Important, or Minor findings. Codex verified the classification; no
measurement-affecting disagreement or uncertainty remains.

- [x] **Step 2: Rerun if any measurement-affecting fix is required**

Do not edit the existing evidence. Fix code, test, review, commit, and run a new single-use label and output prefix. Retain the INVALID or superseded attempt as non-authoritative evidence unless the reviewer explicitly requires removing an uncommitted unsafe artifact before the next clean run.

**Task 9 Step 2 record (2026-08-27):** No measurement-affecting fix was
required. The final-4 reports remain unchanged, and no rerun was made. The
final-1, final-2, and final-3 attempts remain preserved as non-authoritative
INVALID audit evidence.

- [x] **Step 3: Update the public status only after evidence approval**

Mark the design as user approved and implemented. Update `README.md` and every affected `AGENTS.md` status/day-5/gate section with the exact decision report path and measured numbers. For GO, state only the narrow frozen-gate claim. For KILL, state that PowerScope stops and TraceWeaver is next. Keep the shared-extraction and single-scalar fixture-C caveats.

**Task 9 Step 3 record (2026-08-27):** The design is recorded as user
approved and implemented. `README.md`, `AGENTS.md`, and this plan now record
the final-4 GO and its exact measured values, report hashes, and decision
path. The status says only that PowerScope matches the reference tools within
the frozen limits on the three frozen networks with frozen inputs. It repeats
the limits: the stimulus is not validated as real-chip behavior; only the
three frozen networks were checked; no general accuracy, speed, scale, or
signoff claim is made; fixture C is static and does not establish real-design
transient behavior; PowerScope and PDNSim share `write_pg_spice` extraction;
and only one frozen `Node_*` worst-drop scalar is gated, with per-instance
values diagnostic. The final-4 label and prefix are consumed. At the Step 3
checkpoint, Task 9 Step 4 remained pending and deferred until after that
status edit.

- [x] **Step 4: Refresh, verify, and restore Graphify once on the approved tree**

Run the Graphify refresh/check/query cycle required by the project guide. Verify zero pending changed/deleted inputs and inspect the day-5 gate, evidence, and decision nodes. Do not hand-edit graph JSON. Reinstall the hooks with `graphify hook install`, then require `graphify hook status` to report both `post-commit` and `post-checkout` installed. If hook installation changes tracked graph output, include that exact output in final verification and the commit.

**Task 9 Step 4 record (2026-08-27):** Graphify's incremental refresh and final
self-consistency pass were completed after the final evidence review. The
refresh made `graphify-out/graph.json`, `manifest.json`, `GRAPH_REPORT.md`, and
`graph.html` describe the approved tree. The health diagnostic found zero
missing, dangling, self-loop, or collapsed edges. The query found Final-4
Mechanical GO Decision, Final-4 Fixture A Evidence, Week-One Gate Status, and
Task 9 Evidence Publication. Check-update reported no pending changes before
this factual edit. The post-commit and post-checkout hooks are installed, and
the `graphify-out/graph.json merge=graphify` driver remains registered.

- [x] **Step 5: Run final verification**

```sh
cargo fmt --check
cargo test --all-targets
git diff --check
git status --short
```

Also rerun the exact Graphify freshness command and verify the evidence files' SHA-256 values against the decision report.

**Task 9 Step 5 record (2026-08-27):** `cargo fmt --check` passed. Fresh
`cargo test --all-targets --quiet` passed target groups 152, 3, and 72 with 2
ignored tests; 1 and 52 with 1 ignored test; 13; and 173. `git diff --check`
passed. The four evidence hashes exactly match the recorded A/B/C/decision
hashes.

- [x] **Step 6: Commit the approved evidence and status**

```sh
git add README.md AGENTS.md docs/superpowers/specs/2026-08-25-week-one-gate-design.md docs/superpowers/plans/2026-08-25-week-one-gate.md graphify-out/.graphify_labels.json graphify-out/.graphify_labels.json.sig graphify-out/.graphify_root graphify-out/GRAPH_REPORT.md graphify-out/cost.json graphify-out/graph.html graphify-out/graph.json graphify-out/manifest.json docs/benchmarks/results/2026-08-27-week-one-gate-final-4-a.txt docs/benchmarks/results/2026-08-27-week-one-gate-final-4-b.txt docs/benchmarks/results/2026-08-27-week-one-gate-final-4-c.txt docs/benchmarks/results/2026-08-27-week-one-gate-final-4-decision.txt
git commit -m "docs: publish week one gate decision"
```

The final-4 names in the command are used only if final-4 is the independently reviewed valid attempt. If a later single-use prefix is the valid attempt, replace those four arguments with that attempt's exact A/B/C/decision paths named by its reviewed decision report. Final-3 remains separately committed non-authoritative INVALID audit evidence and must never be staged as valid evidence. The separate final-1 and final-2 audit commits must stage only their exact approved paths named above with their review records; never stage the results directory as a whole. Confirm each commit contains only its intended reviewed implementation, audit evidence, valid evidence, status, or graph changes for day 5.

**Task 9 Step 6 completion record (2026-08-27):** The approved evidence and
status commit was created as `07e8db126f3df5e538e968188044a767661ee2a0` with
message `docs: publish week one gate decision`. The working tree is clean,
Graphify check-update is clean, and the post-commit and post-checkout hooks are
installed.
