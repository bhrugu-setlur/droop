# Five-Cell Current Validation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a small current-curve library for five SKY130 HD cells and measure its errors against separate transistor simulations, without changing the existing solver or week-one evidence.

**Architecture:** A new `cell_current` module owns strict inputs, event preparation, native ngspice execution, curve interpolation, comparisons and reports. A thin binary exposes separate readiness, calibration and acceptance commands. Acceptance consumes a frozen model and contract and has no fitting operation.

**Tech Stack:** Existing Rust 2021 / rust-version 1.97; existing `sha2`, `libc` and `signal-hook`; add `serde` 1 with derive and `serde_json` 1, recording resolved versions in Cargo.lock; native ngspice, with its exact executable/build pinned during readiness. No new solver dependency or Docker path.

**Spec:** `docs/superpowers/specs/2026-08-28-cell-current-validation-design.md`, unchanged R2, SHA-256 `7a076f803336e6d83fc5b029a0f49badce047ba5c65aba5c5b27d2790703749a`.

Revision R4, 2026-08-28. The user's request to proceed with this implementation plan accepts the written R2 design. This plan describes future work; no input setup, implementation or simulations have been completed by publishing it.

## Global constraints

- Exactly `sky130_fd_sc_hd__inv_1`, `nand2_1`, `mux2_2`, `clkbuf_16`, `edfxtp_1`; typical process, 1.8 V, explicit `.temp 25`.
- Exactly 84 event/preparation classes; nine calibration conditions per class (756 total), four separate test conditions per class (336 total). No missing-cell substitution, exclusions or per-case retuning.
- One input changes per experiment. All other inputs are stable known binary values; storage preparation follows R2 section 4. No arbitrary event sequences or simultaneous changes.
- Signed cell supply current includes the power/well supply. Separate ideal input sources supply input charging energy, which is excluded. Do not add output-capacitor energy again or clip negative current.
- Linear interpolation in physical slew/load units, input-50% alignment, no extrapolation or reference-output alignment. A passing result applies only to listed test conditions, not an entire rectangle, another corner or physical silicon.
- Leave existing `src` files unchanged except adding `pub mod cell_current;` to `src/lib.rs`. Do not change existing tests, fixtures, numerical code, day-five code, scripts or results. Never run final-4 again.
- No CPU integration, PDN capacitance work, UI, thermal work, RLC, GPU or ML.
- Before final reference generation: frozen inputs, model, full test list, numerical acceptance contract, reviewer approval and user approval. This plan does not set electrical pass limits or approve a final run.
- Use ordinary synthetic tests to test software. They are not measured evidence about these cells. No live ngspice run is part of `cargo test --all-targets`.
- Every recorded value uses SI units internally; field names carry `_s`, `_a`, `_v`, `_f`, `_c` or `_j`. Compare unrounded values; format only for display. Reject nonfinite inputs, intermediates and outputs.

## File map and execution order

Create `src/cell_current/{mod,types,inputs,events,deck,trace,process,metrics,model,evidence,workflow}.rs` and `src/bin/cell_current.rs`. Each module has its own `#[cfg(test)]` tests. Create one integration file, `tests/cell_current.rs`, for fake-process and command-level tests; put shared test helpers in that file unless they are used by more than one test target. No separate test file for each case.

`types` owns IDs, validated quantities, errors and strict record types; `inputs` verifies pinned files and metadata; `events` creates the complete case catalogue; `deck` creates controlled circuit text; `trace` parses/validates native ASCII samples and evaluates piecewise-linear curves; `process` runs only a checked native executable under limits; `metrics` measures and classifies curves; `model` builds/interpolates calibration tables; `evidence` writes immutable attempts; `workflow` orders the phases. The binary only parses fixed arguments and prints the phase outcome.

Modify only `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, and factual `AGENTS.md`/`README.md` status. Create `fixtures/cell-current/` for reviewed input and acceptance manifests and tiny synthetic parser records. Real model sources, local locators, raw traces and generated libraries remain under ignored `scratch/cell-current/`. Evidence goes in dated, unique `docs/benchmarks/results/` prefixes selected and recorded before each live attempt.

Tasks 1–4 build and test the instrument without live cells. Task 5 proves readiness using declared calibration/control cases. Tasks 6–8 measure and build the model using calibration data only. Task 9 completes acceptance software using fakes. Task 10 contains the hard contract/review/user checkpoint, then the single approved test run and independently reviewed outcome.

## Shared records and interfaces

All disk records are UTF-8 JSON with `format_version: 1`. Use named Serde structs with `deny_unknown_fields` at every level and no `flatten`, untagged enums, defaults for mandatory fields or arbitrary JSON maps. Duplicate object fields, duplicate IDs, unknown enum variants, trailing input and unsupported versions are errors. Collections are ordered arrays with duplicate checks. Bound bytes before decoding and bound all collection lengths. Derived parsing is followed by semantic validation; a parsed DTO is not a validated manifest.

```rust
pub enum Cell { Inv1, Nand2_1, Mux2_2, Clkbuf16, Edfxtp1 }
pub enum Pin { A, B, A0, A1, S, Clk, D, De }
pub enum Bit { Low, High }
pub enum Edge { Rise, Fall }
pub struct EventId(u16); // private; try_new/get are the only public access
impl EventId {
    pub fn try_new(value: u16) -> Result<Self> {
        if value < 84 { Ok(Self(value)) } else { Err(Error::Case("event id".into())) }
    }
    pub fn get(&self) -> u16 { self.0 }
}
pub struct Event {
    pub id: EventId, pub cell: Cell, pub changed: Pin, pub edge: Edge,
    pub before: Vec<(Pin, Bit)>, pub q_before: Option<Bit>,
}
pub enum CaseKind {
    Calibration, HeldOut, CalibrationInitialControl, CalibrationFinalControl,
    HeldOutInitialControl, HeldOutFinalControl,
}
pub struct CaseId {
    pub event: EventId, pub kind: CaseKind,
    pub slew_index: u8, pub load_index: u8,
}
pub struct Case { pub id: CaseId, pub slew_s: f64, pub load_f: f64 }
pub struct Point { pub t_s: f64, pub value: f64 }
pub struct Curve { pub points: Vec<Point> }
pub struct Window { pub start_s: f64, pub end_s: f64 }
pub struct Endpoints { pub initial_a: f64, pub final_a: f64 }
pub enum Outcome { Pass, Fail, Invalid }
pub enum Readiness { Ready, Blocked }
pub enum Error {
    Input(String), Case(String), Process(String), Trace(String),
    Numeric(String), Evidence(String), Approval(String),
}
pub type Result<T> = std::result::Result<T, Error>;
```

The composite structs above are DTO shapes for parsing/testing; only EventId is already a validated wrapper. Put DTOs in a private types::dto module. Public validated records are distinct private-field wrappers constructed by the owning validation function and expose read-only accessors; never export or deserialize straight into a validated wrapper. Point and Window are raw numeric arguments whose receiving methods validate them. Every public constructor validates finite values and units. Diagnostic strings never become portable report fields without the evidence module's safe-code conversion.

Additional records are defined completely by these field inventories; the owning task supplies the Rust declarations and tests:

- `InputManifest`: version; R2 design hash; source entries (relative path, SHA-256, upstream URL/commit, license, include dependencies); ordered include recipe and TT section; five cell entries (exact subcircuit/port order, Boolean function, Liberty source coordinates, voltage/temperature/process, units and rise/fall slew thresholds, legal slew/load endpoints); ngspice file hash/version/build/compatibility settings; approved adapter hash; `PhaseLimits` with named `readiness`, `calibration` and `acceptance` RunLimits records; exact events and preparation policy.
- `RunLimits`: positive per-child wall timeout seconds, total attempt wall timeout seconds, TERM grace seconds, post-KILL reap seconds, per-stream byte cap, raw-byte cap, maximum samples, artifact byte cap, attempt byte cap and maximum child invocations. Use checked arithmetic for count/size products. All limits are mandatory before any live call; no unlimited sentinel.
- `ControlNumericalBudgets`: five separately named, finite positive absolute budgets: `max_current_difference_a`, `integrated_current_difference_c`, `total_energy_difference_j`, `initial_endpoint_difference_a`, `final_endpoint_difference_a`. These bound successive control-reference differences; they are not model-error limits. For the initial pilot, set finite provisional control budgets from the chosen numerical precision and library scales, documenting that justification before launch; these are instrument settings, not acceptance limits. Readiness then checks/revises them using calibration/control noise and settling evidence before the final freeze. Task 10 freezes each value and its justification. Current/endpoint budgets must be at most one tenth of the frozen current floor; integrated-current budget at most one tenth of the frozen charge floor; energy budget at most one tenth of 1.8 V times that charge floor. A budget violating a ceiling is invalid. Event-reference and resampling budgets separately retain the design's one-tenth-of-allowed-model-error rule.
- `ReferenceProfile`: input hash; per-event shared window and time grid; separately recorded maximum timestep, integration method, relative/absolute tolerances at three refinement levels; initial/final settling windows and voltage/current drift limits; static-control recipes; noise/current/charge floors, event numerical-error budgets and the complete ControlNumericalBudgets record, initially marked provisional. Final acceptance requires an approved frozen profile.
- `RunContext`: source/profile/deck/tool hashes, case ID, explicit resolution level (0, 1 or 2), nominal event origin, and per-run verified effective-settings evidence supplied by the checked runner. `TraceProvenance` is the completed RunContext plus raw-file SHA-256 computed by the parser, not an input requiring the parser to know its own output hash. `Trace`: case ID, that provenance, complete input/output voltage curves, signed supply `Curve` and `Endpoints`. `ValidatedControls` is a private-field record of one event trace identity, its complete matching initial/final control traces and hashes, level, case/profile identity and successful per-level checks. `ValidatedReference` is a private-field record produced only by checked refinement; it holds the finest trace and all three trace/deck hashes, verified levels and both pairwise numerical checks. Samples retain native times; negate the source current vector once for positive-drawn convention. `Prediction`: case ID, profile/model hashes, signed supply `Curve` and `Endpoints` only; do not invent predicted output voltage or copy reference voltage. Prediction byte hashes are stored in a separate index to avoid self-hashing.
- `Model`: version; source/profile hashes; sorted event IDs; shared event time grids; positive three-value slew/load axes; exactly nine calibration traces and endpoint values per event; hash index of their raw references. No held-out trace field exists.
- `AcceptanceContract`: version; design/input/profile/model hashes; exact 336 test IDs and conditions; binding reference level 2 (the finest); metric limits/floors/timing rule; all five named ControlNumericalBudgets values with their individual justifications and ceiling checks; evidence of event and control numerical budgets; reviewed source commit; source/tool identities; unique run label and portable output prefix. `ApprovalRecord` separately holds contract/model/profile/input hashes, the reviewed source commit, reviewer verdicts and explicit user authorization. It cannot confer approval on itself. All measured contract values are populated and independently checked in Task 10, not guessed in this plan.
- `CaseResult`: ID, valid-reference flag and stable failure code; absolute and normalized metrics, timing classification, limit values and inclusive bound checks, raw/prediction hashes. Missing values are explicit unavailable variants, never zero or NaN.
- `RunReport`: phase, version, all identities, all expected cases including not-run/invalid ones, grouped diagnostics, aggregate outcome and the R2 claim limits. Readiness reports use READY/BLOCKED and never PASS.

## Task 1: Strict input records and pinned-file verification

**Files:** Create `types.rs`, `inputs.rs`, `mod.rs`; modify Cargo.toml/Cargo.lock/src/lib.rs; create synthetic `fixtures/cell-current/invalid-inputs/` only when a short inline test string is insufficient.

**Interfaces:** `parse_inputs(bytes: &[u8]) -> Result<InputManifest>` performs record validation without filesystem access; `load_inputs(bytes: &[u8], root: &Path) -> Result<InputManifest>` then calls `verify_inputs(manifest: &InputManifest, root: &Path) -> Result<()>`. No process launch. Exact hashes are over original bytes, not reserialized JSON.

- [ ] Add unit tests for unknown/duplicate/missing fields, unsupported versions, repeated cells/source paths, nonfinite/zero/out-of-range quantities, unit mismatch, wrong cell variant, missing include, wrong hash and symlink input. Start with this parser boundary:

```rust
#[test]
fn rejects_duplicate_version_field_before_paths_are_opened() {
    let valid = valid_manifest_bytes_for_test();
    assert!(parse_inputs(&valid).is_ok());
    let json = std::str::from_utf8(&valid).unwrap();
    let duplicate = json.replacen("{", "{\"format_version\":1,", 1);
    let error = parse_inputs(duplicate.as_bytes()).unwrap_err();
    assert!(matches!(error, Error::Input(ref message)
        if message.contains("duplicate field") && message.contains("format_version")));
}
```

`valid_manifest_bytes_for_test()` serializes a complete syntactically/semantically valid five-cell DTO using positive synthetic ranges, all mandatory provenance entries and finite run limits; it needs no existing files because `parse_inputs` is file-free. The initial assertion ensures the test cannot pass because unrelated fields are missing. Test file access separately through an injected verifier that counts opens, asserting zero opens after parse failure.

- [ ] Run `cargo test cell_current::inputs::tests` and confirm failure due to the new missing behavior, then add the strict types and parser. Add only these dependency declarations:

```toml
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

- [ ] Copy source files into a private, unique input snapshot preserving relative include paths. Reject symlinks and nonregular files, escapes from the snapshot root and changed bytes; hash the bytes copied and recheck before runs. Include closure is an explicitly reviewed inventory, not a general SPICE parser. Inspect all `.include`/`.lib` references with continuation handling; unsupported syntax or missing targets blocks readiness. Reject executable control blocks in source includes. Any required path/compatibility adapter is separately hashed and reviewed; never rewrite sources silently.
- [ ] Implement metadata consistency checks, exact five-cell membership and finite run limits. Relative report paths cannot be absolute, contain `..` or control characters. Local roots stay out of manifests/results. Record metadata coordinates in original source files, including every manually transcribed unit/range/pin value.
- [ ] Verify Cargo.lock adds only the new dependency closure and does not upgrade any existing locked package. If resolution requires an existing-version change, stop for separate review instead of silently widening this plan. Rerun the focused tests and `cargo fmt --check`; commit `feat: validate cell-current input manifests` after the common review procedure below.

## Task 2: Complete event catalogue and deterministic preparation

**Files:** Create `events.rs`; extend types and its local unit tests.

**Interfaces:** `catalogue() -> Vec<Event>`; `cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>>`; `expected_output(event: &Event, after: bool) -> Result<Bit>`; `prepare(event: &Event, settle_s: f64) -> Result<Vec<InputMove>>`; `prepare_control(event: &Event, kind: CaseKind, settle_s: f64) -> Result<Vec<InputMove>>`, where `InputMove` has `pin: Pin`, `at_s: f64`, `from: Bit`, `to: Bit`. Event IDs follow cell order inverter, NAND, selector, clock buffer, storage, then fixed pin order, Rise/Fall, lexicographic other inputs and Q Low/High.

- [ ] Add the failing count/uniqueness test and explicit truth/preparation tests, not just count assertions:

```rust
#[test]
fn catalogue_has_every_required_case_once() {
    let events = catalogue();
    assert_eq!(events.len(), 84);
    let ids: std::collections::BTreeSet<_> = events.iter().map(|e| e.id.get()).collect();
    assert_eq!(ids.len(), 84);
}
```

- [ ] Run `cargo test cell_current::events::tests`, then implement the enumerator and truth logic. NAND is `!(A && B)`, selector is `S ? A1 : A0`, inverter is `!A`, buffer is `A`. Storage updates Q only for rising CLK with DE high; D at that event gives Q. Every other event holds the prepared Q.
- [ ] Check all 48 storage classes against a tiny independent state-machine test: CLK=0/DE=1/D=required Q, rising edge, settle, keep CLK high or lower it, then move D/DE one at a time with settling. Prove no later rising edge in preparation, correct pre-event inputs and Q, and exactly one measured input transition. Test disabled/falling clocks and unchanged outputs explicitly.
- [ ] Produce three-point positive axes from legal endpoints using arithmetic midpoints; calibration indices 0..2, held-out indices 0..1 at adjacent-axis centers. Check 756/336 unique IDs and no shared condition within an event. Calibration control kinds use the nine calibration conditions; held-out control kinds use the four held-out conditions and cannot be requested by readiness/calibration. The distinct kinds prevent control-ID collisions between those grids. Initial controls prepare the original input state and Q; final controls prepare the post-event input state and `expected_output(event, true)`, including changed Q for enabled rising clocks. After preparation, all inputs stay constant throughout the observation window. Final-control preparation starts from the required final Q rather than reusing q_before. Add tests for both controls of an enabled clock edge that changes Q, as well as unchanged-output controls.
- [ ] Freeze the no-sharing call inventory in code and tests. Every selected event condition runs exactly one event simulation, one initial control and one final control at each of levels 0, 1 and 2: nine distinct simulator invocations. No sharing between cases, levels, phases or prior attempts, even for electrically identical controls. The evidence key is `(phase, event_id, slew_index, load_index, case_kind, level)`; reject duplicates rather than coalescing them.

```rust
const LEVELS: usize = 3;
const ROLES: usize = 3; // event, initial control, final control
assert_eq!(84 * LEVELS * ROLES, 756);       // readiness: midpoint only
assert_eq!(84 * 9 * LEVELS * ROLES, 6804); // complete calibration
assert_eq!(84 * 4 * LEVELS * ROLES, 3024); // acceptance
```

Set `PhaseLimits.readiness.max_child_invocations = 756`, `calibration.max_child_invocations = 6804`, and `acceptance.max_child_invocations = 3024` before the first call in each phase; manifests/contracts with different counts are rejected. This fixes count ceilings, not unknown time/storage limits, which are separately reviewed. Each phase command launches only these fixed simulator calls; build commands and tool-identity inspection happen before phase entry, not as hidden extra children. Count a launch attempt before dispatch and stop on operational failure. A complete phase must have its exact inventory; an early failure may finish with fewer calls but can never claim completion. There are no retries inside an attempt. Calibration reruns all midpoint cases even if the readiness pilot produced usable traces; it does not import pilot data. A later calibration revision needs its own reviewed attempt and the same complete inventory.

- [ ] Reject midpoint overflow/collapse, wrong pin assignments, an extra/missing input, unknown state and incompatible Q. Rerun tests; commit `feat: enumerate cell-current experiments`.

## Task 3: Controlled circuit decks and lossless ASCII trace reading

**Files:** Create `deck.rs`, `trace.rs`; add tiny inline/raw synthetic fixtures for parser tests.

**Interfaces:** `render_deck(inputs: &InputManifest, profile: &ReferenceProfile, case: &Case, level: usize) -> Result<String>`; `parse_trace(raw: &[u8], case: &Case, profile: &ReferenceProfile, context: &RunContext) -> Result<Trace>`; `Curve::value_at(&self, t_s: f64) -> Result<f64>`; `Curve::integral(&self, window: Window) -> Result<f64>`. A validated profile has exactly levels 0,1,2.

- [ ] Add failing tests for pin ordering, current sign, explicit temperature/corner, slew conversion, preparation and parser rejection. For rising/falling library thresholds `low < high`, full 0-to-VDD ramp duration is `slew_s/(high-low)` when thresholds are stored as fractions. Center the measured ramp on a declared absolute time, then subtract that input's 50% crossing from all stored times. Initial/final static controls have no measured ramp: align them to the same scheduled nominal event time from the deck provenance, and verify all observed inputs remain fixed throughout the measurement window. Never search for a control's 50% crossing or use a preparation transition as its origin. Reject mismatch between emitted inputs and parsed samples.

```rust
#[test]
fn linear_curve_integral_keeps_returned_current() {
    let c = Curve::new(vec![Point{t_s:0.0,value:-2.0}, Point{t_s:2.0,value:0.0}]).unwrap();
    assert_eq!(c.integral(Window{start_s:0.0,end_s:2.0}).unwrap(), -2.0);
}
```

- [ ] Run `cargo test cell_current::deck::tests` and `cargo test cell_current::trace::tests`, then implement minimal deck/curve/parser behavior. Add `Curve::new(points: Vec<Point>) -> Result<Curve>` with strictly increasing finite times and at least two points.
- [ ] Decks use a fixed supply source, documented body ties, separate named input sources, one grounded load capacitor, explicit `.temp 25`, explicit TT include recipe, fixed `.tran`/options from the profile and generated control text. The control block sets ASCII output, runs, and writes only time, supply current, output and all input voltage vectors to fixed `trace.raw`. No arbitrary command string comes from the manifest. Use enough decimal digits to round-trip f64. Use native `ngspice -n -b deck.cir`, confirmed by the pinned tool's help/readiness test; no shell launcher or user startup files.
- [ ] Require one real transient plot, exact vector names/counts, contiguous point indices, declared point count matching data, finite values, no duplicate times, expected window coverage and no trailing second plot/binary data. Reject truncation, wrong units/types, extra vectors and sample/byte overflow. Check the case-specific expected output truth and settling from these samples. Parsing alone does not compare with external control traces and is not electrical validity. Add `check_controls(reference: &Trace, initial: &Trace, final_control: &Trace, profile: &ReferenceProfile) -> Result<ValidatedControls>` in trace.rs. The workflow calls it with the matching event/axis/level controls before refinement validation; it rejects ID/profile/level mismatch and endpoint current/output disagreement outside the profile's frozen control tolerances. For held-out cases, obtain controls at those held-out conditions only after acceptance is approved; controls are reference validation data, never model inputs.
- [ ] The initial/final endpoint current is the time-weighted mean over its frozen settling window. Require full coverage, output truth, bounded current/voltage drift and spread. Preparation settling intervals are also checked from retained vectors. Thresholds come from calibration/control readiness, never held-out output. Test each rejection with synthetic traces. Rerun focused tests; commit `feat: build and read cell reference experiments`.

## Task 4: Bounded native runner and immutable evidence storage

**Files:** Create `process.rs`, `evidence.rs`, `tests/cell_current.rs`; extend types only for defined records.

**Interfaces:** `run_native(executable: &Path, run_dir: &Path, limits: &RunLimits, interrupted: &AtomicBool) -> Result<ProcessResult>`; `ProcessResult` holds exit status, capped stdout/stderr, elapsed duration and raw-file hash. `new_attempt(root: &Path, label: &str) -> Result<Attempt>`; `Attempt::write_new(&self, relative: &Path, bytes: &[u8]) -> Result<()>`; `Attempt::publish_summary(&self, report: &RunReport) -> Result<()>`.

- [ ] Create fake child tests for timeout, TERM trapping, output overflow, inherited pipe holder, nonzero exit, interruption and raw-file overflow inside process.rs. A private `run_bounded(command: &Path, args: &[OsString], run_dir: &Path, limits: &RunLimits, interrupted: &AtomicBool) -> Result<ProcessResult>` owns the generic core. Its private unit tests invoke the unit-test executable with exact libtest helper arguments and an explicitly checked test marker. The public `run_native` always supplies `-n -b deck.cir`; neither the CLI nor any public API exposes generic command arguments. Integration tests use the ReferenceRunner fake for workflow/publication and fixed-argv validation; do not try to run a libtest helper using ngspice flags. No real ngspice or Docker is needed for any default test.
- [ ] Run `cargo test cell_current::process::tests` and `cargo test --test cell_current`, observe expected failures, then implement fixed-argument launch. The existing public `run_process_group` inherits the parent environment, has fixed stream limits and lacks a raw-file quota monitor; an adapter cannot meet this phase's clean-environment/file-limit rules without changing old code or adding a launcher. Therefore port only the generic bounded-process algorithm from the reviewed `src/week_one_gate.rs` into the new module with a source-commit comment; do not import the week-one module, expose its Docker capability, move its code or change it. Inventory the copied functions and remove all day-five-specific behavior. Preserve a process group, independent monotonic deadline, bounded nonblocking streams, TERM then KILL grace, and delayed leader reaping until group cleanup is complete. Never signal an unproved or reusable PID/group. Port the full relevant cleanup, delayed-reap, timeout, overflow, interrupted-spawn and escaped-pipe tests as well; a few happy-path adapter checks are insufficient. Carry the existing review lessons into explicit tests rather than assuming a copied helper is automatically safe.
- [ ] The NEW runner must call `Command::env_clear()` before setting any environment entries. Do not retain the old runner's Inherit policy. Then set only the explicit allowlist and use `-n`: private HOME/TMPDIR in the attempt, fixed locale, recorded PATH if required by the pinned executable, and only reviewed compatibility values. Setting allowlisted entries with envs alone does not clear inherited entries. No inherited API keys, Docker variables or ngspice startup settings. The tool, source snapshot and deck hashes are verified before/after each call. Every calibration, control and held-out run captures its actual reported operating temperature, corner/selected-model evidence, compatibility settings and numerical settings into RunContext, with raw diagnostic hashes. Compare these with the pinned deck/profile before accepting a Trace. Readiness must establish the exact supported diagnostic mechanism; an echoed requested value alone is not proof of an effective setting. If the simulator cannot supply a required runtime proof, return BLOCKED/INVALID rather than manufacturing it. Never confuse model nominal temperature with operating temperature. Signal callbacks set an atomic flag; they never write evidence directly.
- [ ] Make the new launch code explicitly start as follows; `private_home` and `private_tmp` are validated directories created inside the owned attempt. Add PATH and compatibility entries only from the reviewed allowlist, never from an inherited map.

```rust
let mut command = std::process::Command::new(executable);
command.env_clear()
    .env("HOME", private_home)
    .env("TMPDIR", private_tmp)
    .env("LC_ALL", "C")
    .env("LANG", "C");
```

Add a process regression with a disposable parent-helper subprocess launched by the test harness using `.env("POWERSCOPE_CELL_PARENT_MARKER", "present")`. That helper first proves the marker is present, then invokes the new private runner. Its child must prove the marker is absent and that only the allowed environment keys remain. Also set harmless credential-shaped sentinel names in the parent and check absence without printing values. Do not mutate the main test process's global environment. A deliberate mutation removing env_clear must make this test fail.

- [ ] Poll trace size while running and enforce a per-file process limit as a backstop; enforce attempt bytes, invocation counts and a monotonic total-attempt deadline before launching another case. Each child deadline is capped by the remaining attempt time; expiry triggers bounded cleanup and an incomplete INVALID result. No next case after a resource/ownership failure. Final reports retain all completed rows and explicitly mark unrun cases INVALID. Never recursively delete input roots, attempt roots or unknown files.
- [ ] Use unique create-new attempt directories below `scratch/cell-current/`; reject symlink ancestors with anchored directory descriptors before file creation. Files are regular, created exclusively, synced, and never overwritten. Publish immutable per-case records first and the summary last using create-new/link semantics; failure before summary leaves an incomplete attempt. Scan portable fields by strict type/allowlist, not merely a secret regex; raw diagnostics remain private. Missing/unsafe output never becomes PASS.
- [ ] Test source/tool mutation, reused labels, malicious relative paths, symlink swaps, serialization failure and summary publication failure. Prove the previous attempts remain unchanged. Run focused tests and `cargo test --all-targets --quiet`; commit `feat: contain cell reference runs and evidence`.

## Task 5: Reviewed native-input readiness checkpoint

**Files:** Create `workflow.rs`, `src/bin/cell_current.rs`; create reviewed `fixtures/cell-current/input-manifest-r1.json` and provisional profile under the same directory only after source inspection. Create a dated readiness report under `docs/benchmarks/results/`.

**Interfaces:** `check_readiness(inputs: &InputManifest, profile: &ReferenceProfile, runner: &mut dyn ReferenceRunner) -> Result<ReadinessReport>`; trait `ReferenceRunner { fn reference(&mut self, case: &Case, level: usize) -> Result<Trace>; }`. The production implementation owns Task 4's checked process context; a fake owns prerecorded synthetic data. `ReadinessReport` includes Ready/Blocked, identities and explicit completed/blocked prerequisites, with no accuracy outcome.

- [ ] Test with a recording fake that readiness can request only calibration and calibration-control cases; any held-out event or held-out-control request fails before launch. Test missing one cell, wrong port function, unproven include, unexpected Q, temperature mismatch, resource exhaustion and stale manifest.
- [ ] Run `cargo test cell_current::workflow::tests`, then implement fixed subcommand `cell_current readiness --inputs FILE --profile FILE --input-root DIR --attempt LABEL`. Unknown/duplicate flags and malformed labels fail. It cannot choose arbitrary decks, commands, cells or limits that differ from the input/profile records.
- [ ] Locate compatible upstream cell/device/Liberty files and document exact revisions, licenses, units, pins and include closure; independently compare every transcribed value to its original source coordinates. Use the approved design's source links as discovery aids, not pinned inputs. Do not assume the ORFS-only Liberty locator is a usable native host path. Ask before any installation or container/image change outside the approved local input preparation. Unreconciled revisions block readiness.
- [ ] Before the first live call, approve and record finite resource budgets (including the fixed 756-call readiness cap) and a provisional three-level profile based on the inspected library/range and tool settings. First run the midpoint rise case for the inverter and both endpoint controls at all three levels (nine calls); then proceed in inverter/NAND/selector/clock-buffer/storage order. Only calibration midpoints and their static controls are eligible for this pilot. Check all 84 preparation classes before calling the five-cell setup READY. The other calibration conditions remain Task 8 work; READY asserts input compatibility and pilot preparation only.
- [ ] Stop on a preparation/model mismatch; no dropping a class or silently changing the catalogue. A new catalogue/input revision needs joint review and user approval. Readiness revisions preserve prior attempts and never generate the 336 held-out outputs. Record effective tool corner/temperature/compatibility settings from both deck and runtime diagnostics; a missing proof is BLOCKED.
- [ ] Have the independent reviewer inspect the source manifest and native pilot evidence. Update guide/graph after approval and commit `feat: establish five-cell reference readiness`. Do not proceed to current-model claims from a READY result.

## Task 6: Exact curve metrics and reference-validity rules

**Files:** Create `metrics.rs`; extend trace.rs and local tests, with no changes to old `gate.rs`.

**Interfaces:** `measure(trace: &Trace, profile: &ReferenceProfile) -> Result<Measurements>`; `compare(pred: &Prediction, reference: &ValidatedReference, contract: &AcceptanceContract) -> Result<CaseResult>`; `check_refinement(levels: &[Trace; 3], controls: &[ValidatedControls; 3], profile: &ReferenceProfile) -> Result<ValidatedReference>`; `aggregate(rows: &[CaseResult], expected: &[CaseId]) -> Outcome`. `Measurements` contains all R2 section 7 quantities and timing class, with explicit unavailable timing. compare uses only level 2 from ValidatedReference as the binding reference. Levels 0/1 establish numerical validity through successive checks; they are never substituted for a failing finest-level comparison.

- [ ] Write analytic tests before implementation: a triangle with known charge and timing quantiles; a negative lobe; different breakpoints; a sign crossing between knots; flat quantile plateaus; a current step with different endpoint baselines; exact inclusive-bound equality; one failed/missing row among passing rows. For absolute integration the base primitive must satisfy:

```rust
#[test]
fn absolute_area_splits_an_interior_zero_crossing() {
    assert_eq!(abs_linear_area(0.0, -1.0, 2.0, 1.0).unwrap(), 1.0);
}
```

Define `abs_linear_area(t0: f64, y0: f64, t1: f64, y1: f64) -> Result<f64>` in metrics.rs; use this primitive after forming the union of breakpoints.

- [ ] Run `cargo test cell_current::metrics::tests`, then implement exact piecewise-linear segment integration. Split at t=0, both trace breakpoints, window edges and zero crossings. The bookkeeping baseline changes at t=0 without inserting a physical ramp. Integrate each side separately. Use compensated summation and reject overflow. The two exactly representable examples use exact assertions; other analytic tests use a stated absolute-plus-relative tolerance derived from floating-point evaluation error, not from cell acceptance limits. Quantile times solve the accumulated absolute piecewise-linear area within its segment; choose the first time reaching the target on a plateau, never the nearest sample.
- [ ] Compute signed total/excess energy, both endpoint errors, integrated absolute full-current error, maximum absolute current error and t10/t50/t90. Normalizers are `max(A_ref, charge_floor)` and `max(max_abs_ref_excess, current_floor)`; energy normalizer is VDD times the charge normalizer. Report raw and normalized errors. Peaks remain diagnostic.
- [ ] Reference activity below the frozen noise threshold is quiescent (timing unavailable, absolute/endpoint limits still binding). Reference activity above it but failing `A > k_base * abs(Iq_final-Iq_initial)*(b-a)` is unresolved and INVALID; `k_base >= 10`. Equality policies, including equality at the noise threshold, are fixed by Task 10. An eligible active reference with missing/quiet prediction timing is FAIL; a quiet reference with excessive predicted current/energy is FAIL. Candidate quality cannot reclassify the reference. Undefined numerical metrics are INVALID.
- [ ] Require exactly levels 0,1,2 in that order, same case/input/profile/tool identities, and each level's expected deck hash/settings. Reject duplicate, missing, reversed or swapped levels, even if their numerical samples agree. Refinement consumes all three matching ValidatedControls records, verifies their trace/control identities and levels against the supplied traces, then compares initial controls across 0-to-1 and 1-to-2 and final controls across those same pairs. Both pairs for both controls must meet all five named ControlNumericalBudgets in the profile/contract: maximum current difference, integrated absolute current difference, absolute signed total-energy difference and both endpoint differences. They must also preserve quiescent classification. These independent control budgets are justified and bounded by the current/charge floors as defined above; they do not refer to a nonexistent allowed model error for controls. No recursive controls-of-controls are required. Carry the control convergence results and hashes, as well as event convergence, into ValidatedReference. An unchecked trace or unrelated control record cannot be substituted. For the EVENT traces, compare both successive refinement pairs against the frozen event numerical budget for energy, shape and eligible timing, at most one tenth of permitted event model error. Reject inconsistent activity classification across levels; a quiescent pair still must meet absolute current/energy/endpoint numerical budgets. Test failure on either event pair, missing finest trace, nonsettling output and too-coarse resampling. Add a separate regression where all event traces converge and every per-level event/control agreement check passes, but one control refinement pair exceeds a named ControlNumericalBudgets value; the whole reference must be INVALID. Populate positive synthetic budgets and floors explicitly in this test, independently of event model limits. Test each of the five budget fields and exact equality; every comparison is inclusive. Separately reject a missing, nonfinite, nonpositive or above-ceiling control budget. No live calibration is needed to test these rules. Test INVALID precedence over any FAIL, otherwise any FAIL over PASS, plus missing/duplicate/foreign case IDs.
- [ ] Run focused tests; commit `feat: measure cell-current errors and validity`.

## Task 7: Calibration-only current table and interpolation

**Files:** Create `model.rs`; extend its unit tests and strict model record validation.

**Interfaces:** `build_model(calibration: &[ValidatedReference], inputs: &InputManifest, profile: &ReferenceProfile) -> Result<Model>`; `Model::predict(&self, case: &Case) -> Result<Prediction>`. A model file carries provenance, not raw held-out traces; predictions carry model provenance and no reference output voltages. Both record types feed private shared current-curve math; do not convert predictions into pretend references.

- [ ] Write a test over a synthetic affine surface `I(t,s,c) = f(t) + 2*s - 3*c` on three positive slew/load points; predictions at all four centers must equal the analytic result. Also test every grid node, an exact rectangle edge, negative current, different event/Q, missing ninth row, repeated row, mismatched grids and out-of-range requests.
- [ ] Run `cargo test cell_current::model::tests`, then implement bilinear weights from physical coordinates. Reject nonfinite weights and extrapolation. At an exact grid node return the stored curve without arithmetic perturbation. At rectangle edges use only adjacent in-range cells. Interpolate endpoint currents with the same weights; do not infer them from a short tail or force a common leakage value.

```rust
fn weights(u: f64, v: f64) -> [f64; 4] {
    [(1.0-u)*(1.0-v), u*(1.0-v), (1.0-u)*v, u*v]
}
```

Only check_refinement can create ValidatedReference; model building cannot accept bare unchecked traces. Build from exactly its finest validated trace for each calibration case; the other two resolution levels stay in evidence and are not extra table rows. Use this formula only after validated finite `u,v` in [0,1]. All four curves have the same event-specific input-aligned grid. Resample calibration traces on that grid only after checking their error against the refined native trace; never resample the held-out reference to hide its narrow features.
- [ ] Reject every non-calibration CaseKind in `build_model`, enforce all 84*9 slots and source/profile/units consistency, and hash serialized model bytes. No fitting method is reachable from prediction/acceptance. Test by injecting a HeldOut row into an otherwise complete library.
- [ ] Add a calibration-only diagnostic that predicts midpoint calibration curves from endpoint-only tables without altering the final 3x3 model. This is a check of interpolation error scale, not final validation or a license to pick permissive bounds. Report it separately. Explicitly document that mixing curves at different input speeds can blur features; a failure applies to this model, not all possible current models.
- [ ] Run focused tests and commit `feat: interpolate frozen calibration curves`.

## Task 8: Complete calibration and prepare a frozen candidate

**Files:** Extend workflow.rs/binary and tests/cell_current.rs; publish dated calibration evidence and profile under fixtures/cell-current after review; store the immutable library under scratch/cell-current with its hash in the evidence.

**Interfaces:** `calibrate(inputs: &InputManifest, profile: &ReferenceProfile, runner: &mut dyn ReferenceRunner) -> Result<CalibrationReport>`; `CalibrationReport` contains all 756 cases, control/refinement evidence, raw/library hashes, model hash and unresolved readiness/numerical issues. It has no held-out accuracy PASS.

- [ ] Add a recording-fake test that requests exactly nine calibration conditions for every event and their declared initial/final controls, no held-out case, and all three refinement levels: exactly 6804 distinct calls with no reuse of pilot or repeated controls. Assert failed controls or missing curves prevent model freezing and preserve partial diagnostics.
- [ ] Run `cargo test --test cell_current`, then implement `cell_current calibrate --inputs FILE --profile FILE --input-root DIR --attempt LABEL` with fixed enumeration. Start from the Task 5 snapshot. Use serial execution initially; any later concurrency must preserve bounded resource totals and deterministic report ordering and needs its own review.
- [ ] Run all declared calibration/control experiments within the reviewed total budget. Choose final per-event windows/grids, settling thresholds and numerical budgets from these data. Include an explicit settling margin justified from calibration/control behavior. A held-out trace that does not settle inside its frozen window is INVALID; never lengthen that window for an individual test. Check timing eligibility on calibration cases before freezing windows; long leakage-baseline windows can invalidate activity timing. Record maximum timestep and each tolerance separately at every level, not a single opaque quality setting.
- [ ] If numerical/resampling errors exceed one tenth of proposed model-error limits, refine and regenerate affected calibration/control rows and the model before freezing; never widen acceptable model error merely to fit noise. All revisions get unique attempt labels and retained evidence. No final test outputs exist during this loop.
- [ ] Independently review the complete 756-case inventory, control/preparation checks, measured runtime/storage and model identities. Resolve all remaining input/numerical issues. Refresh status/graph and commit `feat: freeze calibration candidate for acceptance review`. A candidate is not approved for testing until Task 10.

## Task 9: Acceptance software and approval checks, using fakes only

**Files:** Extend workflow.rs, binary, evidence.rs and tests/cell_current.rs; no real acceptance contract or held-out outputs yet.

**Interfaces:** `authorize(contract: AcceptanceContract, approval: &ApprovalRecord, inputs: &InputManifest, model: &Model, source_commit: &str) -> Result<ApprovedAcceptance>`; `ApprovedAcceptance` is opaque with private fields. `predict_all(approved: &ApprovedAcceptance, model: &Model, attempt: &Attempt) -> Result<PredictionIndex>` creates exactly 336 prediction files and returns their ordered IDs and byte hashes. `accept(approved: &ApprovedAcceptance, attempt: &Attempt, index: &PredictionIndex, runner: &mut dyn ReferenceRunner) -> Result<RunReport>` verifies that immutable index before launching any reference and publishes rows/summary through the same owned Attempt. The single command creates the attempt once, passes it to predict_all, then passes its index and the same handle to accept; neither function recreates or reopens the exclusive attempt. `cell_current accept --approval FILE --input-root DIR` resolves exact contract/model/profile/attempt locators from the approval bundle and has no fitting, subset, tolerance override, resume or overwrite flag. Prediction creation and acceptance are stages of that one command; failure before/after prediction publication consumes the label.

- [ ] Test rejection of missing/mismatched design, input, profile, model, source and approval hashes; altered 336-case list; arbitrary output prefixes; repeated labels; nonpositive/nonfinite limits; impossible numerical budgets; k_base below 10; and a model/reference profile mismatch. Approval evidence must name the contract hash from a separately committed review record and an explicit user approval, not merely a boolean in user-supplied JSON.
- [ ] Add fake full-suite tests: all 336 cases present, exactly 1008 event and 2016 control calls (3024 total, no sharing), all predictions hashed/published before the first reference call, one model-error FAIL, one INVALID reference, interruption with not-run rows, partial publication and identity changes. Use this aggregation test shape with synthetic row constructors defined in the test module:

```rust
#[test]
fn an_invalid_case_prevents_an_overall_pass() {
    let expected = held_out_ids_for_test();
    let mut rows = passing_rows_for_test(&expected);
    rows[17].valid_reference = false;
    assert!(matches!(aggregate(&rows, &expected), Outcome::Invalid));
}
```

`held_out_ids_for_test()` returns the exact Task 2 held-out catalogue under positive synthetic axes; `passing_rows_for_test(ids: &[CaseId]) -> Vec<CaseResult>` gives each ID complete zero-error, valid synthetic measurements with explicit positive limits. These helpers are tests only, never a live evidence source.

- [ ] Run `cargo test --test cell_current`, observe the intended failures, then implement fixed dispatch and hash-bound authorization. The approval record is separate from the contract to avoid self-hashing. It names the reviewed executable source commit; later approval/evidence-only commits may change measured HEAD, but the complete executable-source/dependency/build-input set must match the reviewed tree. Define clean measured source precisely: no modified/staged tracked files, no untracked or ignored build inputs outside a frozen hashed build-input inventory, and only the explicit non-build untracked allowlist from the approval record. That allowlist records the exact relative paths and hashes of the pre-existing `graphify-out/.graphify_learning.json`, `graphify-out/.graphify_python`, `graphify-out/.vocab.txt`, and each regular file under `graphify-out/memory/` and `graphify-out/reflections/`. Directory entries are expanded into exact files/hashes before approval, not accepted as broad globs; it never admits src, tests, Cargo files, build scripts, local Cargo configuration or executable/model inputs. Reject any other unexpected untracked path. Ignored target output and unique scratch attempts have separately constrained roles and cannot supply unreviewed build inputs. Record measured HEAD and recheck this policy before publication. Build the release binary from that reviewed source and record/recheck its hash.
- [ ] The actual acceptance command verifies inputs, profile, library and approvals, creates a new attempt, generates/hashes all predictions, locks the immutable prediction index, then obtains all three event-reference levels and matching initial/final controls for every case. Every child call, including controls, is charged to the frozen run budget. Its runtime has no model-build interface. Fakes assert this ordering and fail if a held-out reference is requested before the complete prediction index exists.
- [ ] Fix exit codes: 0 for valid PASS/READY, 1 for model FAIL, 2 for INVALID/BLOCKED or operational error; stdout always states the phase. Reference invalidity may allow other cases only while process/resource safety holds. A process/ownership/resource failure stops new launches, preserves completed rows and marks all others INVALID. Always publish all expected case IDs; no smaller passing subset.
- [ ] Test publication failures, consumed labels, tool/source/model/profile/prediction changes both before and after a reference call, unsafe paths and missing approval. Run `cargo fmt --check`, `cargo test --all-targets --quiet`, `git diff --check`, then obtain independent implementation review. Close fixes, update guide/graph and commit `feat: enforce frozen cell-current acceptance runs`. All executable changes finish before the real contract is approved.

## Task 10: Freeze the numerical contract, run once, review evidence

**Files:** Create a dated `docs/superpowers/specs/` acceptance contract, `fixtures/cell-current/acceptance-r1.json` and a separate reviewed approval record; publish new dated case rows/summary under its frozen prefix. Update README.md/AGENTS.md only with the actual reviewed outcome. No further implementation is authorized by this task.

**Interfaces:** Task 9's checked acceptance command; this task produces its reviewed immutable inputs and measured evidence, not new APIs.

- [ ] Recheck the complete calibration candidate and numerical evidence against the final reviewed implementation. If Task 9 changed any data-producing logic or comparisons used in calibration, regenerate/review affected calibration/control evidence and model before freezing. No held-out outputs exist during this step.
- [ ] Write the full numerical contract using calibration/control evidence and intended-use reasons: exact windows/grids, three resolution/tolerance sets, settling/logic bands, noise/current/charge floors, equality rules, absolute and normalized limits for each required metric, quiet/active/unresolved timing rules, k_base, every event numerical budget, the five separately justified ControlNumericalBudgets with floor-based ceilings, resources including the exact 3024-call acceptance inventory, all case conditions and the one-attempt publication protocol. No limit is selected from held-out errors. If defensible limits cannot be justified, stop with a stated unresolved decision.
- [ ] Resolve the design-review follow-ups: endpoint-only calibration diagnostics inform error scale but not desired accuracy; window eligibility was checked on calibration; feature blurring is an explicit model limit; timestep and tolerances are recorded separately. Later window/method/contract changes require a new dated review, full affected data/model regeneration and new approved test conditions, preserving all old evidence.
- [ ] Obtain Claude/Codex agreement, independent evidence review and explicit user approval of the exact contract and single-run protocol. Freeze the run label/output prefix after checking absence. The approval record binds exact contract/model/profile/input hashes and the reviewed source commit; it is recorded after review without altering those artifacts. Update guide/graph and commit `docs: freeze cell-current acceptance contract`. Missing user approval is a hard stop, not a default.
- [ ] Make the measured tree clean. Verify the reviewed source/binary and frozen week-one hashes, contract/model/profile/input/tool identities, absence of held-out reference outputs and unused run label. Invoke the exact approved command once. It generates and hashes all 336 predictions before launching exactly 1008 held-out event-reference runs and 2016 distinct initial/final control runs: 3024 invocations total at three levels, with no shared or reused controls. Verify the exact Task 2 inventory before launch and before publication; both extra and missing calls are INVALID. No fitting after this point. A failed/invalid attempt is not resumable or reusable.
- [ ] Require both successive reference differences within numerical budgets, valid truth/settling evidence, and every applicable model bound for every test case. Summary is PASS only for complete valid evidence with every bound met, FAIL for a valid mismatch with no invalid prerequisite, otherwise INVALID. Keep all completed diagnostics even when the overall result is INVALID.
- [ ] Publish every row and grouped diagnostics with unsupported conditions, shared-device-model caveat and no full-CPU/silicon/speed claim. A separate reviewer checks raw hashes, identities, classifications and summary arithmetic. Reporting defects require a separately reviewed correction preserving original evidence; never quietly overwrite or rerun a failed attempt.
- [ ] After final evidence review, update guide/README, run `graphify-semantic-update .`, verify freshness/health and queries for this phase plus final-4, and commit approved evidence/status/graph. If any test failed, report it plainly. No outcome changes historical GO or authorizes CPU integration.

## Common review, verification and commit procedure

For each software task: write the named failing test, confirm its intended failure, implement only the task's behavior, then pass its focused tests. Use the smallest useful existing test fixture; add a new helper only where it closes a real coverage gap. A skilled implementer may divide code steps into smaller edits, but may not omit the listed behavioral checks.

Before implementation, use an isolated `.worktrees/` checkout with a short descriptive branch name such as `cell-current-validation`; no AI names in branches. Verify baseline `cargo fmt --check`, `cargo test --all-targets --quiet` and the frozen fixture/evidence hashes. Never invoke a real acceptance or historical gate command as a convenience test.

Keep task commits focused. Use the project's required independent reviewer (gpt-5.6-sol, high effort) on substantive changes; bounded inventories/tests can use Luna max. Do not treat a review of the plan as a review of code. After closing the relevant review/fix loop, update AGENTS.md and use exactly `graphify-semantic-update .` for changed documents, or `graphify update .` for code-only work. Check graph health, freshness and relevant queries before the final task/integration commit. No semantic extraction or labeling through Codex/Claude; if the required helper fails, stop and report it. Keep pre-existing untracked Graphify files out of commits.

Software verification must prove old behavior stays unchanged and new default tests do not require ngspice, Docker, an input installation or network access. Native runs occur only in the explicit phase commands and are independently reviewed evidence, not ordinary unit tests. SHA-256 checks protect the frozen design, contract, old fixtures and final-4 reports. Plan/publication verification itself is documentation-only; do not claim new cargo test results without running them.

## Completion and handoff

Plan publication means this exact plan passed Claude/Codex and independent review, AGENTS.md records the user's design approval, and graph/docs are current. Implementation remains unstarted until execution is requested. The 3–5 working-day estimate is a rough planning allowance, not a deadline or evidence; re-estimate after the native pilot measures compatibility, runtime and data size.

The first execution milestone is Tasks 1–5: a reviewed READY/BLOCKED result for the five-cell setup. The next milestone is a complete calibration candidate; then the separate contract/user approval checkpoint; then one measured acceptance result. Failure or missing prerequisites remains a valid reported outcome, not permission to weaken the design.

References: [Serde container attributes](https://serde.rs/container-attrs.html) for strict named-struct parsing; [ngspice documentation](https://ngspice.sourceforge.io/docs.html) for the pinned version's batch/ASCII behavior. Runtime source/version checks, not moving web pages, govern actual experiments.
