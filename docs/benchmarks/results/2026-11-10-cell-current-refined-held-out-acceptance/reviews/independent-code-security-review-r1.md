Verdict: pass

Independent code, security and build-identity review, round 1, for the refined
drawn held-out run `acceptance-20261109-r2-refined-drawn-1`. Reviewer: Claude
Opus 5.5, review sub-agent, November 9, 2026. Frozen commit
`8b669f4d4b66e7483bab6e40ea3b349c0dd91519`. R, X, Y, P, O and DEV have the
meanings in the review request.

This review passes the frozen build. It does not approve a measurement contract
or a launch. No `contract.json` existed in the bundle during this review.

## Findings by severity

P1: none.

P2: none.

P3-1. Same-event static control decks at held-out loads already exist.

- Where: `docs/development/uneven-grid-refined-held-out-design.md:36`. The draw
  rule keeps only the drawn cell itself (inside or on its edge) clear of the
  event's probe points and closer-pilot anchors.
- What I found: two calibration-side runs, `uneven-closer-load-pilot-20261103-r2-1-q`
  and `uneven-refined-probe-20261108-r2-1-q`, retain control decks for the same
  event at the same load as a held-out point. There are 244 distinct (event,
  control kind, load) cases (264 counting each run), covering 122 (event, load)
  pairs and 244 of the 336 conditions. Control decks hold the inputs still. In
  those runs most control decks serve more than one slew (2,061 of 2,175 and
  1,116 of 1,176).
- No switching deck matches. No same-event switching deck sits at any held-out
  slew and load. The nearest same-event, same-load switching deck is 18.2% away
  in slew. Neither run is one of the model's nine sources.
- Scenario: the contract check or a final report says every one of the 3,024
  calls simulates a never-seen condition. That overstates it for the static
  controls. The predictions and the comparison are not affected.
- Fix: no code change. Word the claim as "no switching reference existed
  before the predictions were saved; same-event static controls at 122 event
  and load pairs were simulated earlier by the closer-load pilot and refined
  probe, which are not model sources."

## Delta `cd78f1de0..8b669f4d4`

Three commits (`be6373886`, `07a9642ea`, `8b669f4d4`) change three files:
`STATUS.md`, the design note, and `src/cell_current/uneven_rerun/refined_tests.rs`.
That test file is compiled only under `#[cfg(test)]` (`uneven_rerun.rs:749`).

The brief said one ignored test. The delta actually has two new ignored tests
(`the_points_file_names_the_model_s_hard_nodes` and `refined_precheck_deck_counts`)
and one new assertion in the existing, non-ignored draw test
(`refined_tests.rs:1126`, the points file's model must equal
`REFINED_CANDIDATE_SHA256`). This is test-only. No production code, fixture,
policy, supervisor, Cargo file or tool changed.

These close round 1's P3 notes. P3-1 by the assertion and the hard-node test.
P3-3 by the design-note edits. P3-2 by
`target/uneven-refined-held-out-preparation-20261109-r1/largest-raw-source.json`:
I hashed its source manifest (`d045e938...`) and found the named entry, 28,547,354
bytes, event 70, call 0407, as the largest of its 114 removals.

Unchanged consumers: `REFINED_CANDIDATE_SHA256` and
`REFINED_ASSEMBLY_SUMMARY_SHA256` feed `REFINED_ROUTE` (`contract.rs:186-187`)
and the refined policy binding (`acceptance_reference.rs:197`, `:203`). Since the
October 30 reviewed build `4d58878f5`, security-relevant files changed only to
add the refined route (reviewed in r1) and refined calibration admission
(summary cap, admission branches). Process containment, evidence anchoring and
the authority store logic are otherwise unchanged.

## Build identity

X was clean at the exact commit before my checks and after them: HEAD
`8b669f4d4...`, empty `git status --porcelain=v1 -z --untracked-files=all
--ignore-submodules=none` with fsmonitor and the untracked cache off. Only
`target/` is ignored. Its sparse patterns exclude only historical benchmark
folders. See "What I did not do" for one stray file I created and removed.

I recomputed the inventory the way `identity.rs:126` and `P/build.py` do: the
same `git ls-files` pathspecs, sorted, with each file's SHA-256 and length,
serialized as `build.py` writes it. Result: 338 inputs, 453,151,166 bytes, all
mode 100644. Every file also equals its committed blob (`ls-tree` at the commit).
Index SHA-256: `2d41103a44fedd6554a3f3b723d170ea3152f8a6a34e1e1f109b2cb685de9021`.
It is byte-identical to `bundle/build-inputs.json`.

- `bundle/build-record.json` hashes to `b2050dc4...`, as `build-execution.json` says.
  It binds the commit, the inventory hash, the executable and its length
  15,009,712, the fixed build command, `/usr/bin/git` (`b8763cf2...`, rehashed),
  the compiler and Cargo version files (rehashed, and equal to fresh `rustc -vV`
  and `cargo -V` output), and the build log (`dca16ba0...`).
- `bundle/build.log` equals `P/build-console.log`. It is a full fresh compile
  that ends "Finished `release`".
- `build-start.json` records clean source, 338 inputs, the same hash, cleared
  Rust override variables and zero references. `build-execution.json` records
  exit 0, source clean after, all inputs rehashed after.
- `P/retained-acceptance-executable` and `X/target/release/cell_current` are
  byte-identical, single-link, 15,009,712 bytes, SHA-256
  `fbce6bf11d358b39cc85ed552b773445bf5a21182eb66a1592d416cd56aee3f6`.

## Predictions

- `O/predictions/index.json`: 104,676 bytes, SHA-256
  `1c9de33e3f83a131a5ba477d0b6f97a3f5ba1ee727c1b84ed5332badd9a2a93a`, equal to
  `REFINED_PREDICTION_INDEX` (`contract.rs:104`).
- Exactly 336 case files plus the index. Each is single-link and matches its
  index entry by path, length, hash and case ID. Order is strictly increasing.
  336 distinct (event, slew, load) keys, four per event over 84 events. One
  model (`34d48aab...`), one set (`refined_drawn`), one input manifest
  (`8182cf60...`), no fill-adjacent flag. Case bytes 130,063,302; with the index
  130,167,978, matching `predictions-complete.json` and the resources fixture.
- All 337 files are byte-identical to the dev export `predictions-dev`.
- Start, complete and corroboration records agree with each other and with the
  files. The console log hash matches (`aded28e1...`). The log shows a release
  test build in Y at this commit and one passing export test.
- Y is clean at the same commit now (status empty, untracked included).
- Order: dev export 20:20 UTC; pre-check run 21:07 to 21:54 UTC (calibration
  nodes only); commit 22:26:53; build start 22:31:49; official export
  22:34:31 to 22:34:33; clean preparation 22:36:06. File times match the records.
- The clean preparation re-predicts all 336 from the model with the frozen
  executable and requires byte equality (`preparation.rs:243-258`), so the
  frozen build reproduces these predictions.

## Search for held-out references

- Label: a name search over R (`.git` excluded) for `refined-drawn`,
  `20261109-r2-refined` and `acceptance-20261109` found only two fixture
  sources in each of four checkouts. No attempt folder or native prefix exists.
  X has no `scratch/` folder at all.
- Decks: I searched all 2,830,900 `.cir` files under R (8,671,407,494 bytes,
  hidden and git-ignored folders included, `.git` excluded) for the exact
  `C_LOAD` line of each of the 40 held-out loads, in the code's number format.
  8,394 decks matched, all in the two runs named in P3-1. I mapped every one to
  its invocation keys by deck SHA-256 from those runs' summaries and read the
  slew from the input ramp at the event origin. Result as in P3-1: zero
  same-event switching decks at a held-out point.

The predictions were therefore saved before any held-out switching reference
shown by the retained records. File searches cannot prove that no deleted or
unrecorded experiment ever existed.

## Model, sources and decks

- `P/candidate`: 2,519 files (2,518 chunks and `summary.json`), 2,639,887,077
  bytes, byte-equal to the model archive, all single-link, no shared inodes. The
  archive's extra files are its hidden attempt marker and temporary companions.
- I rehashed the library over the 2,518 chunks: 2,639,451,099 bytes, SHA-256
  `34d48aab...`, equal to `summary.library.sha256` and the route. Every chunk
  matches `artifact_sha256`. Summary `932c26dd...`; format 7, refined inputs,
  calibration profile `5e5a16e0...`.
- `P/calibration-sources`: nine folders, each holding only `summary.json`
  (single-link, 0600), byte-equal to the original in its run worktree, with the
  lengths and hashes in the preparation report and in the summary's order.
- `P/clean-preparation-report.json` is byte-identical to the dev preflight,
  made by a separate build at `4438506cb`. Its fields equal the route constants
  and fixture hashes: prediction index, deck index `e783a0b8...`, storage
  estimate 108,419,143,274, required free 117,009,077,866, resources
  `3cbc45b0...`, reference policy `69f8d166...`, metrics `457de874...`, inputs
  `8182cf60...`, coordinates `f6ea39d5...`.
- Arithmetic: 3,168 x (28,547,354 + 4,194,304) + 4,294,967,296 + 130,167,978 +
  268,435,456 = 108,419,143,274; plus 8 GiB = 117,009,077,866. The resources
  fixture, `contract.rs:112-113`, the report, the protocol and the supervisor
  agree.

## Bundle

I rebuilt each bundle file in memory from its sources, as `assemble.py` does,
and compared bytes. I did not run `assemble.py`.

- `inputs.json`, `base-inputs.json` and `profile.json` equal the three X
  fixtures `assemble.py` names.
- `acceptance-supervisor.py` equals `X/tools/acceptance_supervisor.py` and
  `P/acceptance-supervisor.py` (`2fb86515...`). Against the October 30 copy it
  changes only the format, set, label, floor and the added October 30 label.
- `upstream-observation.json` is a fresh fetch (22:33:28 UTC). Its decision
  projection, recomputed with the supervisor's own function, is
  `935bbecc...`. `current-issue.json` equals the template filled from it.
- `calibration-verification.json` equals its template from the report, the
  executable hash and the report time.
- `operator-protocol.json` (bundle and P copies identical, `b2b84ee0...`) equals
  its template. It has exactly the field set `load()` requires; format,
  timeout 90,720 s, floor 117,009,077,866 and the metadata limits match
  (`acceptance_supervisor.py:482`). The label passes the pattern, equals
  `RUN_LABEL`, is not consumed, and the service name matches (`:498`). The
  executable hash is `fbce6bf1...`; the Python hash `2477b47f...` is the
  single-link Python 3.14.5 binary.
- Twelve files, as `assemble.py` and `governing.rs` expect. Governing-records
  hash over them: `42288afc4bacf274f59eb55ec28b835ab9a2fd933957ac48295a33b98026ce40`.
- `P/acceptance-job.plist` appeared during this review. It runs that exact
  Python with `-I -B`, the P supervisor, the protocol hash `b2b84ee0...` and
  `run`, umask 077, no keep-alive. I did not check whether it is loaded.

## Security paths

- No launch without the grant. `accept` takes only five data paths
  (`native_acceptance_cli.rs`). `Authorization::load` (`launch.rs:366`) runs
  before any marker or folder. The store root comes from the account's
  registered home, not HOME or an argument (`authorization.rs:618`). The grant
  must bind this contract's hash, a passing code-review record whose commit and
  build-input hash equal the contract's build (`:391-400`), a passing contract
  review of this contract, and a user reply that approves the immediately
  preceding exact-run request in its own thread. Records must be private,
  owned, single-link files and are re-read at every check.
- Consumption. The contract's `.started` marker (`:566`) is written after the
  label-absent check and before the attempt folder. The catalogue marker
  (`:588`) names the refined inputs, `refined-drawn` and the coordinates hash. A
  unit test pins that exact name and checks it differs from both October
  markers; older markers use other inputs hashes. It is taken
  after the predictions are published into the attempt and before the first
  reference (`coordinator.rs:366-386`). Both use exclusive no-follow creation
  under the retained directory with fsync. A later contract with a new label
  cannot run this set again once the catalogue marker exists.
- The six consumed labels. `contract.rs:49` (three), `:574` (outer-twelfths
  recovery) and the route's two October labels are refused for this kind. The
  supervisor lists the same six (`acceptance_supervisor.py:25`).
- Label absent. `evidence.rs:2661` requires ENOENT through no-follow
  descriptors, then `mkdirat` allocates exclusively (`:2692`). The native output
  prefix must also be absent (`workflow.rs:1514`).
- Identity probes. `identity.rs:126` requires the working tree to be the
  compiled source folder (X), a clean exact HEAD through fixed `/usr/bin/git`,
  the exact inventory, every input's hash and file signature, the running
  executable's hash, and the Git binary's hash. `verify()` repeats this before
  every request (`launch.rs:211`).
- No change after the contract. The contract binds model, summary, predictions,
  decks, policy, resources and floor. Preparation re-predicts and compares. The
  live guard re-reads the bundle, the prediction index and each case file at
  every request and boundary (`launch.rs:211-265`). Limits are compiled in; the
  supervisor needs the exact floor.
- Process handling. The supervisor runs only under its exact launchd service
  with parent PID 1 (`:522`), checks free space above the floor (`:527`), starts
  the runner in a new session (`:403`), keeps the leader unreaped, signals only
  verified own groups, never relaunches, and holds unverified cleanup
  (`:150`, `:371`). The runner gets a small fixed environment.

The trusted-operator model is unchanged. This is not protection against a
malicious operator using the same account.

## Checks run

In DEV at `8b669f4d4`:

- `cargo test --lib refined`: 35 passed, 13 ignored, 0 failed.
- `cargo test --lib native_acceptance`: 49 passed, 0 failed.
- The two new ignored tests: both passed. The hard-node test read the model
  archive's summary (`932c26dd`); the deck count printed 252/252 switching and
  504/369 control.
- `python3 -m unittest tests.test_acceptance_supervisor`: 29 passed.
- `cargo fmt --all --check` and `git diff --check cd78f1de0..8b669f4d4`: clean.

Total: 86 Rust tests and 29 Python tests. Rust printed existing warnings only.

## What I did not do

- No `accept`, `check-acceptance54`, launchctl, ngspice, Docker, calibration or
  acceptance run. I did not read the authority folder.
- I did not re-run `prepare-acceptance-refined`. It writes a temporary input
  snapshot under the shared input root, outside the two files I may write. The
  code recomputes the deck index at plan check and at launch and refuses a
  mismatch, so I did not recompute `e783a0b8` myself.
- I did not rebuild the executable, re-scan the 71,508 raws behind the largest
  raw, recompute the pre-check figures, open compressed archives, or review a
  contract, grant or launch job state. None existed or was in scope.
- Free space at the end of review: 122,295,152,640 bytes, about 5.3 GB over the
  floor. Both the supervisor and the native route enforce it at launch.
- My error, now undone. To recompute the upstream projection I loaded
  `X/tools/acceptance_supervisor.py` as a Python module. Python wrote
  `X/tools/__pycache__/acceptance_supervisor.cpython-313.pyc` at 22:41:39 UTC.
  It is not git-ignored, so X was not clean for about 11 minutes. I confirmed
  its creation time matched my script, removed exactly that file and its empty
  folder, and rechecked X: exact HEAD, empty status with untracked files
  included, the same 338-input hash and the same executable hash. No tracked
  file or `target/` was touched. While it existed, the native clean-tree probe
  would have refused a launch; no contract existed, so none could start.

No pass here supports any claim about model accuracy.

## Simple Explanation

The frozen program matches its source and its records exactly. The saved
predictions match their fixed fingerprint and were saved before any matching
switching simulation existed. The bundle files match their sources. The safety
locks still need the user's signed-off approval, refuse old run names, and
stop if anything changes. I found nothing that blocks the run. One small note:
some earlier test runs already simulated the "inputs held still" cases at the
same settings, so reports should not claim those were never run before. This
review does not approve the contract or the launch.
